#!/usr/bin/env python3
"""Generate dummy songs and practice records for benchmarking."""

from __future__ import annotations

import argparse
import random
import sys
from datetime import date, timedelta
from pathlib import Path

BACKEND_ROOT = Path(__file__).resolve().parents[1] / "web" / "backend"
sys.path.insert(0, str(BACKEND_ROOT))

from sqlmodel import Session, select  # noqa: E402

from app.database import engine, init_db  # noqa: E402
from app.models import PracticeRecord, Song  # noqa: E402

TITLES = [
    "Black Dog",
    "Slow Dancing",
    "Petals",
    "Neon Highway",
    "Midnight Run",
    "Echo Chamber",
    "Rust Belt",
    "Silver Line",
]
ARTISTS = [
    "Led Zeppelin",
    "Local Band",
    "Original",
    "Studio Session",
    "Cover Set",
]


def ensure_songs(session: Session, count: int) -> list[Song]:
    existing = list(session.exec(select(Song)).all())
    if len(existing) >= max(8, count // 500):
        return existing
    songs: list[Song] = list(existing)
    need = max(8, count // 500) - len(existing)
    for i in range(need):
        songs.append(
            Song(
                title=f"{random.choice(TITLES)} #{len(songs) + 1}",
                artist=random.choice(ARTISTS),
                target_bpm=random.randint(60, 180),
            )
        )
    session.add_all(songs[len(existing) :])
    session.commit()
    for s in songs:
        session.refresh(s)
    return songs


def main() -> None:
    parser = argparse.ArgumentParser(description="Generate dummy practice data")
    parser.add_argument(
        "count",
        nargs="?",
        type=int,
        default=10_000,
        help="Number of practice records (default: 10000)",
    )
    args = parser.parse_args()
    if args.count < 1:
        raise SystemExit("count must be >= 1")

    init_db()
    with Session(engine) as session:
        songs = ensure_songs(session, args.count)
        today = date.today()
        batch: list[PracticeRecord] = []
        for i in range(args.count):
            song = random.choice(songs)
            practice_date = today - timedelta(days=random.randint(0, 365))
            batch.append(
                PracticeRecord(
                    practice_date=practice_date,
                    song_id=song.id,
                    bpm=max(40, song.target_bpm + random.randint(-15, 15)),
                    minutes=random.randint(5, 90),
                    note=random.choice(["", "pick exercise", "metronome", "recording take", "fret buzz fix"]),
                )
            )
            if len(batch) >= 500:
                session.add_all(batch)
                session.commit()
                batch.clear()
        if batch:
            session.add_all(batch)
            session.commit()
    print(f"Generated {args.count} practice records.")


if __name__ == "__main__":
    main()