// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

#[derive(Debug, PartialEq, Eq)]
pub enum Evidence {
    Proven,
    Incomplete,
    Contradictory,
    Unavailable,
}
use Evidence::*;

#[derive(Clone, Copy)]
pub struct File<'a> {
    pub name: &'a str,
    pub size: u64,
    pub sha256: &'a str,
}

pub struct Expected<'a> {
    pub segment: &'a str,
    pub stream: &'a str,
    pub files: &'a [File<'a>],
}

pub struct Descriptor<'a> {
    pub file: File<'a>,
    pub submitted: Option<&'a str>,
    pub state: &'a str,
}

pub struct Receipt<'a> {
    pub status: &'a str,
    pub segment: Option<&'a str>,
    pub original: Option<&'a str>,
    pub existing: Option<&'a str>,
    pub refused: bool,
    pub files: &'a [Descriptor<'a>],
}

pub struct Row<'a> {
    pub key: &'a str,
    pub original: Option<&'a str>,
    pub segment: Option<&'a str>,
    pub stream: Option<&'a str>,
    pub files: &'a [Descriptor<'a>],
}

pub struct Listing<'a> {
    pub version: u64,
    pub total: u64,
    pub rows: &'a [Row<'a>],
}

fn component(s: &str) -> bool {
    !matches!(s.trim(), "" | "." | "..")
        && !s.contains(['/', '\\', ':'])
        && !s.chars().any(char::is_control)
}

fn matches_file(local: &Expected<'_>, files: &[Descriptor<'_>], post: bool) -> Evidence {
    let [file] = local.files else {
        return Contradictory;
    };
    if !component(local.segment)
        || !component(local.stream)
        || !component(file.name)
        || file.sha256.len() != 64
        || !file
            .sha256
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Contradictory;
    }
    let [d] = files else {
        return if files.is_empty() {
            Incomplete
        } else {
            Contradictory
        };
    };
    if !component(d.file.name)
        || (post && d.submitted.is_none())
        || d.submitted.unwrap_or(d.file.name) != file.name
        || d.file.size != file.size
        || d.file.sha256 != file.sha256
    {
        return Contradictory;
    }
    match (post, d.state) {
        (true, "written" | "already_held") | (false, "present" | "processed") => Proven,
        (false, "missing") => Incomplete,
        _ => Contradictory,
    }
}

fn remap(requested: &str, landed: &str) -> bool {
    let (Some((start, _)), Some((other, duration))) =
        (requested.split_once('_'), landed.split_once('_'))
    else {
        return false;
    };
    start == other
        && requested != landed
        && duration.bytes().all(|b| b.is_ascii_digit())
        && duration.parse::<u64>().is_ok()
}

pub fn receipt(local: &Expected<'_>, reply: Option<&Receipt<'_>>) -> Evidence {
    let Some(r) = reply else { return Unavailable };
    if r.refused
        || [r.segment, r.original, r.existing]
            .into_iter()
            .flatten()
            .any(|s| !component(s))
    {
        return Contradictory;
    }
    let identity = match (r.status, r.segment, r.original, r.existing) {
        ("ok", Some(s), None, None) if s == local.segment => Proven,
        ("collision", Some(s), Some(o), None) if o == local.segment && remap(o, s) => Proven,
        ("duplicate", None, None, Some(s)) if s == local.segment => Proven,
        ("duplicate", None, None, Some(s)) if remap(local.segment, s) => Incomplete,
        ("duplicate", None, None, None) => Incomplete,
        _ => Contradictory,
    };
    let file = matches_file(local, r.files, true);
    if identity == Contradictory
        || file == Contradictory
        || (r.status == "duplicate" && r.files.iter().any(|d| d.state != "already_held"))
    {
        Contradictory
    } else if file == Incomplete {
        Incomplete
    } else {
        identity
    }
}

// The caller binds the authenticated day and stream and checks competing local candidates.
pub fn listing(local: &Expected<'_>, reply: Option<&Listing<'_>>) -> Evidence {
    let Some(list) = reply else {
        return Unavailable;
    };
    if list.version != 3 || list.total != list.rows.len() as u64 {
        return Contradictory;
    }
    let mut keys = std::collections::HashSet::new();
    let mut found = None;
    for row in list.rows {
        if !component(row.key) || !keys.insert(row.key) {
            return Contradictory;
        }
        let candidate = match (row.segment, row.stream) {
            (None, None) => row.key == local.segment,
            (Some(s), Some(t)) if component(s) && component(t) => {
                s == local.segment && t == local.stream
            }
            _ => return Contradictory,
        };
        if candidate
            && (row.original.is_some_and(|o| o != local.segment) || found.replace(row).is_some())
        {
            return Contradictory;
        }
    }
    match found {
        Some(row) => matches_file(local, row.files, false),
        None => Incomplete,
    }
}
