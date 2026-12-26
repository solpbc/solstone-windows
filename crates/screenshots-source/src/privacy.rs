// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Device-local capture exclusions, independent of pairing and source setup.
//! One writer and both automatic readers share this object. An unfinished
//! interval on disk covers everything up to recovery, never just the last tick.

use crate::rules::snipping_tool_time;
use serde::{Deserialize, Serialize};
use std::fs::{self, File, Metadata};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Moment {
    pub ms: i64,
    pub offset_s: i32,
}

impl Moment {
    fn local(self) -> i64 {
        self.ms.div_euclid(1000) + i64::from(self.offset_s)
    }
}

#[derive(Serialize, Deserialize)]
struct Interval {
    start: Moment,
    end: Option<Moment>,
}

/// Put an older record's intervals in front of a newer one's, for a record that was
/// left behind. Neither may be open in the app. One still unfinished ends where the
/// newer record starts, which can only keep more back. `false` if either can't be
/// read as a record, with both left as they are.
pub fn join(older: &Path, newer: &Path) -> io::Result<bool> {
    let read = |path| Ok::<_, io::Error>(serde_json::from_slice::<Vec<Interval>>(&fs::read(path)?));
    let (Ok(mut rows), Ok(later)) = (read(older)?, read(newer)?) else {
        return Ok(false);
    };
    if let (Some(last), Some(next)) = (rows.last_mut(), later.first()) {
        last.end = last.end.or(Some(next.start));
    }
    rows.extend(later);
    save(newer, &rows)?;
    Ok(true)
}

fn save(path: &Path, rows: &[Interval]) -> io::Result<()> {
    let temp = path.with_extension("new");
    let mut file = File::create(&temp)?;
    file.write_all(&serde_json::to_vec(rows)?)?;
    file.sync_all()?;
    drop(file);
    fs::rename(temp, path)
}

pub struct History {
    path: PathBuf,
    intervals: Mutex<Option<Vec<Interval>>>,
}

fn unavailable() -> io::Error {
    io::Error::other("screenshot exclusions unavailable")
}

impl History {
    pub fn open(dir: &Path, now: Moment) -> Self {
        let path = dir.join("private-intervals.json");
        let history = Self {
            path,
            intervals: Mutex::new(None),
        };
        if history.recover(now).is_err() {
            tracing::warn!("screenshot exclusions unavailable");
        }
        history
    }

    fn recover(&self, now: Moment) -> io::Result<()> {
        let mut state = self.intervals.lock().map_err(|_| unavailable())?;
        let mut rows: Vec<Interval> = match fs::read(&self.path) {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(err) if err.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(err) => return Err(err),
        };
        if let Some(row) = rows.last_mut().filter(|row| row.end.is_none()) {
            row.end = Some(now);
            self.save(&rows)?;
        }
        *state = Some(rows);
        Ok(())
    }

    fn save(&self, rows: &[Interval]) -> io::Result<()> {
        save(&self.path, rows)
    }

    pub fn begin(&self, start: Moment) -> io::Result<()> {
        let mut state = self.intervals.lock().map_err(|_| unavailable())?;
        let rows = state.as_mut().ok_or_else(unavailable)?;
        if rows.last().is_some_and(|row| row.end.is_none()) {
            return Err(unavailable());
        }
        rows.push(Interval { start, end: None });
        if let Err(e) = self.save(rows) {
            rows.pop();
            return Err(e);
        }
        Ok(())
    }

    pub fn end(&self, end: Moment) -> io::Result<()> {
        let mut state = self.intervals.lock().map_err(|_| unavailable())?;
        let rows = state.as_mut().ok_or_else(unavailable)?;
        let last = rows
            .last_mut()
            .filter(|row| row.end.is_none())
            .ok_or_else(unavailable)?;
        last.end = Some(end);
        if let Err(e) = self.save(rows) {
            rows.last_mut().unwrap().end = None;
            return Err(e);
        }
        Ok(())
    }

    pub fn excludes(&self, path: &Path, created: Option<i64>, modified: i64) -> io::Result<bool> {
        let state = self.intervals.lock().map_err(|_| unavailable())?;
        let rows = state.as_ref().ok_or_else(unavailable)?;
        if rows.is_empty() {
            return Ok(false);
        }
        let named = path
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(snipping_tool_time);
        Ok(rows.iter().rev().any(|row| {
            let end = row.end.unwrap_or(Moment {
                ms: i64::MAX,
                offset_s: 0,
            });
            let between = |t| (row.start.ms.min(end.ms)..=row.start.ms.max(end.ms)).contains(&t);
            between(modified)
                || created.is_some_and(between)
                || named.is_some_and(|t| {
                    let (a, b) = (row.start.local(), end.local());
                    (a.min(b)..=a.max(b)).contains(&t.as_local_secs())
                })
        }))
    }

    pub fn check(&self, path: &Path, meta: &Metadata) -> io::Result<()> {
        let ms = |t: std::time::SystemTime| {
            t.duration_since(UNIX_EPOCH)
                .ok()
                .and_then(|d| i64::try_from(d.as_millis()).ok())
        };
        if self.excludes(
            path,
            meta.created().ok().and_then(ms),
            ms(meta.modified()?).unwrap_or_default(),
        )? {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "private screenshot",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(ms: i64) -> Moment {
        Moment { ms, offset_s: 3600 }
    }

    #[test]
    fn both_local_boundary_seconds_survive_travel_and_restart() {
        let d = tempfile::tempdir().unwrap();
        let a = History::open(d.path(), at(0));
        a.begin(at(1900)).unwrap();
        assert!(a.begin(at(2000)).is_err());
        a.end(at(3100)).unwrap();
        let b = History::open(
            d.path(),
            Moment {
                ms: 9999,
                offset_s: -3600,
            },
        );
        for (sec, hidden) in [(0, false), (1, true), (2, true), (3, true), (4, false)] {
            assert_eq!(
                b.excludes(
                    Path::new(&format!("Screenshot 1970-01-01 01000{sec}.png")),
                    Some(9000),
                    9001
                )
                .unwrap(),
                hidden
            );
        }
        let p = Path::new("Screenshot (1).png");
        assert!(b.excludes(p, None, 1900).unwrap());
        assert!(b.excludes(p, Some(3100), 9001).unwrap());
        assert!(!b.excludes(p, Some(1899), 3101).unwrap());
    }

    #[test]
    fn persistence_failures_never_grant_entry_or_drop_a_private_interval() {
        let d = tempfile::tempdir().unwrap();
        let a = History::open(d.path(), at(0));
        let tmp = a.path.with_extension("new");
        fs::create_dir(&tmp).unwrap();
        assert!(a.begin(at(10)).is_err());
        fs::remove_dir(&tmp).unwrap();
        a.begin(at(20)).unwrap();
        fs::create_dir(&tmp).unwrap();
        assert!(a.end(at(30)).is_err());
        let p = Path::new("x.png");
        assert!(a.excludes(p, None, 35).unwrap());
        fs::remove_dir(&tmp).unwrap();
        let b = History::open(d.path(), at(40));
        assert!(b.excludes(p, None, 35).unwrap());
        assert!(!b.excludes(p, None, 41).unwrap());
        fs::write(&a.path, b"?").unwrap();
        let c = History::open(d.path(), at(50));
        assert!(c.begin(at(60)).is_err());
        assert!(c.excludes(p, None, 61).is_err());
    }
}
