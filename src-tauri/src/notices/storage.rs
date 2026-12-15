// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Serialized, pairing-scoped, atomic storage for the 5 notice files under
//! `state_path.parent()` (`notice-alerts.json`, `notice-history-hold.json`,
//! `notice-scope.json`, `notice-feed.json`, `notice-pending.json`).

use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use journal_notices::book::NoticeBook;
use journal_notices::{binding_hash, group_digest, pending_pair, tag_for, Preferences};

pub(crate) const PENDING_FILE: &str = "notice-pending.json";
pub(crate) const SCOPE_FILE: &str = "notice-scope.json";
pub(crate) const HOLD_FILE: &str = "notice-history-hold.json";
pub(crate) const FEED_FILE: &str = "notice-feed.json";
pub(crate) const PREF_FILE: &str = "notice-alerts.json";

const ALL_NOTICE_FILES: [&str; 5] = [PREF_FILE, HOLD_FILE, SCOPE_FILE, FEED_FILE, PENDING_FILE];

static STORAGE_LOCK: Mutex<()> = Mutex::new(());
static TMP_COUNTER: AtomicU64 = AtomicU64::new(1);

pub(crate) fn encode_os_id(group: &str, tag: &str) -> String {
    format!("{group}:{tag}")
}

pub(crate) fn decode_os_id(os_id: &str) -> Option<(&str, &str)> {
    let (group, tag) = os_id.split_once(':')?;
    (!group.is_empty() && !tag.is_empty()).then_some((group, tag))
}

fn lock_storage() -> std::sync::MutexGuard<'static, ()> {
    STORAGE_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn temp_path_for(dest: &Path) -> PathBuf {
    let name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("notice");
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    dest.with_file_name(format!("{name}.tmp.{}.{seq}", std::process::id()))
}

