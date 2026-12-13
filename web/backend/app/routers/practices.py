from typing import Annotated, Optional

from fastapi import APIRouter, Depends, HTTPException, Query
from sqlalchemy.orm import selectinload
from sqlmodel import Session, col, select

from app.database import get_session
from app.models import (
    PracticeRecord,
    PracticeRecordCreate,
    PracticeRecordRead,
    PracticeRecordUpdate,
    Song,
)

router = APIRouter(prefix="/practices", tags=["practices"])
SessionDep = Annotated[Session, Depends(get_session)]


def _to_read(record: PracticeRecord) -> PracticeRecordRead:
    song = record.song
    return PracticeRecordRead(
        id=record.id,
        practice_date=record.practice_date,
        song_id=record.song_id,
        bpm=record.bpm,
        minutes=record.minutes,
        note=record.note,
        recording_filename=record.recording_filename,
        song_title=song.title if song else None,
        song_artist=song.artist if song else None,
    )


@router.get("", response_model=list[PracticeRecordRead])
def list_practices(
    session: SessionDep,
    song_name: Optional[str] = Query(None, description="曲名に含まれる文字列"),
    note: Optional[str] = Query(None, description="メモに含まれる文字列"),
    song_id: Optional[int] = Query(None),
    limit: int = Query(500, ge=1, le=10000),
    offset: int = Query(0, ge=0),
) -> list[PracticeRecordRead]:
    stmt = (
        select(PracticeRecord)
        .options(selectinload(PracticeRecord.song))  # type: ignore[arg-type]
        .join(Song, isouter=True)
        .order_by(col(PracticeRecord.practice_date).desc(), col(PracticeRecord.id).desc())
    )
    if song_id is not None:
        stmt = stmt.where(PracticeRecord.song_id == song_id)
    if song_name:
        stmt = stmt.where(col(Song.title).contains(song_name))
    if note:
        stmt = stmt.where(col(PracticeRecord.note).contains(note))
    stmt = stmt.offset(offset).limit(limit)
    rows = session.exec(stmt).all()
    return [_to_read(r) for r in rows]


@router.get("/song/{song_id}/bpm-series")
def bpm_series(song_id: int, session: SessionDep) -> list[dict]:
    song = session.get(Song, song_id)
    if not song:
        raise HTTPException(status_code=404, detail="Song not found")
    stmt = (
        select(PracticeRecord)
        .where(PracticeRecord.song_id == song_id)
        .order_by(PracticeRecord.practice_date, PracticeRecord.id)
    )
    rows = session.exec(stmt).all()
    return [
        {"date": r.practice_date.isoformat(), "bpm": r.bpm, "target_bpm": song.target_bpm}
        for r in rows
    ]


@router.post("", response_model=PracticeRecordRead, status_code=201)
def create_practice(body: PracticeRecordCreate, session: SessionDep) -> PracticeRecordRead:
    if not session.get(Song, body.song_id):
        raise HTTPException(status_code=400, detail="Invalid song_id")
    record = PracticeRecord.model_validate(body)
    session.add(record)
    session.commit()
    session.refresh(record)
    record.song = session.get(Song, record.song_id)
    return _to_read(record)


@router.get("/{practice_id}", response_model=PracticeRecordRead)
def get_practice(practice_id: int, session: SessionDep) -> PracticeRecordRead:
    record = session.get(PracticeRecord, practice_id)
    if not record:
        raise HTTPException(status_code=404, detail="Practice not found")
    record.song = session.get(Song, record.song_id)
    return _to_read(record)


@router.patch("/{practice_id}", response_model=PracticeRecordRead)
def update_practice(
    practice_id: int, body: PracticeRecordUpdate, session: SessionDep
) -> PracticeRecordRead:
    record = session.get(PracticeRecord, practice_id)
    if not record:
        raise HTTPException(status_code=404, detail="Practice not found")
    data = body.model_dump(exclude_unset=True)
    if "song_id" in data and not session.get(Song, data["song_id"]):
        raise HTTPException(status_code=400, detail="Invalid song_id")
    for key, value in data.items():
        setattr(record, key, value)
    session.add(record)
    session.commit()
    session.refresh(record)
    record.song = session.get(Song, record.song_id)
    return _to_read(record)


@router.delete("/{practice_id}", status_code=204)
def delete_practice(practice_id: int, session: SessionDep) -> None:
    record = session.get(PracticeRecord, practice_id)
    if not record:
        raise HTTPException(status_code=404, detail="Practice not found")
    session.delete(record)
    session.commit()