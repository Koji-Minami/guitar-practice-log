import json
import os
from typing import Annotated, AsyncIterator

import httpx
from fastapi import APIRouter, Depends
from fastapi.responses import StreamingResponse
from pydantic import BaseModel
from sqlalchemy.orm import selectinload
from sqlmodel import Session, col, select

from app.database import get_session
from app.models import PracticeRecord

router = APIRouter(prefix="/advice", tags=["advice"])
SessionDep = Annotated[Session, Depends(get_session)]


class AdviceRequest(BaseModel):
    limit: int = 20


def _build_prompt(records: list[PracticeRecord]) -> str:
    lines = ["直近のギター練習記録です。次の練習メニューを具体的に提案してください。"]
    for r in records:
        song = r.song
        title = song.title if song else f"song#{r.song_id}"
        artist = song.artist if song else ""
        lines.append(
            f"- {r.practice_date.isoformat()} | {title} ({artist}) | "
            f"BPM {r.bpm} | {r.minutes}分 | メモ: {r.note or 'なし'}"
        )
    lines.append(
        "提案は見出し付きで、ウォームアップ・本番・クールダウンを含め、"
        "BPM目標と時間配分を明示してください。日本語で答えてください。"
    )
    return "\n".join(lines)


async def _stream_chat(prompt: str) -> AsyncIterator[str]:
    base_url = os.environ.get("LLM_BASE_URL", "http://127.0.0.1:11434/v1")
    api_key = os.environ.get("LLM_API_KEY", "ollama")
    model = os.environ.get("LLM_MODEL", "llama3.2")

    url = f"{base_url.rstrip('/')}/chat/completions"
    headers = {"Authorization": f"Bearer {api_key}", "Content-Type": "application/json"}
    payload = {
        "model": model,
        "stream": True,
        "messages": [
            {"role": "system", "content": "あなたはギター練習のコーチです。"},
            {"role": "user", "content": prompt},
        ],
    }

    async with httpx.AsyncClient(timeout=120.0) as client:
        try:
            async with client.stream("POST", url, headers=headers, json=payload) as resp:
                if resp.status_code >= 400:
                    body = await resp.aread()
                    yield f"data: {json.dumps({'error': body.decode('utf-8', errors='replace')})}\n\n"
                    return
                async for line in resp.aiter_lines():
                    if not line or not line.startswith("data: "):
                        continue
                    chunk = line[6:].strip()
                    if chunk == "[DONE]":
                        break
                    try:
                        parsed = json.loads(chunk)
                        delta = (
                            parsed.get("choices", [{}])[0]
                            .get("delta", {})
                            .get("content", "")
                        )
                        if delta:
                            yield f"data: {json.dumps({'text': delta})}\n\n"
                    except json.JSONDecodeError:
                        continue
        except httpx.RequestError as exc:
            yield f"data: {json.dumps({'error': str(exc)})}\n\n"
    yield "data: [DONE]\n\n"


@router.post("/stream")
async def stream_advice(body: AdviceRequest, session: SessionDep) -> StreamingResponse:
    limit = min(max(body.limit, 1), 100)
    stmt = (
        select(PracticeRecord)
        .options(selectinload(PracticeRecord.song))  # type: ignore[arg-type]
        .order_by(col(PracticeRecord.practice_date).desc(), col(PracticeRecord.id).desc())
        .limit(limit)
    )
    records = list(session.exec(stmt).all())
    prompt = _build_prompt(records)
    return StreamingResponse(
        _stream_chat(prompt),
        media_type="text/event-stream",
        headers={"Cache-Control": "no-cache", "X-Accel-Buffering": "no"},
    )