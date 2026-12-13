from typing import Annotated

from fastapi import APIRouter, Depends, HTTPException
from sqlmodel import Session, select

from app.database import get_session
from app.models import PracticeRecord, Song, SongCreate, SongRead, SongUpdate

router = APIRouter(prefix="/songs", tags=["songs"])
SessionDep = Annotated[Session, Depends(get_session)]


@router.get("", response_model=list[SongRead])
def list_songs(session: SessionDep) -> list[Song]:
    return list(session.exec(select(Song).order_by(Song.title)).all())


@router.post("", response_model=SongRead, status_code=201)
def create_song(body: SongCreate, session: SessionDep) -> Song:
    song = Song.model_validate(body)
    session.add(song)
    session.commit()
    session.refresh(song)
    return song


@router.get("/{song_id}", response_model=SongRead)
def get_song(song_id: int, session: SessionDep) -> Song:
    song = session.get(Song, song_id)
    if not song:
        raise HTTPException(status_code=404, detail="Song not found")
    return song


@router.patch("/{song_id}", response_model=SongRead)
def update_song(song_id: int, body: SongUpdate, session: SessionDep) -> Song:
    song = session.get(Song, song_id)
    if not song:
        raise HTTPException(status_code=404, detail="Song not found")
    for key, value in body.model_dump(exclude_unset=True).items():
        setattr(song, key, value)
    session.add(song)
    session.commit()
    session.refresh(song)
    return song


@router.delete("/{song_id}", status_code=204)
def delete_song(song_id: int, session: SessionDep) -> None:
    song = session.get(Song, song_id)
    if not song:
        raise HTTPException(status_code=404, detail="Song not found")
    for practice in session.exec(
        select(PracticeRecord).where(PracticeRecord.song_id == song_id)
    ).all():
        session.delete(practice)
    session.delete(song)
    session.commit()