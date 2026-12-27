// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Keep the owner's state when Setup runs over an existing install.
//!
//! The owner's state lives in `%LocalAppData%\Solstone`, which is also the folder
//! Velopack installs into. Setup, unlike the in-app updater, replaces that whole
//! folder: it renames it to `Solstone.<16 alphanumerics>`, installs fresh, runs the
//! new version's install hook, and only then deletes the renamed folder. The hook
//! can't cancel anything, but it runs inside that window.
//!
//! So the hook first renames that folder to `Solstone.kept.<same suffix>`, where
//! Setup's delete can't reach it, and only then carries the state back entry by
//! entry. A rename costs the same however large the segments are, which keeps it
//! inside the hook's 30-second limit. Anything it can't carry, or anything left when
//! the hook dies, stays in the kept folder and the next launch finishes the job.
//!
//! By then the app may have run and made some of the same folders again. What is
//! already in the root stays, and a kept setting it replaces is dropped. Things still
//! waiting to go to the journal are not settings: those move in beside the new ones,
//! one by one, and nothing is dropped because a folder of that name exists. A store
//! whose files only make sense together comes back whole, in place of an empty new
//! one, or waits whole beside one in use. The app reads such a store once and saves it
//! from memory, so only the launch that owns the app puts one back, before it opens.
//! State is lost only if that first rename keeps failing and an entry can't be moved
//! either, or if Setup itself fails after the hook and rolls back.
//!
//! This runs from the new version's hook, so it protects an upgrade from any older
//! version. A state-only folder (a portable install keeps its state here too) is
//! renamed the same way and has no Velopack files in it.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime};

/// Together these stay well inside the 30 seconds Setup allows the hook.
const KEEP_RETRY_FOR: Duration = Duration::from_secs(5);
const RETRY_FOR: Duration = Duration::from_secs(20);
const RETRY_EVERY: Duration = Duration::from_millis(250);
const KEPT: &str = "kept";

/// What one restore did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Restored {
    /// Entries now back in the data root.
    pub moved: usize,
    /// Entries that could not be moved, left in the kept folder for the next launch.
    pub failed: Vec<(String, String)>,
    /// Entries left in the kept folder because their place in the data root is in use.
    /// A recording's place comes free. A store's doesn't while the new one is used.
    pub waiting: usize,
    /// Entries only [`finish_interrupted_stores`] may settle, left for it.
    pub left_for_app: usize,
    /// Another launch may be the open app, so what it saves from memory isn't touched.
    beside_app: bool,
}

/// Carry the owner's state from Setup's rollback folder into `root`. With no
/// rollback folder this was a fresh install and there is nothing to do.
pub fn restore_state_from_rollback(root: &Path) -> Restored {
    restore_within(root, RETRY_FOR)
}

fn restore_within(root: &Path, retry_for: Duration) -> Restored {
    let keep_by = Instant::now() + retry_for.min(KEEP_RETRY_FOR);
    let (rollback, unread) = loop {
        let (rollback, unread) = newest_rollback_with_state(root);
        if unread.is_none() || Instant::now() >= keep_by {
            break (rollback, unread);
        }
        sleep(RETRY_EVERY);
    };
    let mut restored = match rollback {
        Some(rollback) => {
            let from = keep_out_of_setups_reach(&rollback, keep_by);
            finish(&from, root, retry_for, false)
        }
        None => Restored::default(),
    };
    if let Some(error) = unread {
        restored.fail(&folder_beside(root), &error);
    }
    restored
}

/// Finish a restore that a hook couldn't: move what's still in a kept folder back
/// into `root`. Runs on every launch, before anything reads the state. A second
/// launch, or a command-line call, runs it beside the open app too, so every move is
/// one rename into a place that is free, and whole stores are left for
/// [`finish_interrupted_stores`].
///
/// Kept folders are processed newest-first. A folder that couldn't be read or moved
/// in full holds back every older one, so older state never takes its place. If the
/// kept folders can't all be listed, the newest isn't known and none is touched.
pub fn finish_interrupted_restore(root: &Path) -> Restored {
    finish_kept_folders(root, true)
}

/// Finish the rest, whole stores included. Only for the launch that holds the
/// single-instance lock, before it opens any of them.
pub fn finish_interrupted_stores(root: &Path) -> Restored {
    finish_kept_folders(root, false)
}

fn finish_kept_folders(root: &Path, beside_app: bool) -> Restored {
    let mut restored = Restored::default();
    let (kept, unread) = list_kept_folders(root);
    if let Some(error) = unread {
        restored.fail(&folder_beside(root), &error);
        return restored;
    }
    for folder in kept {
        if !restored.failed.is_empty() {
            restored.failed.push((
                folder.display().to_string(),
                "held back until the newer kept folder is restored".to_string(),
            ));
            continue;
        }
        let this = finish(&folder, root, Duration::ZERO, beside_app);
        restored.moved += this.moved;
        restored.waiting += this.waiting;
        restored.left_for_app += this.left_for_app;
        restored.failed.extend(this.failed);
        // Taking anything out of an older folder would make it look the newest to
        // the launch that settles these.
        if restored.left_for_app > 0 {
            break;
        }
    }
    restored
}

/// Whether `update-auth` state may still be waiting in a kept folder from an
/// interrupted Setup-over-install.
///
/// Fails closed (`true`) when `root`'s parent cannot be read (while `root` exists),
/// when any `Solstone.kept.*` directory cannot be listed, or when any kept directory
/// still holds an `update-auth` entry. Unrelated pending entries (such as `segments`
/// or `logs`) return `false`.
pub fn update_auth_restore_pending(root: &Path) -> bool {
    restore_pending(root, "update-auth")
}

/// Browser receipts and their open and finalized bytes must be restored together.
pub fn browser_restore_pending(root: &Path) -> bool {
    restore_pending(root, "browser-intake")
}

fn restore_pending(root: &Path, store: &str) -> bool {
    let (Some(parent), Some(name)) = (root.parent(), root.file_name().and_then(OsStr::to_str))
    else {
        return root.exists();
    };
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    let prefix = format!("{name}.{KEPT}.").to_ascii_lowercase();
    let entries = match fs::read_dir(parent) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound && !root.exists() => return false,
        Err(_) => return true,
    };
    for entry in entries {
        let Ok(entry) = entry else {
            return true;
        };
        let matches_prefix = entry
            .file_name()
            .to_str()
            .is_some_and(|n| n.to_ascii_lowercase().starts_with(&prefix));
        if !matches_prefix {
            continue;
        }
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            return true;
        };
        if !meta.is_dir() {
            continue;
        }
        let Ok(children) = fs::read_dir(&path) else {
            return true;
        };
        for child in children {
            let Ok(child) = child else {
                return true;
            };
            if child
                .file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case(store)
            {
                return true;
            }
        }
    }
    false
}

/// Uninstall removes the owner's state, and that includes a kept folder.
pub fn remove_kept_state(root: &Path) {
    for kept in kept_folders(root) {
        let _ = fs::remove_dir_all(kept);
    }
}

/// Rename the rollback folder away from the path Setup will delete, leaving an empty
/// folder there for Setup to remove. If the rename fails, the state is no worse off
/// than before: it is moved from where it is, and Setup deletes what remains.
fn keep_out_of_setups_reach(rollback: &Path, keep_by: Instant) -> PathBuf {
    let kept = rollback
        .file_name()
        .and_then(OsStr::to_str)
        .and_then(|name| name.rsplit_once('.'))
        .map(|(stem, suffix)| rollback.with_file_name(format!("{stem}.{KEPT}.{suffix}")));
    let Some(kept) = kept else {
        return rollback.to_path_buf();
    };
    // A scanner can briefly hold a file open in the folder Setup just renamed.
    while fs::rename(rollback, &kept).is_err() {
        if Instant::now() >= keep_by {
            return rollback.to_path_buf();
        }
        sleep(RETRY_EVERY);
    }
    let _ = fs::create_dir(rollback);
    kept
}

/// Move the state back, retrying what fails until `retry_for` runs out. The folder
/// goes only once all of it has been read and none of the state is left.
fn finish(from: &Path, root: &Path, retry_for: Duration, beside_app: bool) -> Restored {
    let deadline = Instant::now() + retry_for;
    let mut moved = 0;
    loop {
        let mut pass = Restored {
            beside_app,
            ..Restored::default()
        };
        pass.settle_all(from, root, "", Kind::Settings);
        moved += pass.moved;
        pass.moved = moved;
        if pass.failed.is_empty() && pass.waiting == 0 && pass.left_for_app == 0 {
            let _ = fs::remove_dir_all(from);
        }
        if pass.failed.is_empty() || Instant::now() >= deadline {
            return pass;
        }
        sleep(RETRY_EVERY);
    }
}

/// What a folder holds, which decides what happens to an entry the root also has.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Settings, records and caches: the one in the root stays, the kept one goes.
    Settings,
    /// Things waiting to go to the journal, each a folder or file named for itself.
    Items,
    /// Recordings, one folder per window, open (`N.incomplete`) or closed (`N`).
    Recordings,
    /// Set-aside recordings, where the name is a window and any free suffix.
    SetAside,
}

