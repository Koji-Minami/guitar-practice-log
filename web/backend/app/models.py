from datetime import date as date_type
from typing import Optional

from sqlmodel import Field, Relationship, SQLModel


class SongBase(SQLModel):
    title: str = Field(index=True)
    artist: str = Field(default="", index=True)
    target_bpm: int = Field(ge=1, le=400)


class Song(SongBase, table=True):
    id: Optional[int] = Field(default=None, primary_key=True)
    practices: list["PracticeRecord"] = Relationship(back_populates="song")


class SongCreate(SongBase):
    pass


class SongUpdate(SQLModel):
    title: Optional[str] = None
    artist: Optional[str] = None
    target_bpm: Optional[int] = Field(default=None, ge=1, le=400)


class SongRead(SongBase):
    id: int


class PracticeRecordBase(SQLModel):
    practice_date: date_type = Field(index=True)
    song_id: int = Field(foreign_key="song.id", index=True)
    bpm: int = Field(ge=1, le=400)
    minutes: int = Field(ge=0, le=24 * 60)
    note: str = Field(default="")


class PracticeRecord(PracticeRecordBase, table=True):
    id: Optional[int] = Field(default=None, primary_key=True)
    recording_filename: Optional[str] = Field(default=None, index=True)
    song: Optional[Song] = Relationship(back_populates="practices")


class PracticeRecordCreate(PracticeRecordBase):
    pass


class PracticeRecordUpdate(SQLModel):
    practice_date: Optional[date_type] = None
    song_id: Optional[int] = None
    bpm: Optional[int] = Field(default=None, ge=1, le=400)
    minutes: Optional[int] = Field(default=None, ge=0, le=24 * 60)
    note: Optional[str] = None
    recording_filename: Optional[str] = None


class PracticeRecordRead(PracticeRecordBase):
    id: int
    recording_filename: Optional[str] = None
    song_title: Optional[str] = None
    song_artist: Optional[str] = None