fn write_bytes_atomic_locked(dest: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let tmp = temp_path_for(dest);
    let write_res = (|| -> io::Result<()> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    if let Err(err) = platform_win::file_picker::replace_file_atomic(&tmp, dest) {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    Ok(())
}

fn write_json_atomic_locked(dest: &Path, value: &serde_json::Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(value).map_err(io::Error::other)?;
    write_bytes_atomic_locked(dest, &bytes)
}

fn remove_if_exists(path: &Path) -> bool {
    match fs::remove_file(path) {
        Ok(()) => true,
        Err(err) if err.kind() == io::ErrorKind::NotFound => true,
        Err(_) => false,
    }
}

fn is_notice_tmp_name(name: &str) -> bool {
    ALL_NOTICE_FILES
        .iter()
        .any(|prefix| name.starts_with(prefix) && name[prefix.len()..].starts_with(".tmp."))
}

fn clean_notice_tmp_files_locked(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if let Some(name) = name.to_str() {
            if is_notice_tmp_name(name) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

/// Extract outstanding `(group, tag)` os_ids from either a v1 `NoticeBook`
/// document or a legacy pre-consolidation `{"group", "ids"}` document.
pub(crate) fn extract_outstanding_os_ids(bytes: &[u8]) -> Vec<String> {
    if let Ok(book) = NoticeBook::from_json_bytes(bytes) {
        return book
            .entries
            .values()
            .filter(|entry| entry.outstanding)
            .filter_map(|entry| entry.os_id.clone())
            .collect();
    }
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        return Vec::new();
    };
    let Some(group) = value.get("group").and_then(serde_json::Value::as_str) else {
        return Vec::new();
    };
    if group.is_empty() {
        return Vec::new();
    }
    let Some(ids) = value.get("ids").and_then(serde_json::Value::as_object) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (id, rec) in ids {
        if rec.get("outstanding").and_then(serde_json::Value::as_bool) == Some(true) {
            out.push(encode_os_id(group, &tag_for(id)));
        }
    }
    out
}

pub(crate) fn read_alerts_allowed(dir: &Path, binding: &str) -> bool {
    let _guard = lock_storage();
    let text = fs::read_to_string(dir.join(PREF_FILE)).unwrap_or_default();
    Preferences::load(&text).allows(binding)
}

pub(crate) fn set_alerts_allowed(dir: &Path, binding: &str, on: bool) -> io::Result<()> {
    let _guard = lock_storage();
    let path = dir.join(PREF_FILE);
    let text = fs::read_to_string(&path).unwrap_or_default();
    let mut prefs = Preferences::load(&text);
    prefs.set(binding, on);
    write_bytes_atomic_locked(&path, prefs.document().as_bytes())
}

pub(crate) fn store_pending(dir: &Path, id: &str, digest: &str) -> io::Result<()> {
    let _guard = lock_storage();
    write_json_atomic_locked(
        &dir.join(PENDING_FILE),
        &serde_json::json!({ "id": id, "digest": digest }),
    )
}

pub(crate) fn read_pending(dir: &Path) -> Option<(String, String)> {
    let _guard = lock_storage();
    let text = fs::read_to_string(dir.join(PENDING_FILE)).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    pending_pair(value.get("id")?.as_str()?, value.get("digest")?.as_str()?)
}

pub(crate) fn remove_pending_file(dir: &Path) -> bool {
    let _guard = lock_storage();
    remove_if_exists(&dir.join(PENDING_FILE))
}

pub(crate) fn remember_generation(dir: &Path, binding: &str, generation: &str) -> io::Result<()> {
    if binding.is_empty() || generation.is_empty() {
        return Ok(());
    }
    let _guard = lock_storage();
    write_json_atomic_locked(
        &dir.join(SCOPE_FILE),
        &serde_json::json!({
            "binding_hash": binding_hash(binding),
            "generation": generation,
        }),
    )
}

pub(crate) fn read_generation(dir: &Path, binding: &str) -> Option<String> {
    if binding.is_empty() {
        return None;
    }
    let _guard = lock_storage();
    let text = fs::read_to_string(dir.join(SCOPE_FILE)).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    let expected = binding_hash(binding);
    if value
        .get("binding_hash")
        .and_then(serde_json::Value::as_str)
        != Some(expected.as_str())
    {
        return None;
    }
    value
        .get("generation")
        .and_then(serde_json::Value::as_str)
        .filter(|g| !g.is_empty())
        .map(str::to_owned)
}

pub(crate) fn hold_history(dir: &Path, binding: &str) -> io::Result<()> {
    if binding.is_empty() {
        return Ok(());
    }
    let _guard = lock_storage();
    write_json_atomic_locked(
        &dir.join(HOLD_FILE),
        &serde_json::json!({ "binding_hash": binding_hash(binding) }),
    )
}

/// Consume a held history-open intent only when it belongs to `binding`.
/// Any stale, legacy unscoped, or foreign-binding hold file is removed and returns `false`.
pub(crate) fn take_hold(dir: &Path, binding: &str) -> bool {
    let _guard = lock_storage();
    let path = dir.join(HOLD_FILE);
    let Ok(text) = fs::read_to_string(&path) else {
        return false;
    };
    let _ = fs::remove_file(&path);
    if binding.is_empty() {
        return false;
    }
    let expected = binding_hash(binding);
    serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .is_some_and(|value| {
            value
                .get("binding_hash")
                .and_then(serde_json::Value::as_str)
                == Some(expected.as_str())
        })
}

/// Load `NoticeBook` for `binding`, returning any stale or legacy Action Center
/// `os_id`s that must be retired before continuing.
pub(crate) fn load_or_retire_book(dir: &Path, binding: &str) -> (NoticeBook, Vec<String>) {
    let _guard = lock_storage();
    let scope = binding_hash(binding);
    let path = dir.join(FEED_FILE);
    let Ok(bytes) = fs::read(&path) else {
        let mut book = NoticeBook::new();
        book.pairing_scope = scope;
        return (book, Vec::new());
    };
    match NoticeBook::from_json_bytes(&bytes) {
        Ok(mut book) => {
            if book.pairing_scope == scope {
                (book, Vec::new())
            } else {
                let step = book.apply_pairing_change(&scope);
                let _ = fs::remove_file(&path);
                (book, step.clear_os_ids)
            }
        }
        Err(_) => {
            let legacy = extract_outstanding_os_ids(&bytes);
            let _ = fs::remove_file(&path);
            let mut book = NoticeBook::new();
            book.pairing_scope = scope;
            (book, legacy)
        }
    }
}

pub(crate) fn save_book(dir: &Path, book: &NoticeBook) -> io::Result<()> {
    let bytes = book
        .to_json_bytes()
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err.to_string()))?;
    let _guard = lock_storage();
    write_bytes_atomic_locked(&dir.join(FEED_FILE), &bytes)
}

/// Remove all 5 notice files (plus matching `.tmp.*` staging files) on unpair or
/// pairing replacement, returning all outstanding Action Center `os_id`s to retire.
pub(crate) fn clear_all_for_unpair(dir: &Path) -> Vec<String> {
    let _guard = lock_storage();
    let mut os_ids = Vec::new();
    if let Ok(bytes) = fs::read(dir.join(FEED_FILE)) {
        os_ids.extend(extract_outstanding_os_ids(&bytes));
    }
    for file in ALL_NOTICE_FILES {
        let _ = remove_if_exists(&dir.join(file));
    }
    clean_notice_tmp_files_locked(dir);
    dedup_strings(os_ids)
}

/// Startup reconciliation when `pairing.json` holds an active `binding`: keep
/// matching artifacts (preserving preferences and cold-launch notice taps) while
/// deleting foreign-binding files and returning any foreign/legacy toast `os_id`s.
pub(crate) fn reconcile_startup_for_binding(dir: &Path, binding: &str) -> Vec<String> {
    if binding.is_empty() {
        return clear_all_for_unpair(dir);
    }
    let _guard = lock_storage();
    clean_notice_tmp_files_locked(dir);
    let expected = binding_hash(binding);
    let mut retire_os_ids = Vec::new();

    // 1. PREF_FILE: strip foreign pairing hashes; preserve active binding's preference.
    let pref_path = dir.join(PREF_FILE);
    if let Ok(text) = fs::read_to_string(&pref_path) {
        let mut prefs = Preferences::load(&text);
        if prefs.retain_binding(binding) {
            if prefs.is_empty() {
                let _ = remove_if_exists(&pref_path);
            } else {
                let _ = write_bytes_atomic_locked(&pref_path, prefs.document().as_bytes());
            }
        }
    }

    // 2. HOLD_FILE: delete if unscoped or foreign.
    let hold_path = dir.join(HOLD_FILE);
    if let Ok(text) = fs::read_to_string(&hold_path) {
        let matches = serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            .is_some_and(|v| {
                v.get("binding_hash").and_then(serde_json::Value::as_str) == Some(expected.as_str())
            });
        if !matches {
            let _ = remove_if_exists(&hold_path);
        }
    }

    // 3. SCOPE_FILE: delete if unscoped or foreign.
    let scope_path = dir.join(SCOPE_FILE);
    let mut matching_generation = None;
    if let Ok(text) = fs::read_to_string(&scope_path) {
        let parsed = serde_json::from_str::<serde_json::Value>(&text).ok();
        let valid_gen = parsed.as_ref().and_then(|v| {
            (v.get("binding_hash").and_then(serde_json::Value::as_str) == Some(expected.as_str()))
                .then(|| {
                    v.get("generation")
                        .and_then(serde_json::Value::as_str)
                        .filter(|g| !g.is_empty())
                        .map(str::to_owned)
                })
                .flatten()
        });
        if let Some(gen_str) = valid_gen {
            matching_generation = Some(gen_str);
        } else {
            let _ = remove_if_exists(&scope_path);
        }
    }

    // 4. PENDING_FILE: drop if malformed or mismatches active binding's known generation.
    let pending_path = dir.join(PENDING_FILE);
    if let Ok(text) = fs::read_to_string(&pending_path) {
        let pair = serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            .and_then(|v| pending_pair(v.get("id")?.as_str()?, v.get("digest")?.as_str()?));
        let keep = match (pair, matching_generation.as_deref()) {
            (Some((_, digest)), Some(gen_str)) => group_digest(binding, gen_str) == digest,
            (Some(_), None) => true,
            (None, _) => false,
        };
        if !keep {
            let _ = remove_if_exists(&pending_path);
        }
    }

    // 5. FEED_FILE: retire and remove if legacy or foreign; preserve matching v1 book.
    let feed_path = dir.join(FEED_FILE);
    if let Ok(bytes) = fs::read(&feed_path) {
        match NoticeBook::from_json_bytes(&bytes) {
            Ok(book) if book.pairing_scope == expected => {}
            Ok(mut book) => {
                retire_os_ids.extend(book.apply_pairing_change(&expected).clear_os_ids);
                let _ = remove_if_exists(&feed_path);
            }
            Err(_) => {
                retire_os_ids.extend(extract_outstanding_os_ids(&bytes));
                let _ = remove_if_exists(&feed_path);
            }
        }
    }

    dedup_strings(retire_os_ids)
}

fn dedup_strings(items: Vec<String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if seen.insert(item.clone()) {
            out.push(item);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID_A: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn hold_and_scope_files_bind_to_pairing_hash_and_leave_no_temp_files() {
        let dir = tempfile::tempdir().unwrap();
        hold_history(dir.path(), "binding-a").unwrap();
        remember_generation(dir.path(), "binding-a", "gen-1").unwrap();

        let hold_raw = fs::read_to_string(dir.path().join(HOLD_FILE)).unwrap();
        let scope_raw = fs::read_to_string(dir.path().join(SCOPE_FILE)).unwrap();
        assert!(!hold_raw.contains("binding-a"));
        assert!(!scope_raw.contains("binding-a"));

        assert_eq!(
            read_generation(dir.path(), "binding-a").as_deref(),
            Some("gen-1")
        );
        assert_eq!(read_generation(dir.path(), "binding-b"), None);

        // Foreign binding cannot consume A's hold (and clears the stale file).
        assert!(!take_hold(dir.path(), "binding-b"));
        assert!(!dir.path().join(HOLD_FILE).exists());

        hold_history(dir.path(), "binding-a").unwrap();
        assert!(take_hold(dir.path(), "binding-a"));
        assert!(!take_hold(dir.path(), "binding-a"));

        // No leftover .tmp files in tempdir.
        for entry in fs::read_dir(dir.path()).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            assert!(!is_notice_tmp_name(&name), "leftover tmp file: {name}");
        }
    }

    #[test]
    fn unpair_clears_all_five_files_and_retires_legacy_feed_without_touching_sibling_tmp() {
        let dir = tempfile::tempdir().unwrap();
        set_alerts_allowed(dir.path(), "binding-a", true).unwrap();
        hold_history(dir.path(), "binding-a").unwrap();
        remember_generation(dir.path(), "binding-a", "gen-1").unwrap();
        store_pending(dir.path(), ID_A, &group_digest("binding-a", "gen-1")).unwrap();
        // Legacy pre-consolidation notice-feed.json format.
        fs::write(
            dir.path().join(FEED_FILE),
            format!(
                r#"{{"since":4,"group":"g123456789abcdef","ids":{{"{ID_A}":{{"outstanding":true}}}}}}"#
            ),
        )
        .unwrap();
        fs::write(dir.path().join("notice-alerts.json.tmp.99.1"), b"junk").unwrap();
        fs::write(dir.path().join("pairing.json.tmp"), b"keep").unwrap();

        let retired = clear_all_for_unpair(dir.path());
        assert_eq!(
            retired,
            vec![encode_os_id("g123456789abcdef", &tag_for(ID_A))]
        );
        for file in ALL_NOTICE_FILES {
            assert!(!dir.path().join(file).exists(), "{file} should be deleted");
        }
        assert!(!dir.path().join("notice-alerts.json.tmp.99.1").exists());
        assert!(
            dir.path().join("pairing.json.tmp").exists(),
            "unrelated staging files must never be removed"
        );
    }

    #[test]
    fn paired_upgrade_and_cold_boot_reconcile_preserve_own_files_and_retire_legacy_or_foreign() {
        let dir = tempfile::tempdir().unwrap();
        set_alerts_allowed(dir.path(), "binding-a", true).unwrap();
        set_alerts_allowed(dir.path(), "binding-b", true).unwrap();
        remember_generation(dir.path(), "binding-a", "gen-a").unwrap();
        let digest_a = group_digest("binding-a", "gen-a");
        store_pending(dir.path(), ID_A, &digest_a).unwrap();
        // Legacy feed while still paired to binding-a.
        fs::write(
            dir.path().join(FEED_FILE),
            format!(
                r#"{{"since":2,"group":"legacygrp1234567","ids":{{"{ID_A}":{{"outstanding":true}}}}}}"#
            ),
        )
        .unwrap();

        let retired = reconcile_startup_for_binding(dir.path(), "binding-a");
        assert_eq!(
            retired,
            vec![encode_os_id("legacygrp1234567", &tag_for(ID_A))]
        );
        // Active binding's preference, scope, and pending cold-launch tap survive.
        assert!(read_alerts_allowed(dir.path(), "binding-a"));
        assert!(!read_alerts_allowed(dir.path(), "binding-b"));
        assert_eq!(
            read_generation(dir.path(), "binding-a").as_deref(),
            Some("gen-a")
        );
        assert_eq!(read_pending(dir.path()), Some((ID_A.to_owned(), digest_a)));
        assert!(!dir.path().join(FEED_FILE).exists());

        // Switching to binding-b retires binding-a's v1 NoticeBook toasts on load.
        let mut book_a = NoticeBook::new();
        book_a.pairing_scope = binding_hash("binding-a");
        book_a.generation = "gen-a".to_owned();
        assert!(book_a.mark_posted(ID_A, &encode_os_id("grp_a", &tag_for(ID_A)), Some(5)));
        save_book(dir.path(), &book_a).unwrap();

        let (book_b, cleared) = load_or_retire_book(dir.path(), "binding-b");
        assert_eq!(book_b.pairing_scope, binding_hash("binding-b"));
        assert_eq!(cleared, vec![encode_os_id("grp_a", &tag_for(ID_A))]);
    }
}
