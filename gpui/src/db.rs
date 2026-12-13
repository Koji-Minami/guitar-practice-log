use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use rusqlite::{Connection, params};

#[derive(Clone, Debug)]
pub struct Song {
    pub id: i64,
    pub title: String,
    pub artist: String,
    pub target_bpm: i64,
}

#[derive(Clone, Debug)]
pub struct Practice {
    pub id: i64,
    pub practice_date: String,
    pub song_id: i64,
    pub song_title: String,
    pub bpm: i64,
    pub minutes: i64,
    pub note: String,
    pub recording_filename: Option<String>,
}

pub struct Db {
    pub conn: Connection,
    pub recordings_dir: PathBuf,
}

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS song (
    title VARCHAR NOT NULL,
    artist VARCHAR NOT NULL,
    target_bpm INTEGER NOT NULL,
    id INTEGER NOT NULL PRIMARY KEY
);
CREATE INDEX IF NOT EXISTS ix_song_artist ON song (artist);
CREATE INDEX IF NOT EXISTS ix_song_title ON song (title);
CREATE TABLE IF NOT EXISTS practicerecord (
    practice_date DATE NOT NULL,
    song_id INTEGER NOT NULL,
    bpm INTEGER NOT NULL,
    minutes INTEGER NOT NULL,
    note VARCHAR NOT NULL,
    id INTEGER NOT NULL PRIMARY KEY,
    recording_filename VARCHAR,
    FOREIGN KEY(song_id) REFERENCES song (id)
);
CREATE INDEX IF NOT EXISTS ix_practicerecord_recording_filename ON practicerecord (recording_filename);
CREATE INDEX IF NOT EXISTS ix_practicerecord_song_id ON practicerecord (song_id);
CREATE INDEX IF NOT EXISTS ix_practicerecord_practice_date ON practicerecord (practice_date);
"#;