/// Folders the app makes again on its own while older entries still wait in the kept
/// one. Both sides are merged one level at a time, by path under the data root.
fn shared_folder(key: &str) -> Option<Kind> {
    Some(match key {
        "segments" => Kind::Recordings,
        "segments/quarantine" => Kind::SetAside,
        "browser-intake" | "glow" | "agent-sessions" => Kind::Settings,
        "import"
        | "import/windows-share"
        | "browser-intake/open"
        | "browser-intake/outbox"
        | "browser-intake/receipts"
        | "glow/outbox"
        | "agent-sessions/claude_code"
        | "agent-sessions/claude_code/final"
        | "agent-sessions/codex"
        | "agent-sessions/codex/final"
        | "obsidian/outbox"
        | "obsidian/aside"
        | "local-import" => Kind::Items,
        // A file per window, a few folders down, or one per journal.
        _ if key.starts_with("obsidian/outbox/")
            || key.starts_with("obsidian/aside/")
            || key.starts_with("local-import/") =>
        {
            Kind::Items
        }
        _ => return None,
    })
}

/// Stores holding changes not yet closed into something that can go, beside the record
/// those changes are read against. Reading the owner's files again can't bring back a
/// version that has changed since, or tell that a file is gone.
const WHOLE_STORES: [&str; 2] = ["obsidian", "folders"];

/// Whether the open app reads this once and later saves all of it from memory, over
/// anything put there since.
fn is_saved_from_memory(key: &str) -> bool {
    WHOLE_STORES.contains(&key)
        || [
            "local-import",
            "screenshots",
            "browser-intake",
            PRIVATE_PERIODS,
        ]
        .contains(&key)
}

/// The times the owner kept private. Losing one lets its screenshots go.
const PRIVATE_PERIODS: &str = "private-intervals.json";

/// Added to a store's name in the kept folder for the empty one it replaced.
const UNUSED: &str = ".unused";

const OPEN_WINDOW: &str = ".incomplete";

impl Restored {
    fn fail(&mut self, path: &Path, error: &io::Error) {
        self.failed
            .push((path.display().to_string(), error.to_string()));
    }

    /// Settle every entry of `from` against `to`. An entry that couldn't be read is a
    /// failure, never an entry that isn't there.
    fn settle_all(&mut self, from: &Path, to: &Path, key: &str, kind: Kind) {
        let (names, unread) = list(from);
        if let Some(error) = unread {
            self.fail(from, &error);
        }
        for name in names {
            if key.is_empty() && (is_velopack_entry(&name) || is_unused_store(&name)) {
                continue;
            }
            if let Err(error) = self.settle(from, to, key, kind, &name) {
                self.fail(&from.join(&name), &error);
            }
        }
    }

    fn settle(
        &mut self,
        from_dir: &Path,
        to_dir: &Path,
        key: &str,
        kind: Kind,
        name: &OsStr,
    ) -> io::Result<()> {
        let from = from_dir.join(name);
        let lower = name.to_string_lossy().to_ascii_lowercase();
        let key = if key.is_empty() {
            lower
        } else {
            format!("{key}/{lower}")
        };
        let is_folder = fs::symlink_metadata(&from)?.is_dir();
        if self.beside_app && is_saved_from_memory(&key) {
            self.left_for_app += 1;
            return Ok(());
        }
        let shared = shared_folder(&key).filter(|_| is_folder || kind != Kind::Items);

        let to = match kind {
            Kind::SetAside => super::next_quarantine_path(to_dir, &name.to_string_lossy()),
            _ => to_dir.join(name),
        };
        let taken = if kind == Kind::Recordings && shared.is_none() && is_folder {
            window_is_taken(to_dir, &name.to_string_lossy())?
        } else {
            is_present(&to)?
        };
        if !taken {
            rename(&from, &to)?;
            self.moved += 1;
            return Ok(());
        }

        if WHOLE_STORES.contains(&key.as_str()) {
            return self.settle_store(&from, &to, &key);
        }
        if key == PRIVATE_PERIODS {
            if screenshots_source::privacy::join(&from, &to)? {
                return remove(&from);
            }
            self.waiting += 1;
            return Ok(());
        }
        if let Some(shared) = shared {
            if !is_folder || !is_real_folder(&to)? {
                self.waiting += 1;
                return Ok(());
            }
            // The owner turned this source off, so nothing here may go until it is
            // turned on again. The mark that says so has to be there first.
            let (held, still_held) = (from.join("held"), to.join("held"));
            if key.starts_with("agent-sessions/") && is_present(&held)? && !is_present(&still_held)?
            {
                if self.beside_app {
                    self.left_for_app += 1;
                    return Ok(());
                }
                if !is_off_and_empty(&to)? {
                    self.waiting += 1;
                    return Ok(());
                }
                rename(&held, &still_held)?;
                self.moved += 1;
            }
            let unsettled = (self.failed.len(), self.waiting, self.left_for_app);
            self.settle_all(&from, &to, &key, shared);
            if (self.failed.len(), self.waiting, self.left_for_app) == unsettled {
                fs::remove_dir(&from)?;
            }
            return Ok(());
        }
        // A collision can be a pending batch on one side and a terminal
        // decision on the other. Never silently prefer the pending copy.
        if !is_folder
            && key.starts_with("browser-intake/receipts/")
            && key.ends_with(".json")
            && fs::read(&from)? != fs::read(&to)?
        {
            self.waiting += 1;
            return Ok(());
        }
        // A folder of things waiting to go is never dropped for its name.
        if is_folder && kind != Kind::Settings {
            self.waiting += 1;
            return Ok(());
        }
        remove(&from)
    }

    /// Settle a store the root also has. One in use stays as it is, and the kept one
    /// waits whole, except for files already closed: those can go on their own.
    fn settle_store(&mut self, from: &Path, to: &Path, key: &str) -> io::Result<()> {
        if !is_real_folder(from)? || !is_real_folder(to)? {
            self.waiting += 1;
            return Ok(());
        }
        if !holds_anything(to)? {
            let mut unused = from.as_os_str().to_owned();
            unused.push(UNUSED);
            let unused = PathBuf::from(unused);
            if is_present(&unused)? {
                remove(&unused)?;
            }
            rename(to, &unused)?;
            rename(from, to)?;
            self.moved += 1;
            return Ok(());
        }
        let failed = self.failed.len();
        for closed in ["outbox", "aside"] {
            let shared = shared_folder(&format!("{key}/{closed}")).is_some();
            if shared && is_present(&from.join(closed))? {
                self.settle(from, to, key, Kind::Settings, OsStr::new(closed))?;
            }
        }
        if self.failed.len() == failed {
            if !holds_anything(from)? {
                return remove(from);
            }
            self.waiting += 1;
        }
        Ok(())
    }
}

/// Whether a store has anything in it. The app makes the folders and an empty log at
/// every start, even for a source the owner never turned on. A folder record with no
/// folders in it does count: confirming a new journal writes one, and an older record
/// put back over it would send to that journal without being set up for it.
fn holds_anything(store: &Path) -> io::Result<bool> {
    let (names, unread) = list(store);
    if let Some(error) = unread {
        return Err(error);
    }
    for name in names {
        let path = store.join(&name);
        let meta = fs::symlink_metadata(&path)?;
        let empty = if meta.is_dir() {
            !holds_anything(&path)?
        } else {
            name == "pending.log" && meta.is_file() && meta.len() == 0
        };
        if !empty {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether an agent source is off with nothing staged, so marking it held stops
/// nothing the owner asked for. One that was never turned on has no mark of its own.
fn is_off_and_empty(source: &Path) -> io::Result<bool> {
    for folder in [source.to_path_buf(), source.join("final")] {
        if !is_present(&folder)? {
            continue;
        }
        let (names, unread) = list(&folder);
        if let Some(error) = unread {
            return Err(error);
        }
        if names
            .iter()
            .any(|name| name.to_string_lossy().starts_with("agent_"))
        {
            return Ok(false);
        }
    }
    let state = match fs::read(source.join("state.json")) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(true),
        state => state?,
    };
    Ok(serde_json::from_slice::<serde_json::Value>(&state)
        .is_ok_and(|state| state["enabled"] == false && state["once"].is_null()))
}

/// An empty store moved out of the way. It goes with the kept folder.
fn is_unused_store(name: &OsStr) -> bool {
    name.to_string_lossy()
        .to_ascii_lowercase()
        .strip_suffix(UNUSED)
        .is_some_and(|store| WHOLE_STORES.contains(&store))
}

/// Whether the root has a recording for this window, open or closed. A second one
/// would be merged with it or set aside for good, so it waits. The app closes a
/// window by renaming open to closed: looking in that order can't miss it.
fn window_is_taken(segments: &Path, name: &str) -> io::Result<bool> {
    let window = name.strip_suffix(OPEN_WINDOW).unwrap_or(name);
    Ok(
        is_present(&segments.join(format!("{window}{OPEN_WINDOW}")))?
            || is_present(&segments.join(window))?,
    )
}

/// Whether this is a folder itself, not a link to one somewhere else.
fn is_real_folder(path: &Path) -> io::Result<bool> {
    Ok(fs::symlink_metadata(path)?.is_dir())
}

/// Only "not found" means nothing is there. Any other error is an error.
fn is_present(path: &Path) -> io::Result<bool> {
    let looked = fs::symlink_metadata(path);
    #[cfg(test)]
    let looked = tests::refuse_look(path).and(looked);
    match looked {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

/// Remove one entry the root already has. A link goes, never what it points at.
fn remove(path: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path)?.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path).or_else(|_| fs::remove_dir(path))
    }
}

fn rename(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(test)]
    tests::refuse_move(from)?;
    fs::rename(from, to)
}

