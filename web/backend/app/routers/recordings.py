import uuid
from pathlib import Path
from typing import Annotated

from fastapi import APIRouter, Depends, File, HTTPException, UploadFile
from fastapi.responses import FileResponse
from sqlmodel import Session

from app.database import get_session
from app.models import PracticeRecord

router = APIRouter(prefix="/recordings", tags=["recordings"])
SessionDep = Annotated[Session, Depends(get_session)]

RECORDINGS_DIR = Path(__file__).resolve().parent.parent.parent / "data" / "recordings"
RECORDINGS_DIR.mkdir(parents=True, exist_ok=True)


@router.post("/{practice_id}", status_code=201)
async def upload_recording(
    practice_id: int,
    session: SessionDep,
    file: UploadFile = File(...),
) -> dict:
    record = session.get(PracticeRecord, practice_id)
    if not record:
        raise HTTPException(status_code=404, detail="Practice not found")
    if file.content_type not in ("audio/wav", "audio/wave", "audio/x-wav", "application/octet-stream"):
        raise HTTPException(status_code=400, detail="WAVファイルのみ対応しています")
    filename = f"{practice_id}_{uuid.uuid4().hex}.wav"
    path = RECORDINGS_DIR / filename
    data = await file.read()
    if len(data) < 44:
        raise HTTPException(status_code=400, detail="Invalid WAV data")
    path.write_bytes(data)
    if record.recording_filename:
        old = RECORDINGS_DIR / record.recording_filename
        if old.exists():
            old.unlink(missing_ok=True)
    record.recording_filename = filename
    session.add(record)
    session.commit()
    return {"recording_filename": filename}


@router.get("/{practice_id}")
def get_recording(practice_id: int, session: SessionDep) -> FileResponse:
    record = session.get(PracticeRecord, practice_id)
    if not record or not record.recording_filename:
        raise HTTPException(status_code=404, detail="Recording not found")
    path = RECORDINGS_DIR / record.recording_filename
    if not path.exists():
        raise HTTPException(status_code=404, detail="Recording file missing")
    return FileResponse(path, media_type="audio/wav", filename=record.recording_filename)