impl Db {
    pub fn open() -> Result<Self> {
        let dir = std::env::var("GUITAR_DB_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data"));
        Self::open_at(&dir)
    }

    pub fn open_at(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let recordings_dir = dir.join("recordings");
        std::fs::create_dir_all(&recordings_dir)?;
        let conn = Connection::open(dir.join("practice.db"))?;
        conn.execute_batch(SCHEMA)?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        Ok(Self {
            conn,
            recordings_dir,
        })
    }

    pub fn recording_path(&self, filename: &str) -> PathBuf {
        self.recordings_dir.join(filename)
    }

    pub fn list_songs(&self) -> Result<Vec<Song>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, title, artist, target_bpm FROM song ORDER BY title")?;
        let rows = stmt.query_map([], |row| {
            Ok(Song {
                id: row.get(0)?,
                title: row.get(1)?,
                artist: row.get(2)?,
                target_bpm: row.get(3)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn upsert_song(
        &self,
        id: Option<i64>,
        title: &str,
        artist: &str,
        target_bpm: i64,
    ) -> Result<i64> {
        if let Some(id) = id {
            self.conn.execute(
                "UPDATE song SET title = ?1, artist = ?2, target_bpm = ?3 WHERE id = ?4",
                params![title, artist, target_bpm, id],
            )?;
            Ok(id)
        } else {
            self.conn.execute(
                "INSERT INTO song (title, artist, target_bpm) VALUES (?1, ?2, ?3)",
                params![title, artist, target_bpm],
            )?;
            Ok(self.conn.last_insert_rowid())
        }
    }

    pub fn delete_song(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM practicerecord WHERE song_id = ?1", params![id])?;
        self.conn
            .execute("DELETE FROM song WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn list_practices(&self, song_name: &str, note: &str) -> Result<Vec<Practice>> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT p.id, p.practice_date, p.song_id, s.title, p.bpm, p.minutes, p.note, p.recording_filename
            FROM practicerecord p
            JOIN song s ON s.id = p.song_id
            WHERE (?1 = '' OR s.title LIKE '%' || ?1 || '%')
              AND (?2 = '' OR p.note LIKE '%' || ?2 || '%')
            ORDER BY p.practice_date DESC, p.id DESC
            LIMIT 10000
            "#,
        )?;
        let rows = stmt.query_map(params![song_name, note], |row| {
            Ok(Practice {
                id: row.get(0)?,
                practice_date: row.get(1)?,
                song_id: row.get(2)?,
                song_title: row.get(3)?,
                bpm: row.get(4)?,
                minutes: row.get(5)?,
                note: row.get(6)?,
                recording_filename: row.get(7)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn upsert_practice(
        &self,
        id: Option<i64>,
        practice_date: &str,
        song_id: i64,
        bpm: i64,
        minutes: i64,
        note: &str,
        recording_filename: Option<&str>,
    ) -> Result<i64> {
        if let Some(id) = id {
            self.conn.execute(
                r#"UPDATE practicerecord
                   SET practice_date = ?1, song_id = ?2, bpm = ?3, minutes = ?4, note = ?5,
                       recording_filename = COALESCE(?6, recording_filename)
                   WHERE id = ?7"#,
                params![
                    practice_date,
                    song_id,
                    bpm,
                    minutes,
                    note,
                    recording_filename,
                    id
                ],
            )?;
            Ok(id)
        } else {
            self.conn.execute(
                r#"INSERT INTO practicerecord
                   (practice_date, song_id, bpm, minutes, note, recording_filename)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6)"#,
                params![
                    practice_date,
                    song_id,
                    bpm,
                    minutes,
                    note,
                    recording_filename
                ],
            )?;
            Ok(self.conn.last_insert_rowid())
        }
    }

    pub fn delete_practice(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM practicerecord WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn attach_recording(&self, id: i64, filename: &str) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE practicerecord SET recording_filename = ?1 WHERE id = ?2",
            params![filename, id],
        )?;
        if changed == 0 {
            anyhow::bail!("practice {id} not found");
        }
        Ok(())
    }

    pub fn bpm_series(&self, song_id: i64) -> Result<(i64, Vec<(String, f64)>)> {
        let target: i64 = self
            .conn
            .query_row(
                "SELECT target_bpm FROM song WHERE id = ?1",
                params![song_id],
                |row| row.get(0),
            )
            .context("song not found")?;
        let mut stmt = self.conn.prepare(
            "SELECT practice_date, bpm FROM practicerecord WHERE song_id = ?1 ORDER BY practice_date, id",
        )?;
        let rows = stmt.query_map(params![song_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as f64))
        })?;
        let mut points = rows.collect::<Result<Vec<_>, _>>()?;
        const MAX_POINTS: usize = 400;
        if points.len() > MAX_POINTS {
            let step = points.len() as f64 / MAX_POINTS as f64;
            points = (0..MAX_POINTS)
                .map(|i| points[(i as f64 * step) as usize].clone())
                .collect();
        }
        Ok((target, points))
    }

    pub fn recent_practice_lines(&self, limit: i64) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT p.practice_date, s.title, s.artist, p.bpm, p.minutes, p.note
            FROM practicerecord p
            JOIN song s ON s.id = p.song_id
            ORDER BY p.practice_date DESC, p.id DESC
            LIMIT ?1
            "#,
        )?;
        let rows = stmt.query_map(params![limit], |row| {
            let date: String = row.get(0)?;
            let title: String = row.get(1)?;
            let artist: String = row.get(2)?;
            let bpm: i64 = row.get(3)?;
            let minutes: i64 = row.get(4)?;
            let note: String = row.get(5)?;
            Ok(format!(
                "- {date} | {title} ({artist}) | BPM {bpm} | {minutes}分 | メモ: {}",
                if note.is_empty() { "なし" } else { &note }
            ))
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn practice_count(&self) -> Result<i64> {
        self.conn
            .query_row("SELECT COUNT(*) FROM practicerecord", [], |row| row.get(0))
            .map_err(Into::into)
    }

    pub fn seed_practices(&self, count: i64) -> Result<()> {
        let existing = self.practice_count()?;
        if existing >= count {
            return Ok(());
        }
        let need_songs = 8.max(count / 500);
        let song_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM song", [], |row| row.get(0))?;
        let titles = [
            "Black Dog",
            "Slow Dancing",
            "Petals",
            "Neon Highway",
            "Midnight Run",
            "Echo Chamber",
            "Rust Belt",
            "Silver Line",
        ];
        for i in song_count..need_songs {
            let title = format!("{} #{}", titles[(i as usize) % titles.len()], i + 1);
            self.upsert_song(None, &title, "Local Band", 80 + (i % 80))?;
        }
        let songs = self.list_songs()?;
        if songs.is_empty() {
            anyhow::bail!("no songs to seed");
        }
        let notes = [
            "",
            "pick exercise",
            "metronome",
            "recording take",
            "fret buzz fix",
        ];
        let today = unix_days_now();
        let tx = self.conn.unchecked_transaction()?;
        for i in existing..count {
            let song = &songs[(i as usize) % songs.len()];
            let date = ymd_from_unix_days(today - (i % 365));
            let bpm = (song.target_bpm + ((i % 31) as i64) - 15).clamp(40, 220);
            tx.execute(
                r#"INSERT INTO practicerecord (practice_date, song_id, bpm, minutes, note)
                   VALUES (?1, ?2, ?3, ?4, ?5)"#,
                params![
                    date,
                    song.id,
                    bpm,
                    10 + (i % 50),
                    notes[(i as usize) % notes.len()]
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}

pub fn unix_days_now() -> i64 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    (secs / 86_400) as i64
}

pub fn ymd_from_unix_days(z: i64) -> String {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let mut y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn today_utc() -> String {
    ymd_from_unix_days(unix_days_now())
}

pub fn bench_filter(iterations: usize) -> Result<String> {
    let db = Db::open()?;
    db.seed_practices(10_000)?;
    let mut samples = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let start = std::time::Instant::now();
        let rows = db.list_practices("Black", "metronome")?;
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        samples.push((ms, rows.len()));
    }
    samples.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let median = samples[samples.len() / 2].0;
    let p95 = samples[(samples.len() as f64 * 0.95) as usize].0;
    let rows = samples[0].1;
    Ok(format!(
        "gpui_filter_ms median={median:.3} p95={p95:.3} rows={rows} samples={}",
        samples.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unix_epoch_is_1970_01_01() {
        assert_eq!(ymd_from_unix_days(0), "1970-01-01");
        assert_eq!(ymd_from_unix_days(1), "1970-01-02");
    }

    #[test]
    fn filter_uses_song_and_note() {
        let dir = std::env::temp_dir().join(format!("gpl-test-{}", uuid::Uuid::new_v4()));
        let db = Db::open_at(&dir).unwrap();
        let id = db.upsert_song(None, "Black Dog #1", "Local", 100).unwrap();
        db.upsert_practice(None, "2024-01-02", id, 90, 20, "metronome", None)
            .unwrap();
        db.upsert_practice(None, "2024-01-03", id, 92, 15, "other", None)
            .unwrap();
        let rows = db.list_practices("Black", "metronome").unwrap();
        assert_eq!(rows.len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }
}