/// A folder's entries in name order, and the error that ended the listing early. With
/// an error there may be more, so nothing may be concluded from what is missing.
fn list(dir: &Path) -> (Vec<OsString>, Option<io::Error>) {
    let mut names = Vec::new();
    let unread = (|| {
        for entry in fs::read_dir(dir)? {
            #[cfg(test)]
            tests::cut_listing_short(dir, names.len())?;
            names.push(entry?.file_name());
        }
        #[cfg(test)]
        tests::cut_listing_short(dir, usize::MAX)?;
        Ok(())
    })()
    .err();
    names.sort();
    (names, unread)
}

/// The folder that holds the data root, and so any folder Setup renamed.
fn folder_beside(root: &Path) -> PathBuf {
    match root.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

/// The folders beside the root whose names pass `matches`, newest first, and the error
/// that kept any of them from being seen.
fn folders_beside(
    root: &Path,
    matches: impl Fn(&OsStr) -> bool,
) -> (Vec<PathBuf>, Option<io::Error>) {
    let parent = folder_beside(root);
    let (names, mut unread) = list(&parent);
    if unread
        .as_ref()
        .is_some_and(|error| error.kind() == io::ErrorKind::NotFound)
    {
        unread = None;
    }
    let mut folders: Vec<(SystemTime, PathBuf)> = Vec::new();
    for name in names.into_iter().filter(|name| matches(name)) {
        let path = parent.join(name);
        match fs::metadata(&path) {
            Ok(meta) if meta.is_dir() => {
                folders.push((meta.modified().unwrap_or(SystemTime::UNIX_EPOCH), path));
            }
            Ok(_) => {}
            Err(error) => unread = Some(error),
        }
    }
    // Newest first with deterministic tiebreak so an older interrupted Setup never
    // shadows and drops a newer restore (including update-auth state).
    folders.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    (folders.into_iter().map(|(_, path)| path).collect(), unread)
}

fn list_kept_folders(root: &Path) -> (Vec<PathBuf>, Option<io::Error>) {
    let Some(name) = root.file_name().and_then(OsStr::to_str) else {
        return (Vec::new(), None);
    };
    let prefix = format!("{name}.{KEPT}.").to_ascii_lowercase();
    folders_beside(root, |name| {
        name.to_str()
            .is_some_and(|name| name.to_ascii_lowercase().starts_with(&prefix))
    })
}

/// The kept folders that can be seen, newest first.
fn kept_folders(root: &Path) -> Vec<PathBuf> {
    list_kept_folders(root).0
}

/// Whether `exe` is the installed app in `root`, so that Setup replaced the data
/// root. An install placed elsewhere (`--installto`) leaves the data root alone.
pub fn is_installed_in(exe: &Path, root: &Path) -> bool {
    let install_root = exe.parent().and_then(Path::parent);
    match (
        install_root.and_then(|path| path.canonicalize().ok()),
        root.canonicalize().ok(),
    ) {
        (Some(install_root), Some(root)) => install_root == root,
        _ => false,
    }
}

/// The folder Setup just renamed is the most recently changed one holding state.
/// An older one, left behind when Setup failed to delete it, is passed over.
fn newest_rollback_with_state(root: &Path) -> (Option<PathBuf>, Option<io::Error>) {
    let Some(name) = root.file_name().and_then(OsStr::to_str) else {
        return (None, None);
    };
    let (folders, unread) = folders_beside(root, |candidate| is_rollback_name(candidate, name));
    (folders.into_iter().find(|path| has_state(path)), unread)
}

fn is_rollback_name(candidate: &OsStr, root_name: &str) -> bool {
    let Some(candidate) = candidate.to_str() else {
        return false;
    };
    let Some((stem, suffix)) = candidate.rsplit_once('.') else {
        return false;
    };
    stem.eq_ignore_ascii_case(root_name)
        && suffix.len() == 16
        && suffix.chars().all(|c| c.is_ascii_alphanumeric())
}

/// A folder that can't be read in full may hold state, so it counts as holding some.
fn has_state(rollback: &Path) -> bool {
    let (names, unread) = list(rollback);
    unread.is_some() || names.iter().any(|name| !is_velopack_entry(name))
}

/// Setup writes its own copies of these into the new root. Everything else in the
/// folder is the owner's, including anything a future version starts keeping there.
fn is_velopack_entry(name: &OsStr) -> bool {
    let name = name.to_string_lossy();
    name.eq_ignore_ascii_case("current")
        || name.eq_ignore_ascii_case("packages")
        || Path::new(name.as_ref())
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::atomic::{AtomicU32, Ordering};

    const ROLLBACK: &str = "Solstone.aB3dE6gH9jK2mN5p";
    const KEPT_FOLDER: &str = "Solstone.kept.aB3dE6gH9jK2mN5p";
    const KEPT_FOLDER_SETUP: &str = "Solstone.kept.aB3dE6gH9jK2mN5p/setup.json";
    static NEXT: AtomicU32 = AtomicU32::new(0);

    thread_local! {
        /// Folders whose listing ends in an error: after how many entries, how often.
        static CUT_SHORT: RefCell<BTreeMap<PathBuf, (usize, u32)>> = RefCell::default();
        static REFUSED: RefCell<BTreeSet<PathBuf>> = RefCell::default();
        static UNSEEN: RefCell<BTreeSet<PathBuf>> = RefCell::default();
    }

    fn denied() -> io::Error {
        io::Error::from(io::ErrorKind::PermissionDenied)
    }

    pub(super) fn cut_listing_short(dir: &Path, seen: usize) -> io::Result<()> {
        CUT_SHORT.with_borrow_mut(|faults| match faults.get_mut(dir) {
            Some((after, times)) if seen >= *after && *times > 0 => {
                *times -= 1;
                Err(denied())
            }
            _ => Ok(()),
        })
    }

    pub(super) fn refuse_move(from: &Path) -> io::Result<()> {
        if REFUSED.with_borrow(|refused| refused.contains(from)) {
            return Err(denied());
        }
        Ok(())
    }

    pub(super) fn refuse_look(path: &Path) -> io::Result<()> {
        if UNSEEN.with_borrow(|unseen| unseen.contains(path)) {
            return Err(denied());
        }
        Ok(())
    }

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!(
                "setup-over-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(dir.join("Solstone")).unwrap();
            Self(dir)
        }

        fn root(&self) -> PathBuf {
            self.0.join("Solstone")
        }

        fn write(&self, relative: &str, text: &str) {
            let path = self.0.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        fn read(&self, relative: &str) -> Option<String> {
            fs::read_to_string(self.0.join(relative)).ok()
        }

        fn exists(&self, relative: &str) -> bool {
            fs::symlink_metadata(self.0.join(relative)).is_ok()
        }

        /// End the listing of `relative` in an error after `after` entries.
        fn cut_short(&self, relative: &str, after: usize, times: u32) {
            let dir = if relative.is_empty() {
                self.0.clone()
            } else {
                self.0.join(relative)
            };
            CUT_SHORT.with_borrow_mut(|faults| faults.insert(dir, (after, times)));
        }

        fn refuse(&self, relative: &str) {
            REFUSED.with_borrow_mut(|refused| refused.insert(self.0.join(relative)));
        }

        fn clear_faults(&self) {
            CUT_SHORT.with_borrow_mut(BTreeMap::clear);
            REFUSED.with_borrow_mut(BTreeSet::clear);
        }

        /// An ordinary start: what any launch does, then what only the app may.
        fn launch(&self) -> Restored {
            let beside = finish_interrupted_restore(&self.root());
            let mut restored = finish_interrupted_stores(&self.root());
            restored.moved += beside.moved;
            restored
        }

        /// Every file under the folder this test runs in, with its text.
        fn files(&self) -> BTreeMap<String, String> {
            fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<String, String>) {
                for entry in fs::read_dir(dir).unwrap() {
                    let path = entry.unwrap().path();
                    if path.is_dir() {
                        walk(base, &path, out);
                    } else {
                        let name = path.strip_prefix(base).unwrap().to_string_lossy();
                        out.insert(name.replace('\\', "/"), fs::read_to_string(&path).unwrap());
                    }
                }
            }
            let mut out = BTreeMap::new();
            walk(&self.0, &self.0, &mut out);
            out
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn installed_prior(scratch: &Scratch, rollback: &str) {
        scratch.write(&format!("{rollback}/current/app.exe"), "old app");
        scratch.write(&format!("{rollback}/packages/old.nupkg"), "old package");
        scratch.write(&format!("{rollback}/Update.exe"), "old updater");
        scratch.write(&format!("{rollback}/sol.exe"), "stub from an older name");
    }

    fn fresh_install(scratch: &Scratch) {
        scratch.write("Solstone/current/app.exe", "new app");
        scratch.write("Solstone/packages/new.nupkg", "new package");
        scratch.write("Solstone/Update.exe", "new updater");
    }

    #[test]
    fn setup_over_an_install_keeps_the_owners_state_and_the_new_app() {
        let scratch = Scratch::new();
        installed_prior(&scratch, ROLLBACK);
        fresh_install(&scratch);
        scratch.write(&format!("{ROLLBACK}/pairing.json"), "pairing");
        scratch.write(&format!("{ROLLBACK}/setup.json"), "setup");
        scratch.write(
            &format!("{ROLLBACK}/segments/015000_300/screen.mp4"),
            "held",
        );
        scratch.write(&format!("{ROLLBACK}/logs/solstone.log"), "log");

        let restored = restore_state_from_rollback(&scratch.root());

        assert_eq!(restored.moved, 4);
        assert!(restored.failed.is_empty());
        assert_eq!(scratch.read("Solstone/pairing.json").unwrap(), "pairing");
        assert_eq!(scratch.read("Solstone/setup.json").unwrap(), "setup");
        assert_eq!(
            scratch
                .read("Solstone/segments/015000_300/screen.mp4")
                .unwrap(),
            "held"
        );
        assert_eq!(scratch.read("Solstone/current/app.exe").unwrap(), "new app");
        assert_eq!(scratch.read("Solstone/Update.exe").unwrap(), "new updater");
        assert!(scratch.read("Solstone/packages/old.nupkg").is_none());
        assert!(scratch.read("Solstone/sol.exe").is_none());
        assert!(!scratch.0.join(KEPT_FOLDER).exists());
    }

    #[test]
    fn a_state_only_folder_from_a_portable_install_comes_back_too() {
        let scratch = Scratch::new();
        fresh_install(&scratch);
        scratch.write(&format!("{ROLLBACK}/pairing.json"), "pairing");

        assert_eq!(restore_state_from_rollback(&scratch.root()).moved, 1);
        assert_eq!(scratch.read("Solstone/pairing.json").unwrap(), "pairing");
    }

    #[test]
    fn a_fresh_install_has_nothing_to_restore() {
        let scratch = Scratch::new();
        fresh_install(&scratch);
        scratch.write("Solstone.old/pairing.json", "not a rollback folder");
        scratch.write("Solstone.aB3dE6gH9jK2mN5pX/pairing.json", "wrong length");
        scratch.write("Other.aB3dE6gH9jK2mN5p/pairing.json", "another app");

        assert_eq!(
            restore_state_from_rollback(&scratch.root()),
            Restored::default()
        );
        assert!(scratch.read("Solstone/pairing.json").is_none());
    }

    #[test]
    fn what_the_new_install_already_has_is_not_replaced() {
        let scratch = Scratch::new();
        fresh_install(&scratch);
        scratch.write("Solstone/setup.json", "already here");
        scratch.write(&format!("{ROLLBACK}/setup.json"), "from the rollback");

        let restored = restore_state_from_rollback(&scratch.root());

        assert_eq!(restored.moved, 0);
        assert!(restored.failed.is_empty());
        assert_eq!(scratch.read("Solstone/setup.json").unwrap(), "already here");
    }

    #[test]
    fn a_leftover_rollback_loses_to_the_newer_one_and_one_with_no_state_is_skipped() {
        let scratch = Scratch::new();
        fresh_install(&scratch);
        scratch.write("Solstone.olderOlderOlder1/pairing.json", "old pairing");
        scratch.write("Solstone.olderOlderOlder1/stale.json", "old state");
        sleep(Duration::from_millis(50));
        scratch.write(&format!("{ROLLBACK}/pairing.json"), "current pairing");
        installed_prior(&scratch, "Solstone.noStateNoStateNo1");

        let restored = restore_state_from_rollback(&scratch.root());

        assert_eq!(restored.moved, 1);
        assert_eq!(
            scratch.read("Solstone/pairing.json").unwrap(),
            "current pairing"
        );
        assert!(scratch.read("Solstone/stale.json").is_none());
    }

    #[test]
    fn a_failed_restore_keeps_the_state_out_of_setups_reach_and_the_next_launch_finishes_it() {
        let scratch = Scratch::new();
        scratch.write(&format!("{ROLLBACK}/setup.json"), "setup");
        scratch.write(
            &format!("{ROLLBACK}/segments/015000_300/screen.mp4"),
            "held",
        );
        // With the root missing, every move fails.
        fs::remove_dir_all(scratch.root()).unwrap();

        let restored = restore_within(&scratch.root(), Duration::ZERO);

        assert_eq!(restored.moved, 0);
        assert_eq!(restored.failed.len(), 2);
        // What Setup does next: delete the folder it renamed.
        fs::remove_dir_all(scratch.0.join(ROLLBACK)).unwrap();
        assert_eq!(scratch.read(KEPT_FOLDER_SETUP).unwrap(), "setup");

        fresh_install(&scratch);
        let finished = finish_interrupted_restore(&scratch.root());

        assert_eq!(finished.moved, 2);
        assert!(finished.failed.is_empty());
        assert_eq!(scratch.read("Solstone/setup.json").unwrap(), "setup");
        assert_eq!(
            scratch
                .read("Solstone/segments/015000_300/screen.mp4")
                .unwrap(),
            "held"
        );
        assert!(!scratch.0.join(KEPT_FOLDER).exists());
    }

    const OLDER: &str = "Solstone.kept.olderOlderOlder1";
    const NEWER: &str = "Solstone.kept.newerNewerNewer2";

    /// Two kept folders, `NEWER` last changed after `OLDER`.
    fn two_kept(scratch: &Scratch, older: &[(&str, &str)], newer: &[(&str, &str)]) {
        for (folder, entries) in [(OLDER, older), (NEWER, newer)] {
            for (name, text) in entries {
                scratch.write(&format!("{folder}/{name}"), text);
            }
            sleep(Duration::from_millis(60));
        }
        let kept = kept_folders(&scratch.root());
        assert_eq!(kept[0].file_name().unwrap(), OsStr::new(NEWER));
    }

    #[test]
    fn an_older_recording_survives_a_new_segments_folder() {
        let scratch = Scratch::new();
        fresh_install(&scratch);
        scratch.write(&format!("{KEPT_FOLDER}/segments/100/audio.flac"), "older");
        scratch.write(&format!("{KEPT_FOLDER}/segments/90.incomplete/a.pcm"), "o");
        scratch.write("Solstone/segments/200/audio.flac", "newer");

        let restored = scratch.launch();

        assert_eq!((restored.moved, restored.waiting), (2, 0));
        assert!(restored.failed.is_empty());
        assert!(!scratch.exists(KEPT_FOLDER));
        let settled = scratch.files();
        for _ in 0..3 {
            assert_eq!(scratch.launch(), Restored::default());
            assert_eq!(scratch.files(), settled);
        }
        for (path, text) in [
            ("100/audio.flac", "older"),
            ("90.incomplete/a.pcm", "o"),
            ("200/audio.flac", "newer"),
        ] {
            assert_eq!(settled[&format!("Solstone/segments/{path}")], text);
        }
    }

    #[test]
    fn a_recording_waits_while_its_window_is_taken_open_or_closed() {
        for kept in ["100", "100.incomplete"] {
            for live in ["100", "100.incomplete"] {
                let scratch = Scratch::new();
                fresh_install(&scratch);
                let kept_file = format!("{KEPT_FOLDER}/segments/{kept}/audio.flac");
                let live_file = format!("Solstone/segments/{live}/audio.flac");
                scratch.write(&kept_file, "older");
                scratch.write(&live_file, "newer");

                for _ in 0..3 {
                    let restored = scratch.launch();
                    assert_eq!((restored.moved, restored.waiting), (0, 1));
                    assert!(restored.failed.is_empty(), "waiting is not a failure");
                    assert_eq!(scratch.read(&kept_file).unwrap(), "older");
                    assert_eq!(scratch.read(&live_file).unwrap(), "newer");
                    assert!(!scratch.exists("Solstone/segments/quarantine"));
                }

                // The journal has the newer one, so its window is free again.
                fs::remove_dir_all(scratch.0.join(format!("Solstone/segments/{live}"))).unwrap();
                assert_eq!(scratch.launch().moved, 1);
                assert_eq!(
                    scratch
                        .read(&format!("Solstone/segments/{kept}/audio.flac"))
                        .unwrap(),
                    "older"
                );
                assert!(!scratch.exists(KEPT_FOLDER));
            }
        }
    }

    #[test]
    fn two_kept_recordings_of_one_window_come_back_one_at_a_time() {
        let scratch = Scratch::new();
        fresh_install(&scratch);
        scratch.write(&format!("{KEPT_FOLDER}/segments/100/audio.flac"), "closed");
        scratch.write(
            &format!("{KEPT_FOLDER}/segments/100.incomplete/audio.flac"),
            "open",
        );
        scratch.write("Solstone/segments/200/audio.flac", "newer");

        let restored = scratch.launch();
        assert_eq!((restored.moved, restored.waiting), (1, 1));
        assert!(!scratch.exists("Solstone/segments/100.incomplete"));
        fs::remove_dir_all(scratch.0.join("Solstone/segments/100")).unwrap();
        let restored = scratch.launch();
        assert_eq!((restored.moved, restored.waiting), (1, 0));
        assert!(!scratch.exists(KEPT_FOLDER));
    }

    #[test]
    fn set_aside_recordings_with_one_name_are_both_kept_with_their_markers() {
        let scratch = Scratch::new();
        fresh_install(&scratch);
        for (folder, text) in [(KEPT_FOLDER, "older"), ("Solstone", "newer")] {
            scratch.write(&format!("{folder}/segments/quarantine/7/audio.flac"), text);
            scratch.write(&format!("{folder}/segments/quarantine/7/.mark"), text);
        }

        let restored = scratch.launch();

        assert_eq!((restored.moved, restored.waiting), (1, 0));
        for (name, text) in [("7", "newer"), ("7-2", "older")] {
            for file in ["audio.flac", ".mark"] {
                assert_eq!(
                    scratch
                        .read(&format!("Solstone/segments/quarantine/{name}/{file}"))
                        .unwrap(),
                    text
                );
            }
        }
        assert!(!scratch.exists(KEPT_FOLDER));
    }

    #[test]
    fn everything_waiting_for_the_journal_moves_in_beside_what_is_there() {
        let items = [
            "import/item/source.json",
            "import/windows-share/item/file.jpg",
            "browser-intake/open/item/period.json",
            "browser-intake/outbox/item/period.json",
            "browser-intake/receipts/item.json",
            "glow/outbox/ready-item/finish.json",
            "obsidian/outbox/20260102/item_300/1-0/obsidian_item.jsonl",
            "obsidian/outbox/20260101/120000_300/1-0/obsidian_item.jsonl",
            "obsidian/aside/20260101/item_300/1-0/obsidian_item.jsonl",
            "agent-sessions/claude_code/agent_item.json",
            "agent-sessions/claude_code/final/agent_item.json",
            "agent-sessions/codex/agent_item.json",
        ];
        let settings = [
            "browser-intake/pending-pages.json",
            "glow/settings.json",
            "import/recent.json",
            "agent-sessions/claude_code/state.json",
            "logs/solstone.log",
        ];
        let scratch = Scratch::new();
        fresh_install(&scratch);
        for item in items {
            scratch.write(
                &format!("{KEPT_FOLDER}/{}", item.replace("item", "older")),
                item,
            );
            scratch.write(
                &format!("Solstone/{}", item.replace("item", "newer")),
                "newer",
            );
        }
        for name in settings {
            scratch.write(&format!("{KEPT_FOLDER}/{name}"), "older");
            scratch.write(&format!("Solstone/{name}"), "newer");
        }

        let restored = scratch.launch();

        assert!(restored.failed.is_empty(), "{:?}", restored.failed);
        assert_eq!((restored.moved, restored.waiting), (items.len(), 0));
        for item in items {
            for (stem, text) in [("older", item), ("newer", "newer")] {
                assert_eq!(
                    scratch
                        .read(&format!("Solstone/{}", item.replace("item", stem)))
                        .as_deref(),
                    Some(text),
                    "{item}"
                );
            }
        }
        for name in settings {
            assert_eq!(scratch.read(&format!("Solstone/{name}")).unwrap(), "newer");
        }
        assert!(!scratch.exists(KEPT_FOLDER));
    }

    #[test]
    fn the_same_file_on_both_sides_is_left_once() {
        let scratch = Scratch::new();
        fresh_install(&scratch);
        for name in [
            "browser-intake/receipts/batch.json",
            "obsidian/outbox/20260101/120000_300/1-0/obsidian_same.jsonl",
            "agent-sessions/codex/agent_same.json",
        ] {
            scratch.write(&format!("{KEPT_FOLDER}/{name}"), "same");
            scratch.write(&format!("Solstone/{name}"), "same");
        }

        assert_eq!(scratch.launch(), Restored::default());
        assert!(!scratch.exists(KEPT_FOLDER));
    }

    #[test]
    fn an_item_folder_with_a_taken_name_is_never_dropped() {
        let scratch = Scratch::new();
        fresh_install(&scratch);
        scratch.write(&format!("{KEPT_FOLDER}/import/item/file.bin"), "older");
        scratch.write("Solstone/import/item/file.bin", "newer");

        assert_eq!(scratch.launch().waiting, 1);
        assert_eq!(
            scratch
                .read(&format!("{KEPT_FOLDER}/import/item/file.bin"))
                .unwrap(),
            "older"
        );
    }

    const NOTE_STORE: [&str; 6] = [
        "source.json",
        "pending.log",
        "tables/vault.json",
        "close-commit.json",
        "close-staging/20260101/120000_300/file.jsonl",
        "outbox/20260101/120000_300/1-0/obsidian_older.jsonl",
    ];

    fn older_note_store(scratch: &Scratch) {
        for name in NOTE_STORE {
            scratch.write(&format!("{KEPT_FOLDER}/obsidian/{name}"), "older");
        }
    }

    /// What the app makes at every start, before the owner turns notes on.
    fn empty_note_store(scratch: &Scratch) {
        for folder in ["tables", "outbox", "aside"] {
            fs::create_dir_all(scratch.root().join("obsidian").join(folder)).unwrap();
        }
        scratch.write("Solstone/obsidian/pending.log", "");
    }

    #[test]
    fn a_store_comes_back_whole_in_place_of_an_empty_new_one() {
        let scratch = Scratch::new();
        fresh_install(&scratch);
        older_note_store(&scratch);
        empty_note_store(&scratch);

        for moved in [1, 0, 0] {
            let restored = scratch.launch();
            assert_eq!((restored.moved, restored.waiting), (moved, 0));
            assert!(restored.failed.is_empty(), "{:?}", restored.failed);
            for name in NOTE_STORE {
                assert_eq!(
                    scratch
                        .read(&format!("Solstone/obsidian/{name}"))
                        .as_deref(),
                    Some("older"),
                    "{name}"
                );
            }
            assert!(!scratch.exists(KEPT_FOLDER));
        }
    }

    #[test]
    fn a_store_stopped_halfway_back_is_finished_at_the_next_launch() {
        let scratch = Scratch::new();
        fresh_install(&scratch);
        older_note_store(&scratch);
        // Keeps the kept folder, and the empty store in it, for another launch.
        scratch.write(&format!("{KEPT_FOLDER}/segments/100/audio.flac"), "older");
        scratch.write("Solstone/segments/100/audio.flac", "newer");
        let kept_store = scratch.0.join(KEPT_FOLDER).join("obsidian");
        for _ in 0..2 {
            empty_note_store(&scratch);
            REFUSED.with_borrow_mut(|refused| refused.insert(kept_store.clone()));
            assert_eq!(scratch.launch().failed.len(), 1);
            REFUSED.with_borrow_mut(BTreeSet::clear);
            for name in NOTE_STORE {
                assert!(scratch.exists(&format!("{KEPT_FOLDER}/obsidian/{name}")));
            }
        }
        empty_note_store(&scratch);

        let restored = scratch.launch();

        assert_eq!((restored.moved, restored.waiting), (1, 1));
        assert!(restored.failed.is_empty(), "{:?}", restored.failed);
        for name in NOTE_STORE {
            assert!(scratch.exists(&format!("Solstone/obsidian/{name}")));
        }
        assert_eq!(scratch.launch().moved, 0);
        assert!(!scratch.exists("Solstone/obsidian.unused"));
    }

    #[test]
    fn a_store_waits_whole_beside_one_in_use_and_its_closed_files_go() {
        for used in ["source.json", "pending.log", "tables/vault.json"] {
            let scratch = Scratch::new();
            fresh_install(&scratch);
            older_note_store(&scratch);
            empty_note_store(&scratch);
            scratch.write(&format!("Solstone/obsidian/{used}"), "newer");
            let (closed, whole) = NOTE_STORE.split_last().unwrap();

            for moved in [1, 0, 0] {
                let restored = scratch.launch();
                assert_eq!((restored.moved, restored.waiting), (moved, 1), "{used}");
                assert!(restored.failed.is_empty(), "{:?}", restored.failed);
                assert!(scratch.exists(&format!("Solstone/obsidian/{closed}")));
                for name in whole {
                    assert_eq!(
                        scratch
                            .read(&format!("{KEPT_FOLDER}/obsidian/{name}"))
                            .as_deref(),
                        Some("older"),
                        "{name}"
                    );
                    let live = scratch.read(&format!("Solstone/obsidian/{name}"));
                    assert_ne!(live.as_deref(), Some("older"), "{name}");
                }
                assert_eq!(
                    scratch.read(&format!("Solstone/obsidian/{used}")).unwrap(),
                    "newer"
                );
            }
            remove_kept_state(&scratch.root());
            assert!(!scratch.exists(KEPT_FOLDER));
        }
    }

    #[test]
    fn a_new_store_that_cannot_be_read_is_not_taken_for_empty() {
        let scratch = Scratch::new();
        fresh_install(&scratch);
        older_note_store(&scratch);
        empty_note_store(&scratch);
        scratch.write("Solstone/obsidian/tables/vault.json", "newer");
        scratch.cut_short("Solstone/obsidian/tables", 0, 1);

        assert_eq!(scratch.launch().failed.len(), 1);

        assert_eq!(
            scratch.read("Solstone/obsidian/tables/vault.json").unwrap(),
            "newer"
        );
        for name in NOTE_STORE {
            assert!(scratch.exists(&format!("{KEPT_FOLDER}/obsidian/{name}")));
        }
    }

    #[test]
    fn a_place_that_cannot_be_looked_at_is_not_taken_for_free() {
        for (kept, live) in [
            ("segments/100/audio.flac", "segments/100"),
            ("segments/100.incomplete/audio.flac", "segments/100"),
            ("import/item/file.bin", "import/item"),
            ("setup.json", "setup.json"),
            ("obsidian/pending.log", "obsidian"),
        ] {
            let scratch = Scratch::new();
            fresh_install(&scratch);
            scratch.write(&format!("{KEPT_FOLDER}/{kept}"), "older");
            fs::create_dir_all(scratch.root().join("segments")).unwrap();
            fs::create_dir_all(scratch.root().join("import")).unwrap();
            let hidden = scratch.root().join(live);
            UNSEEN.with_borrow_mut(|unseen| unseen.insert(hidden));

            let restored = scratch.launch();
            assert_eq!((restored.moved, restored.failed.len()), (0, 1), "{kept}");
            assert!(scratch.exists(&format!("{KEPT_FOLDER}/{kept}")), "{kept}");

            UNSEEN.with_borrow_mut(BTreeSet::clear);
            assert_eq!(scratch.launch().moved, 1, "{kept}");
            assert!(!scratch.exists(KEPT_FOLDER), "{kept}");
        }
    }

    #[test]
    fn a_file_where_a_shared_folder_belongs_leaves_the_other_side_waiting() {
        for name in ["segments", "import", "obsidian"] {
            for file_is_kept in [true, false] {
                let scratch = Scratch::new();
                fresh_install(&scratch);
                let (file, folder) = if file_is_kept {
                    (KEPT_FOLDER, "Solstone")
                } else {
                    ("Solstone", KEPT_FOLDER)
                };
                scratch.write(&format!("{file}/{name}"), "file");
                scratch.write(&format!("{folder}/{name}/100/item"), "folder");
                let before = scratch.files();

                for _ in 0..2 {
                    let restored = scratch.launch();
                    let case = format!("{name}, kept file {file_is_kept}");
                    assert_eq!((restored.moved, restored.waiting), (0, 1), "{case}");
                    assert!(restored.failed.is_empty(), "{case}");
                    assert_eq!(scratch.files(), before, "{case}");
                }
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_a_folder_elsewhere_is_not_moved_into() {
        for name in ["segments", "import", "obsidian"] {
            let scratch = Scratch::new();
            fresh_install(&scratch);
            scratch.write(&format!("{KEPT_FOLDER}/{name}/100/item"), "older");
            let elsewhere = scratch.0.join("elsewhere");
            fs::create_dir_all(&elsewhere).unwrap();
            std::os::unix::fs::symlink(&elsewhere, scratch.root().join(name)).unwrap();

            let restored = scratch.launch();

            assert_eq!((restored.moved, restored.waiting), (0, 1), "{name}");
            assert!(restored.failed.is_empty(), "{name}");
            assert!(scratch.exists(&format!("{KEPT_FOLDER}/{name}/100/item")));
            assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0, "{name}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_kept_folder_that_cannot_be_looked_at_holds_everything_back() {
        let scratch = Scratch::new();
        fresh_install(&scratch);
        scratch.write(KEPT_FOLDER_SETUP, "older");
        let broken = scratch.0.join(NEWER);
        std::os::unix::fs::symlink(scratch.0.join("missing"), &broken).unwrap();

        let restored = scratch.launch();
        assert_eq!((restored.moved, restored.failed.len()), (0, 1));
        assert!(scratch.exists(KEPT_FOLDER_SETUP));

        fs::remove_file(&broken).unwrap();
        assert_eq!(scratch.launch().moved, 1);
    }

    #[test]
    fn an_unused_kept_store_leaves_nothing_waiting() {
        let scratch = Scratch::new();
        fresh_install(&scratch);
        fs::create_dir_all(scratch.0.join(KEPT_FOLDER).join("obsidian/tables")).unwrap();
        scratch.write(&format!("{KEPT_FOLDER}/obsidian/pending.log"), "");
        scratch.write("Solstone/obsidian/source.json", "newer");

        assert_eq!(scratch.launch(), Restored::default());
        assert!(!scratch.exists(KEPT_FOLDER));
        assert!(scratch.exists("Solstone/obsidian/source.json"));
    }

    #[test]
    fn a_folder_record_waits_beside_a_newer_one_and_replaces_an_empty_one() {
        for name in ["folders/ledger.json"] {
            let kept = format!("{KEPT_FOLDER}/{name}");
            let live = format!("Solstone/{name}");
            for used in [true, false] {
                let scratch = Scratch::new();
                fresh_install(&scratch);
                scratch.write(&kept, "older");
                let folder = scratch.0.join(&live);
                fs::create_dir_all(folder.parent().unwrap()).unwrap();
                if used {
                    scratch.write(&live, "newer");
                }

                let restored = scratch.launch();

                assert!(restored.failed.is_empty(), "{:?}", restored.failed);
                assert_eq!(restored.waiting, usize::from(used), "{name}");
                let expected = if used { "newer" } else { "older" };
                assert_eq!(scratch.read(&live).unwrap(), expected, "{name}");
                assert_eq!(scratch.exists(&kept), used, "{name}");
            }
        }
    }

    #[test]
    fn agent_sessions_the_owner_turned_off_come_back_only_beside_a_source_that_is_off() {
        const OFF: &str = r#"{"enabled":false,"once":null}"#;
        for (case, live, comes_back) in [
            ("never read", &[][..], true),
            ("never turned on", &[("state.json", OFF)], true),
            ("off", &[("state.json", OFF), ("held", "")], true),
            (
                "on",
                &[("state.json", r#"{"enabled":true,"once":null}"#)],
                false,
            ),
            (
                "sending once",
                &[("state.json", r#"{"enabled":false,"once":"job"}"#)],
                false,
            ),
            (
                "sent once, still waiting",
                &[("state.json", OFF), ("agent_newer.json", "")],
                false,
            ),
            (
                "a last reply still waiting",
                &[("state.json", OFF), ("final/agent_newer.json", "")],
                false,
            ),
            ("unreadable", &[("state.json", "new")], false),
        ] {
            let scratch = Scratch::new();
            fresh_install(&scratch);
            let kept = format!("{KEPT_FOLDER}/agent-sessions/codex");
            let root = "Solstone/agent-sessions/codex";
            scratch.write(&format!("{kept}/agent_older.json"), "older");
            scratch.write(&format!("{kept}/held"), "");
            fs::create_dir_all(scratch.0.join(root)).unwrap();
            for (name, text) in live {
                scratch.write(&format!("{root}/{name}"), text);
            }

            for _ in 0..2 {
                let restored = scratch.launch();
                assert!(restored.failed.is_empty(), "{case}: {:?}", restored.failed);
                assert_eq!(restored.waiting, usize::from(!comes_back), "{case}");
            }
            assert_eq!(
                scratch.exists(&format!("{root}/agent_older.json")),
                comes_back,
                "{case}"
            );
            assert_eq!(
                scratch.exists(&format!("{root}/held")),
                comes_back,
                "{case}"
            );
            assert_eq!(scratch.exists(KEPT_FOLDER), !comes_back, "{case}");
        }
    }

    #[test]
    fn agent_sessions_are_marked_held_before_any_of_them_moves() {
        let scratch = Scratch::new();
        fresh_install(&scratch);
        let kept = format!("{KEPT_FOLDER}/agent-sessions/codex");
        let root = "Solstone/agent-sessions/codex";
        scratch.write(&format!("{kept}/agent_older.json"), "older");
        scratch.write(&format!("{kept}/held"), "");
        fs::create_dir_all(scratch.0.join(root)).unwrap();

        let mark = scratch.0.join(format!("{kept}/held"));
        REFUSED.with_borrow_mut(|refused| refused.insert(mark));
        assert_eq!(scratch.launch().failed.len(), 1);
        assert!(!scratch.exists(&format!("{root}/agent_older.json")));

        REFUSED.with_borrow_mut(BTreeSet::clear);
        scratch.cut_short(root, 0, 1);
        assert_eq!(scratch.launch().failed.len(), 1);
        assert!(!scratch.exists(&format!("{root}/held")));

        let session = scratch.0.join(format!("{kept}/agent_older.json"));
        REFUSED.with_borrow_mut(|refused| refused.insert(session));
        assert_eq!(scratch.launch().failed.len(), 1);
        assert!(scratch.exists(&format!("{root}/held")));

        REFUSED.with_borrow_mut(BTreeSet::clear);
        assert!(scratch.launch().failed.is_empty());
        assert!(scratch.exists(&format!("{root}/agent_older.json")));
        assert!(!scratch.exists(KEPT_FOLDER));
    }

    #[test]
    fn the_newer_of_two_kept_folders_still_wins_when_its_stores_are_left_for_the_app() {
        const STORES: [&str; 5] = [
            "folders/ledger.json",
            "local-import/import-discovery.json",
            "obsidian/source.json",
            "private-intervals.json",
            "screenshots/ledger.json",
        ];
        for moves_first in [
            "hotkey.json",
            "segments/90/audio.flac",
            "update-auth/state.json",
        ] {
            let scratch = Scratch::new();
            fresh_install(&scratch);
            let older = STORES.map(|name| (name, "[]"));
            let newer = STORES.map(|name| (name, "[ ]"));
            two_kept(
                &scratch,
                &[&older[..], &[(moves_first, "x")]].concat(),
                &newer,
            );

            let beside = finish_interrupted_restore(&scratch.root());
            assert_eq!((beside.moved, beside.left_for_app), (0, 5));
            assert!(beside.failed.is_empty(), "{:?}", beside.failed);
            let restored = scratch.launch();

            assert!(restored.failed.is_empty(), "{:?}", restored.failed);
            for name in STORES.iter().filter(|name| **name != PRIVATE_PERIODS) {
                let live = scratch.read(&format!("Solstone/{name}")).unwrap();
                assert_eq!(live, "[ ]", "{name}, {moves_first}");
            }
            assert!(scratch.exists(&format!("Solstone/{moves_first}")));
        }
    }

    #[test]
    fn a_stopped_import_watch_stays_stopped_and_a_half_done_import_is_kept() {
        const WATCH: &str = "local-import/import-discovery.json";
        const HALF_DONE: &str = "local-import/pair/takeout-photos.json";
        let scratch = Scratch::new();
        fresh_install(&scratch);
        for name in [WATCH, HALF_DONE] {
            scratch.write(&format!("{KEPT_FOLDER}/{name}"), "older");
        }
        scratch.write(&format!("Solstone/{WATCH}"), "newer");
        fs::create_dir_all(scratch.0.join("Solstone/local-import/pair")).unwrap();

        let restored = scratch.launch();
        assert!(restored.failed.is_empty(), "{:?}", restored.failed);
        assert_eq!(restored.waiting, 0);
        assert_eq!(scratch.read(&format!("Solstone/{WATCH}")).unwrap(), "newer");
        assert_eq!(
            scratch.read(&format!("Solstone/{HALF_DONE}")).unwrap(),
            "older"
        );
        assert!(!scratch.exists(KEPT_FOLDER));

        fs::remove_file(scratch.0.join("Solstone").join(WATCH)).unwrap();
        scratch.launch();
        assert!(!scratch.exists(&format!("Solstone/{WATCH}")));
    }

    #[test]
    fn private_periods_from_both_sides_are_kept() {
        let period = |start: i64, end: Option<i64>| {
            let at = |ms| serde_json::json!({"ms": ms, "offset_s": 0});
            serde_json::json!({"start": at(start), "end": end.map(at)})
        };
        let older = serde_json::json!([period(10, Some(20)), period(30, None)]).to_string();
        let newer = serde_json::json!([period(70, Some(80)), period(90, None)]).to_string();
        let scratch = Scratch::new();
        fresh_install(&scratch);
        scratch.write(&format!("{KEPT_FOLDER}/{PRIVATE_PERIODS}"), &older);
        scratch.write(&format!("Solstone/{PRIVATE_PERIODS}"), &newer);

        let restored = scratch.launch();

        assert!(restored.failed.is_empty(), "{:?}", restored.failed);
        assert!(!scratch.exists(KEPT_FOLDER));
        let live = scratch
            .read(&format!("Solstone/{PRIVATE_PERIODS}"))
            .unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&live).unwrap(),
            serde_json::json!([
                period(10, Some(20)),
                period(30, Some(70)),
                period(70, Some(80)),
                period(90, None),
            ])
        );
    }

    #[test]
    fn private_periods_that_cannot_be_read_are_left_as_they_are() {
        for (older, newer) in [("[]", "damaged"), ("damaged", "[]")] {
            let scratch = Scratch::new();
            fresh_install(&scratch);
            scratch.write(&format!("{KEPT_FOLDER}/{PRIVATE_PERIODS}"), older);
            scratch.write(&format!("Solstone/{PRIVATE_PERIODS}"), newer);
            let before = scratch.files();

            let restored = scratch.launch();

            assert_eq!((restored.moved, restored.waiting), (0, 1));
            assert!(restored.failed.is_empty(), "{:?}", restored.failed);
            assert_eq!(scratch.files(), before);
        }
    }

    #[test]
    fn a_launch_beside_the_open_app_leaves_what_the_app_saves_from_memory() {
        for name in [
            "obsidian/source.json",
            "obsidian/outbox/note.json",
            "folders/ledger.json",
            "local-import/import-discovery.json",
            "screenshots/ledger.json",
            "private-intervals.json",
            "agent-sessions/codex/held",
        ] {
            for made_again in [true, false] {
                let store = name.rsplit_once('/').map_or("", |(store, _)| store);
                let scratch = Scratch::new();
                fresh_install(&scratch);
                scratch.write(&format!("{KEPT_FOLDER}/{name}"), "older");
                scratch.write(&format!("{KEPT_FOLDER}/glow/outbox/note.json"), "older");
                if made_again || store.starts_with("agent-sessions") {
                    fs::create_dir_all(scratch.0.join("Solstone").join(store)).unwrap();
                }

                let beside = finish_interrupted_restore(&scratch.root());

                assert_eq!((beside.moved, beside.left_for_app), (1, 1), "{name}");
                assert_eq!(beside.waiting, 0, "{name}");
                assert!(beside.failed.is_empty(), "{name}");
                assert!(scratch.exists(&format!("{KEPT_FOLDER}/{name}")), "{name}");
                assert!(!scratch.exists(&format!("Solstone/{name}")), "{name}");
                assert!(scratch.exists("Solstone/glow/outbox/note.json"));
            }
        }
    }

    #[test]
    fn a_waiting_recording_does_not_hold_up_updates_or_older_folders() {
        let scratch = Scratch::new();
        fresh_install(&scratch);
        for name in ["setup.json", "update-auth/state.json"] {
            scratch.write(&format!("Solstone/{name}"), "newer");
        }
        scratch.write("Solstone/segments/100/audio.flac", "newer");
        two_kept(
            &scratch,
            &[("segments/90/audio.flac", "oldest")],
            &[
                ("setup.json", "older"),
                ("update-auth/state.json", "older"),
                ("segments/100/audio.flac", "older"),
            ],
        );
        assert!(update_auth_restore_pending(&scratch.root()));

        let restored = scratch.launch();

        assert_eq!((restored.moved, restored.waiting), (1, 1));
        assert!(!update_auth_restore_pending(&scratch.root()));
        for name in ["setup.json", "update-auth/state.json"] {
            assert_eq!(scratch.read(&format!("Solstone/{name}")).unwrap(), "newer");
            assert!(!scratch.exists(&format!("{NEWER}/{name}")));
        }
        assert!(scratch.exists("Solstone/segments/90/audio.flac"));
        assert!(scratch.exists(&format!("{NEWER}/segments/100/audio.flac")));
        assert!(!scratch.exists(OLDER));
    }

    #[test]
    fn update_auth_the_root_lacks_is_moved_in_never_dropped() {
        let scratch = Scratch::new();
        fresh_install(&scratch);
        scratch.write(&format!("{KEPT_FOLDER}/update-auth/state.json"), "older");
        scratch.write(&format!("{KEPT_FOLDER}/segments/100/audio.flac"), "older");
        scratch.write("Solstone/segments/100/audio.flac", "newer");

        assert_eq!(scratch.launch().waiting, 1);
        assert_eq!(
            scratch.read("Solstone/update-auth/state.json").unwrap(),
            "older"
        );
        assert!(!update_auth_restore_pending(&scratch.root()));
    }

    #[test]
    fn a_refused_move_in_a_newer_folder_holds_back_every_older_one() {
        for refused in ["update-auth", "segments/100"] {
            let scratch = Scratch::new();
            fresh_install(&scratch);
            scratch.write("Solstone/setup.json", "live");
            scratch.write("Solstone/segments/300/audio.flac", "live");
            two_kept(
                &scratch,
                &[
                    ("setup.json", "older"),
                    ("update-auth/state.json", "older"),
                    ("segments/100/audio.flac", "older"),
                    ("segments/90/audio.flac", "older"),
                ],
                &[
                    ("update-auth/state.json", "newer"),
                    ("segments/100/audio.flac", "newer"),
                    ("segments/200/audio.flac", "newer"),
                ],
            );
            let older = |scratch: &Scratch| {
                let mut files = scratch.files();
                files.retain(|name, _| name.starts_with(OLDER));
                files
            };
            let untouched = older(&scratch);
            scratch.refuse(&format!("{NEWER}/{refused}"));

            for _ in 0..2 {
                let restored = scratch.launch();
                assert_eq!(restored.failed.len(), 2, "{:?}", restored.failed);
                assert!(scratch.exists("Solstone/segments/200/audio.flac"));
                assert!(scratch.exists(&format!("{NEWER}/{refused}")));
                assert_eq!(older(&scratch), untouched);
            }

            scratch.clear_faults();
            let restored = scratch.launch();
            assert!(restored.failed.is_empty(), "{:?}", restored.failed);
            assert_eq!(
                scratch.read("Solstone/update-auth/state.json").unwrap(),
                "newer"
            );
            assert_eq!(
                scratch.read("Solstone/segments/100/audio.flac").unwrap(),
                "newer"
            );
            assert!(scratch.exists("Solstone/segments/90/audio.flac"));
            assert_eq!(
                restored.waiting, 1,
                "the older recording of that window waits for it"
            );
            assert!(scratch.exists(&format!("{OLDER}/segments/100/audio.flac")));
            assert!(!scratch.exists(NEWER));
        }
    }

    #[test]
    fn a_listing_that_ends_early_deletes_nothing_it_did_not_see() {
        for unread in [
            "".to_string(),
            NEWER.to_string(),
            format!("{NEWER}/segments"),
        ] {
            for after in [0, 1] {
                let scratch = Scratch::new();
                fresh_install(&scratch);
                scratch.write("Solstone/segments/300/audio.flac", "live");
                two_kept(
                    &scratch,
                    &[
                        ("pairing.json", "older"),
                        ("segments/90/audio.flac", "older"),
                    ],
                    &[
                        ("pairing.json", "newer"),
                        ("segments/100/audio.flac", "newer"),
                        ("segments/200/audio.flac", "newer"),
                    ],
                );
                let texts = |scratch: &Scratch| {
                    let mut texts: Vec<String> = scratch.files().into_values().collect();
                    texts.sort();
                    texts
                };
                let before = texts(&scratch);
                scratch.cut_short(&unread, after, u32::MAX);

                for _ in 0..2 {
                    let restored = scratch.launch();
                    assert!(!restored.failed.is_empty(), "{unread} after {after}");
                    assert_eq!(texts(&scratch), before, "{unread} after {after}");
                    assert!(scratch.exists(&format!("{OLDER}/pairing.json")));
                    assert!(scratch.exists(&format!("{OLDER}/segments/90")));
                }

                scratch.clear_faults();
                assert!(scratch.launch().failed.is_empty());
                assert_eq!(scratch.read("Solstone/pairing.json").unwrap(), "newer");
                for window in ["90", "100", "200", "300"] {
                    assert!(scratch.exists(&format!("Solstone/segments/{window}")));
                }
                assert!(!scratch.exists(NEWER) && !scratch.exists(OLDER));
            }
        }
    }

    #[test]
    fn the_hook_reads_again_when_it_cannot_see_the_folder_setup_renamed() {
        let scratch = Scratch::new();
        installed_prior(&scratch, ROLLBACK);
        fresh_install(&scratch);
        scratch.write(&format!("{ROLLBACK}/setup.json"), "setup");
        scratch.cut_short("", 0, 1);

        let restored = restore_state_from_rollback(&scratch.root());

        assert_eq!(restored.moved, 1);
        assert!(restored.failed.is_empty());
        assert_eq!(scratch.read("Solstone/setup.json").unwrap(), "setup");
    }

    #[test]
    fn a_rollback_folder_that_cannot_be_read_is_kept_from_setup() {
        let scratch = Scratch::new();
        fresh_install(&scratch);
        scratch.write(&format!("{ROLLBACK}/setup.json"), "setup");
        scratch.cut_short(ROLLBACK, 0, u32::MAX);
        scratch.cut_short(KEPT_FOLDER, 0, u32::MAX);

        let restored = restore_within(&scratch.root(), Duration::ZERO);

        assert_eq!(restored.failed.len(), 1);
        fs::remove_dir_all(scratch.0.join(ROLLBACK)).unwrap();
        scratch.clear_faults();
        assert_eq!(scratch.launch().moved, 1);
        assert_eq!(scratch.read("Solstone/setup.json").unwrap(), "setup");
    }

    #[test]
    fn a_waiting_recording_costs_the_hook_no_time() {
        let scratch = Scratch::new();
        scratch.write(&format!("{ROLLBACK}/segments/100/audio.flac"), "older");
        scratch.write("Solstone/segments/100/audio.flac", "newer");

        let started = Instant::now();
        let restored = restore_state_from_rollback(&scratch.root());

        assert_eq!(restored.waiting, 1);
        assert!(started.elapsed() < KEEP_RETRY_FOR);
        assert!(scratch.exists(&format!("{KEPT_FOLDER}/segments/100/audio.flac")));
    }

    #[test]
    fn uninstall_removes_kept_folders_with_things_still_waiting() {
        let scratch = Scratch::new();
        two_kept(
            &scratch,
            &[("segments/90/audio.flac", "older")],
            &[("segments/100/audio.flac", "older")],
        );
        scratch.write("Solstone/segments/100/audio.flac", "newer");
        scratch.write("SolstoneJournal/config.toml", "another app");
        assert_eq!(scratch.launch().waiting, 1);
        assert!(scratch.exists(NEWER));

        remove_kept_state(&scratch.root());

        assert!(!scratch.exists(NEWER) && !scratch.exists(OLDER));
        assert!(scratch.exists("SolstoneJournal/config.toml"));
    }

    #[test]
    fn a_launch_with_nothing_interrupted_does_nothing() {
        let scratch = Scratch::new();
        fresh_install(&scratch);
        scratch.write("Solstone/setup.json", "setup");

        assert_eq!(
            finish_interrupted_restore(&scratch.root()),
            Restored::default()
        );
        assert_eq!(scratch.read("Solstone/setup.json").unwrap(), "setup");
    }

    #[test]
    fn uninstall_removes_a_kept_folder_and_nothing_else() {
        let scratch = Scratch::new();
        scratch.write(KEPT_FOLDER_SETUP, "setup");
        scratch.write("SolstoneJournal/config.toml", "another app");

        remove_kept_state(&scratch.root());

        assert!(!scratch.0.join(KEPT_FOLDER).exists());
        assert_eq!(
            scratch.read("SolstoneJournal/config.toml").unwrap(),
            "another app"
        );
    }

    #[test]
    fn only_the_app_installed_in_the_data_root_touches_it() {
        let scratch = Scratch::new();
        fresh_install(&scratch);
        scratch.write("Elsewhere/current/app.exe", "installed with --installto");

        assert!(is_installed_in(
            &scratch.root().join("current/app.exe"),
            &scratch.root()
        ));
        assert!(!is_installed_in(
            &scratch.0.join("Elsewhere/current/app.exe"),
            &scratch.root()
        ));
    }

    #[test]
    fn kept_folders_restore_newest_first_preserving_newer_update_auth() {
        let scratch = Scratch::new();
        fresh_install(&scratch);
        let older = "Solstone.kept.zzzzzzzzzzzzzzz1";
        let newer = "Solstone.kept.aaaaaaaaaaaaaaa2";
        scratch.write(
            &format!("{older}/update-auth/state.json"),
            r#"{"policy_generation":1}"#,
        );
        sleep(Duration::from_millis(60));
        scratch.write(
            &format!("{newer}/update-auth/state.json"),
            r#"{"policy_generation":2}"#,
        );
        // Touch the newer kept folder's own mtime so directory mtime is strictly newer.
        scratch.write(&format!("{newer}/marker.tmp"), "new");
        fs::remove_file(scratch.0.join(format!("{newer}/marker.tmp"))).unwrap();

        let ordered = kept_folders(&scratch.root());
        assert_eq!(ordered.len(), 2);
        assert_eq!(ordered[0].file_name().unwrap(), OsStr::new(newer));
        assert_eq!(ordered[1].file_name().unwrap(), OsStr::new(older));

        assert!(update_auth_restore_pending(&scratch.root()));
        let finished = finish_interrupted_restore(&scratch.root());
        assert!(finished.failed.is_empty());
        assert_eq!(
            scratch.read("Solstone/update-auth/state.json").unwrap(),
            r#"{"policy_generation":2}"#
        );
        assert!(!update_auth_restore_pending(&scratch.root()));
        assert!(!scratch.0.join(older).exists());
        assert!(!scratch.0.join(newer).exists());
    }

    #[test]
    fn update_auth_restore_pending_distinguishes_update_auth_from_unrelated_entries() {
        let scratch = Scratch::new();
        fresh_install(&scratch);
        assert!(!update_auth_restore_pending(&scratch.root()));

        scratch.write(
            &format!("{KEPT_FOLDER}/segments/015000_300/screen.mp4"),
            "held",
        );
        scratch.write(&format!("{KEPT_FOLDER}/logs/solstone.log"), "log");
        assert!(
            !update_auth_restore_pending(&scratch.root()),
            "unrelated pending owner entries must not stall the updater"
        );

        scratch.write(
            &format!("{KEPT_FOLDER}/update-auth/state.json"),
            r#"{"policy_generation":2}"#,
        );
        assert!(
            update_auth_restore_pending(&scratch.root()),
            "pending update-auth entry must report restore pending"
        );

        let finished = finish_interrupted_restore(&scratch.root());
        assert!(finished.failed.is_empty());
        assert!(!update_auth_restore_pending(&scratch.root()));
        assert_eq!(
            scratch.read("Solstone/update-auth/state.json").unwrap(),
            r#"{"policy_generation":2}"#
        );
    }

    #[test]
    fn setup_over_restore_preserves_gen2_update_auth_intact() {
        let scratch = Scratch::new();
        installed_prior(&scratch, ROLLBACK);
        fresh_install(&scratch);
        let gen2 = r#"{"v":1,"policy_generation":2}"#;
        scratch.write(&format!("{ROLLBACK}/update-auth/state.json"), gen2);
        scratch.write(
            &format!("{ROLLBACK}/update-auth/cache/trust.cbor"),
            "bundle-g2",
        );

        let restored = restore_state_from_rollback(&scratch.root());
        assert_eq!(restored.moved, 1);
        assert!(restored.failed.is_empty());
        assert_eq!(
            scratch.read("Solstone/update-auth/state.json").unwrap(),
            gen2
        );
        assert_eq!(
            scratch
                .read("Solstone/update-auth/cache/trust.cbor")
                .unwrap(),
            "bundle-g2"
        );
        assert!(!update_auth_restore_pending(&scratch.root()));
    }
}
