// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The sealed-segment source the uploader drains.
//!
//! W1 seals each finished segment into `…/segments/<index>/` (renamed from
//! `<index>.incomplete`) holding the screen MP4 and, when audio was present,
//! `audio.flac`. The clock-aligned boundary is `index * period_secs` epoch
//! seconds, which the uploader turns into the journal's `day` / `segment` keys.
//! Behind a trait so the coordinator is host-testable with a temp dir.

use std::path::{Path, PathBuf};

use observer_model::{AUDIO_FILE_NAME, AUDIO_SOURCES_FILE_NAME, LEN_FILE_NAME};

use crate::ack::UploadAck;

/// A sealed segment ready to upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedSegment {
    /// The sealed dir's numeric name = the clock-boundary index.
    pub index: u64,
    /// `index * period_secs` — the segment's aligned start instant (epoch secs).
    pub boundary_epoch_secs: u64,
    /// Persisted honest LEN in whole seconds.
    ///
    /// `None` for dirs sealed before this existed; the uploader falls back to
    /// the nominal period.
    pub len_secs: Option<u64>,
    /// Where `audio.flac`'s sound came from (`microphone`, `computer`), as the
    /// seal recorded it. Empty when the segment has no audio or was sealed
    /// before this was recorded.
    pub audio_sources: Vec<String>,
    /// File names inside the segment dir.
    pub files: Vec<String>,
}

impl SealedSegment {
    /// Single primary origin source for this sealed segment (`"screen"` or `"audio"`).
    ///
    /// Precedence: any `*.mp4` (`display_1_screen.mp4` or legacy `screen.mp4`) >
    /// audio (`audio.flac`, `mic.pcm`, `system-audio.pcm`) > standalone
    /// `*_desktop_activity.jsonl` (mapped under `"screen"`). Empty segments return `None`.
    pub fn primary_source(&self) -> Option<&'static str> {
        primary_source_for_files(&self.files)
    }
}

/// Primary origin source for a set of sealed segment media filenames.
pub fn primary_source_for_files(files: &[String]) -> Option<&'static str> {
    if files.iter().any(|name| name.ends_with(".mp4")) {
        return Some("screen");
    }
    if files
        .iter()
        .any(|name| name == AUDIO_FILE_NAME || name == "mic.pcm" || name == "system-audio.pcm")
    {
        return Some("audio");
    }
    if files
        .iter()
        .any(|name| name.ends_with("_desktop_activity.jsonl"))
    {
        return Some("screen");
    }
    None
}

/// How many sealed segments wait to sync and which primary sources they hold,
/// as the health snapshot reports them (`"audio"` before `"screen"`).
pub fn waiting_tally<'a>(
    segments: impl IntoIterator<Item = &'a SealedSegment>,
) -> (u64, Vec<String>) {
    let mut pending: u64 = 0;
    let (mut has_audio, mut has_screen) = (false, false);
    for seg in segments {
        pending = pending.saturating_add(1);
        match seg.primary_source() {
            Some("audio") => has_audio = true,
            Some("screen") => has_screen = true,
            _ => {}
        }
    }
    let mut sources = Vec::new();
    if has_audio {
        sources.push("audio".to_string());
    }
    if has_screen {
        sources.push("screen".to_string());
    }
    (pending, sources)
}

/// Metadata summary of one quarantined segment directory on disk, for technical details.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct QuarantinedSegmentInfo {
    pub name: String,
    pub primary_source: Option<String>,
    pub total_bytes: u64,
    pub file_count: usize,
}

/// Metadata fact about a single directory entry inside a sealed segment directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntryFact {
    pub name: String,
    pub is_file: bool,
    pub size_bytes: u64,
}

/// Marker file written into a sealed dir once its upload is confirmed. Its
/// presence means the journal confirmed the segment — [`SealedStore::scan`] skips
/// it (never re-uploads) and local finish removes that directory.
pub const UPLOADED_MARKER: &str = ".uploaded";
pub const UPLOADED_TMP_MARKER: &str = ".uploaded.tmp";
pub const LEN_TMP_MARKER: &str = ".len.tmp";
/// Written into a segment the journal refused, naming that journal's instance.
/// It lets a later journal get its own chance at the segment: a refusal binds
/// only the journal that made it.
pub const REFUSED_BY_MARKER: &str = ".refused-by";

/// Source of sealed segments. Real impl scans `%LocalAppData%`; tests use a
/// temp dir.
pub trait SealedStore: Send + Sync {
    /// Sealed segments still pending upload (those **without** the confirmed
    /// marker). Confirmed segments are excluded — they are not re-uploaded.
    fn scan(&self) -> std::io::Result<Vec<SealedSegment>>;
    /// Partition sealed segments into `(pending, confirmed)` in a single pass
    /// where supported. Default falls back to `(self.scan()?, self.confirmed()?)`.
    fn scan_all(&self) -> std::io::Result<(Vec<SealedSegment>, Vec<SealedSegment>)> {
        Ok((self.scan()?, self.confirmed()?))
    }
    fn read_file(&self, index: u64, name: &str) -> std::io::Result<Vec<u8>>;
    fn remove(&self, index: u64) -> std::io::Result<()>;
    /// Move a segment the journal refused aside without deleting it, recording
    /// which journal refused it in [`REFUSED_BY_MARKER`].
    ///
    /// The target is `<root>/quarantine/<index>` (bare index, or `<index>-2`, etc.),
    /// which stays scan-invisible because the top-level `quarantine` directory is not a
    /// decimal sealed segment name.
    fn quarantine(&self, index: u64, refused_by: &str) -> std::io::Result<()>;
    /// Return to pending every set-aside segment that a journal other than
    /// `journal` refused. Set-asides with no refusing journal on record (a seal
    /// collision, a recovery quarantine) stay where they are. A segment whose
    /// index is already pending waits for a later call. Returns how many moved.
    fn release_refused(&self, journal: &str) -> std::io::Result<u64>;
    /// Mark a segment confirmed-uploaded. Writes [`UPLOADED_MARKER`].
    fn mark_confirmed(&self, index: u64) -> std::io::Result<()>;
    /// Confirmed segments (those **with** the marker), for the local finish pass.
    /// `files` is not populated — only index + boundary are needed.
    fn confirmed(&self) -> std::io::Result<Vec<SealedSegment>>;

    /// List all entries inside a sealed segment directory with file type and size.
    fn list_entries(&self, index: u64) -> std::io::Result<Vec<DirEntryFact>>;
    /// Remove an individual entry within a sealed segment directory.
    fn remove_entry(&self, index: u64, name: &str) -> std::io::Result<()>;
    /// Remove an empty segment directory.
    fn remove_dir(&self, index: u64) -> std::io::Result<()>;
    /// Read and parse an upload ack from `.uploaded` if present.
    fn read_ack(&self, index: u64) -> std::io::Result<Option<UploadAck>>;
    /// Atomically write an upload ack to `.uploaded.tmp` then rename to `.uploaded`.
    fn write_ack(&self, index: u64, ack: &UploadAck) -> std::io::Result<()>;
    /// Read the modification timestamp of a file in a sealed segment directory.
    fn modified(&self, index: u64, name: &str) -> std::io::Result<std::time::SystemTime>;
    /// Count the number of quarantine subdirectories that contain at least one media file.
    fn quarantined_media_dirs(&self) -> std::io::Result<u64>;
}

/// The best-effort content type for an observer segment file. The journal stores
/// by filename and globs the pipeline by name, so this is advisory.
pub fn content_type_for(name: &str) -> String {
    match name {
        AUDIO_FILE_NAME => "audio/flac".to_string(),
        name if name.ends_with(".mp4") => "video/mp4".to_string(),
        name if name.ends_with("_desktop_activity.jsonl") => "application/jsonl".to_string(),
        _ => "application/octet-stream".to_string(),
    }
}

/// Filesystem-backed sealed store over the segments root.
pub struct LocalSealedStore {
    root: PathBuf,
    period_secs: u64,
}

impl LocalSealedStore {
    pub fn new(root: impl Into<PathBuf>, period_secs: u64) -> Self {
        Self {
            root: root.into(),
            period_secs: period_secs.max(1),
        }
    }

    fn segment_dir(&self, index: u64) -> PathBuf {
        self.root.join(index.to_string())
    }

    /// List quarantined segment directories holding media files. Returns an empty
    /// list cleanly when `quarantine/` does not exist yet.
    pub fn list_quarantined_segments(&self) -> std::io::Result<Vec<QuarantinedSegmentInfo>> {
        let quarantine = self.root.join("quarantine");
        let root_meta = match std::fs::symlink_metadata(&quarantine) {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        if is_reparse_or_symlink(&root_meta) || !root_meta.is_dir() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "quarantine root is not a regular directory",
            ));
        }

        let mut items = Vec::new();
        for entry in std::fs::read_dir(&quarantine)? {
            let entry = entry?;
            let meta = std::fs::symlink_metadata(entry.path())?;
            if is_reparse_or_symlink(&meta) || !meta.is_dir() {
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            if !is_safe_flat_component(&name) {
                continue;
            }
            let mut media_files = Vec::new();
            let mut total_bytes: u64 = 0;
            for child in std::fs::read_dir(entry.path())? {
                let child = child?;
                let child_meta = std::fs::symlink_metadata(child.path())?;
                if is_reparse_or_symlink(&child_meta) || !child_meta.is_file() {
                    continue;
                }
                let Some(fname) = child.file_name().to_str().map(str::to_string) else {
                    continue;
                };
                if fname != LEN_FILE_NAME
                    && fname != AUDIO_SOURCES_FILE_NAME
                    && fname != UPLOADED_MARKER
                    && fname != UPLOADED_TMP_MARKER
                    && fname != REFUSED_BY_MARKER
                {
                    total_bytes = total_bytes.saturating_add(child_meta.len());
                    media_files.push(fname);
                }
            }
            if !media_files.is_empty() {
                items.push(QuarantinedSegmentInfo {
                    name,
                    primary_source: primary_source_for_files(&media_files).map(str::to_string),
                    total_bytes,
                    file_count: media_files.len(),
                });
            }
        }
        items.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(items)
    }

    /// Safely remove one flat, non-reparse quarantined segment directory by name.
    ///
    /// Rejects path traversal, separators, empty/dot names, symlink/junction roots,
    /// symlink/junction targets, and any nested subdirectories or reparse points inside
    /// the target directory before deleting anything.
    pub fn remove_quarantined_segment(&self, name: &str) -> std::io::Result<()> {
        if !is_safe_flat_component(name) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "invalid quarantined segment name",
            ));
        }
        let quarantine = self.root.join("quarantine");
        let root_meta = std::fs::symlink_metadata(&quarantine)?;
        if is_reparse_or_symlink(&root_meta) || !root_meta.is_dir() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "quarantine root is not a regular directory",
            ));
        }

        let target = quarantine.join(name);
        let target_meta = std::fs::symlink_metadata(&target)?;
        if is_reparse_or_symlink(&target_meta) || !target_meta.is_dir() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "quarantined segment is not a regular directory",
            ));
        }

        let canonical_root = std::fs::canonicalize(&quarantine)?;
        let canonical_target = std::fs::canonicalize(&target)?;
        if canonical_target.parent() != Some(canonical_root.as_path()) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "quarantined segment escapes quarantine root",
            ));
        }

        // First validate every child entry is a flat regular non-reparse file.
        let mut child_paths = Vec::new();
        for child in std::fs::read_dir(&canonical_target)? {
            let child = child?;
            let child_path = child.path();
            let child_meta = std::fs::symlink_metadata(&child_path)?;
            if is_reparse_or_symlink(&child_meta) || !child_meta.is_file() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "quarantined segment contains non-regular or nested entry",
                ));
            }
            child_paths.push(child_path);
        }

        for child_path in child_paths {
            std::fs::remove_file(child_path)?;
        }
        std::fs::remove_dir(&canonical_target)?;
        Ok(())
    }
}

fn is_safe_flat_component(name: &str) -> bool {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('\0')
        || name.contains('/')
        || name.contains('\\')
        || name.contains(':')
    {
        return false;
    }
    let mut comps = Path::new(name).components();
    matches!(
        (comps.next(), comps.next()),
        (Some(std::path::Component::Normal(_)), None)
    )
}

fn is_reparse_or_symlink(meta: &std::fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return true;
        }
    }
    false
}

fn parse_sealed_index(name: &str) -> Option<u64> {
    // Sealed dirs are pure decimal; `<n>.incomplete`, `quarantine`, etc. won't
    // parse and are skipped.
    if name.chars().all(|c| c.is_ascii_digit()) && !name.is_empty() {
        name.parse::<u64>().ok()
    } else {
        None
    }
}

fn list_files(dir: &Path) -> std::io::Result<Vec<String>> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            if let Some(name) = entry.file_name().to_str() {
                if name.ends_with("_desktop_activity.jsonl") && entry.metadata()?.len() == 0 {
                    continue;
                }
                files.push(name.to_string());
            }
        }
    }
    files.sort();
    Ok(files)
}

impl LocalSealedStore {
    /// Sealed segments still waiting, read without tidying anything. For a
    /// reader that runs while no uploader does, so it never races one.
    pub fn waiting(&self) -> std::io::Result<Vec<SealedSegment>> {
        self.scan_filtered(false, false)
    }

    fn scan_partition(
        &self,
        tidy: bool,
    ) -> std::io::Result<(Vec<SealedSegment>, Vec<SealedSegment>)> {
        let mut pending = Vec::new();
        let mut confirmed = Vec::new();
        let dir = match std::fs::read_dir(&self.root) {
            Ok(d) => d,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((pending, confirmed)),
            Err(e) => return Err(e),
        };
        for entry in dir {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            let Some(index) = parse_sealed_index(&name) else {
                continue;
            };
            if tidy {
                let tmp_path = entry.path().join(UPLOADED_TMP_MARKER);
                if tmp_path.exists() {
                    let _ = std::fs::remove_file(tmp_path);
                }
                // Left behind by a set-aside interrupted before its move, or a
                // release interrupted after it; it means nothing in a pending dir.
                let refused_path = entry.path().join(REFUSED_BY_MARKER);
                if refused_path.exists() {
                    let _ = std::fs::remove_file(refused_path);
                }
            }
            let files = list_files(&entry.path())?;
            let is_confirmed = files.iter().any(|f| f == UPLOADED_MARKER);
            let len_secs = std::fs::read_to_string(entry.path().join(LEN_FILE_NAME))
                .ok()
                .and_then(|s| s.trim().parse::<u64>().ok());
            let audio_sources = std::fs::read(entry.path().join(AUDIO_SOURCES_FILE_NAME))
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Vec<String>>(&bytes).ok())
                .unwrap_or_default();
            let segment = SealedSegment {
                index,
                boundary_epoch_secs: index.saturating_mul(self.period_secs),
                len_secs,
                audio_sources,
                files: files
                    .into_iter()
                    .filter(|f| {
                        f != UPLOADED_MARKER
                            && f != LEN_FILE_NAME
                            && f != AUDIO_SOURCES_FILE_NAME
                            && f != LEN_TMP_MARKER
                            && f != UPLOADED_TMP_MARKER
                            && f != REFUSED_BY_MARKER
                    })
                    .collect(),
            };
            if is_confirmed {
                confirmed.push(segment);
            } else {
                pending.push(segment);
            }
        }
        pending.sort_by_key(|s| s.index);
        confirmed.sort_by_key(|s| s.index);
        Ok((pending, confirmed))
    }

    /// Scan sealed dirs, yielding each as `(index, files)`; the caller filters by
    /// confirmed marker. Shared by `scan` (pending) and `confirmed` (retained).
    /// `tidy` clears the uploader's stale markers on the way; only the uploader's
    /// own scans pass it.
    fn scan_filtered(
        &self,
        want_confirmed: bool,
        tidy: bool,
    ) -> std::io::Result<Vec<SealedSegment>> {
        let (pending, confirmed) = self.scan_partition(tidy)?;
        Ok(if want_confirmed { confirmed } else { pending })
    }
}

impl SealedStore for LocalSealedStore {
    fn scan(&self) -> std::io::Result<Vec<SealedSegment>> {
        self.scan_filtered(false, true)
    }

    fn scan_all(&self) -> std::io::Result<(Vec<SealedSegment>, Vec<SealedSegment>)> {
        self.scan_partition(true)
    }

    fn read_file(&self, index: u64, name: &str) -> std::io::Result<Vec<u8>> {
        std::fs::read(self.segment_dir(index).join(name))
    }

    fn remove(&self, index: u64) -> std::io::Result<()> {
        std::fs::remove_dir_all(self.segment_dir(index))
    }

    fn quarantine(&self, index: u64, refused_by: &str) -> std::io::Result<()> {
        let quarantine = self.root.join("quarantine");
        std::fs::create_dir_all(&quarantine)?;
        std::fs::write(self.segment_dir(index).join(REFUSED_BY_MARKER), refused_by)?;
        let preferred = index.to_string();
        let mut target = quarantine.join(&preferred);
        let mut counter = 2;
        while target.exists() {
            target = quarantine.join(format!("{preferred}-{counter}"));
            counter += 1;
        }
        std::fs::rename(self.segment_dir(index), target)
    }

    fn release_refused(&self, journal: &str) -> std::io::Result<u64> {
        let quarantine = self.root.join("quarantine");
        let dir = match std::fs::read_dir(&quarantine) {
            Ok(d) => d,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(e),
        };
        let mut released = 0;
        for entry in dir {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            let refused_by = match std::fs::read_to_string(entry.path().join(REFUSED_BY_MARKER)) {
                Ok(text) => text,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e),
            };
            if refused_by == journal {
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            let Some(index) = parse_sealed_index(name.split('-').next().unwrap_or_default()) else {
                continue;
            };
            let target = self.segment_dir(index);
            if target.exists() {
                continue;
            }
            std::fs::rename(entry.path(), &target)?;
            let _ = std::fs::remove_file(target.join(REFUSED_BY_MARKER));
            released += 1;
        }
        Ok(released)
    }

    fn mark_confirmed(&self, index: u64) -> std::io::Result<()> {
        std::fs::write(self.segment_dir(index).join(UPLOADED_MARKER), [])
    }

    fn confirmed(&self) -> std::io::Result<Vec<SealedSegment>> {
        self.scan_filtered(true, true)
    }

    fn list_entries(&self, index: u64) -> std::io::Result<Vec<DirEntryFact>> {
        let dir = self.segment_dir(index);
        let mut entries = Vec::new();
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let ft = entry.file_type()?;
            let is_file = ft.is_file();
            let size_bytes = if is_file { entry.metadata()?.len() } else { 0 };
            if let Some(name) = entry.file_name().to_str() {
                entries.push(DirEntryFact {
                    name: name.to_string(),
                    is_file,
                    size_bytes,
                });
            }
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(entries)
    }

    fn remove_entry(&self, index: u64, name: &str) -> std::io::Result<()> {
        std::fs::remove_file(self.segment_dir(index).join(name))
    }

    fn remove_dir(&self, index: u64) -> std::io::Result<()> {
        std::fs::remove_dir(self.segment_dir(index))
    }

    fn read_ack(&self, index: u64) -> std::io::Result<Option<UploadAck>> {
        let path = self.segment_dir(index).join(UPLOADED_MARKER);
        match std::fs::read(path) {
            Ok(bytes) => match UploadAck::from_bytes(&bytes) {
                Ok(ack) => Ok(Some(ack)),
                Err(_) => Ok(None),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn write_ack(&self, index: u64, ack: &UploadAck) -> std::io::Result<()> {
        use std::io::Write;
        let dir = self.segment_dir(index);
        let tmp = dir.join(UPLOADED_TMP_MARKER);
        let target = dir.join(UPLOADED_MARKER);
        let bytes = ack
            .to_bytes()
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(tmp, target)?;
        Ok(())
    }

    fn modified(&self, index: u64, name: &str) -> std::io::Result<std::time::SystemTime> {
        std::fs::metadata(self.segment_dir(index).join(name))?.modified()
    }

    fn quarantined_media_dirs(&self) -> std::io::Result<u64> {
        let quarantine = self.root.join("quarantine");
        let q_meta = match std::fs::symlink_metadata(&quarantine) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(e),
        };
        if is_reparse_or_symlink(&q_meta) || !q_meta.is_dir() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "quarantine root is not a regular directory",
            ));
        }
        let dir = std::fs::read_dir(&quarantine)?;
        let mut count = 0;
        for entry in dir {
            let entry = entry?;
            let Some(dir_name) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            if !is_safe_flat_component(&dir_name) {
                continue;
            }
            let entry_meta = match std::fs::symlink_metadata(entry.path()) {
                Ok(m) => m,
                Err(_) => continue,
            };
            if is_reparse_or_symlink(&entry_meta) || !entry_meta.is_dir() {
                continue;
            }
            let child_dir = std::fs::read_dir(entry.path())?;
            let mut has_media = false;
            for child in child_dir {
                let child = child?;
                let child_meta = match std::fs::symlink_metadata(child.path()) {
                    Ok(m) => m,
                    Err(_) => continue,
                };
                if is_reparse_or_symlink(&child_meta) || !child_meta.is_file() {
                    continue;
                }
                let Some(name) = child.file_name().to_str().map(str::to_string) else {
                    continue;
                };
                if name != LEN_FILE_NAME
                    && name != AUDIO_SOURCES_FILE_NAME
                    && name != UPLOADED_MARKER
                    && name != UPLOADED_TMP_MARKER
                    && name != REFUSED_BY_MARKER
                {
                    has_media = true;
                    break;
                }
            }
            if has_media {
                count += 1;
            }
        }
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use observer_model::{
        AudioFormat, CaptureChunk, SegmentKey, SourceKind, AUDIO_FILE_NAME, LEN_FILE_NAME,
        SCREEN_FILE_NAME,
    };
    use observer_segment::SegmentFs;

    fn temp_root() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    #[test]
    fn scans_sealed_dirs_skips_incomplete() {
        let root = temp_root();
        // sealed segment index 7 with two files
        let seg = root.path().join("7");
        std::fs::create_dir_all(&seg).unwrap();
        std::fs::write(seg.join(SCREEN_FILE_NAME), b"MP4").unwrap();
        std::fs::write(seg.join(AUDIO_FILE_NAME), b"FLAC").unwrap();
        // an in-flight dir that must be ignored
        std::fs::create_dir_all(root.path().join("8.incomplete")).unwrap();
        // a stray non-numeric dir
        std::fs::create_dir_all(root.path().join("quarantine")).unwrap();

        let store = LocalSealedStore::new(root.path(), 300);
        let segs = store.scan().unwrap();
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].index, 7);
        assert_eq!(segs[0].boundary_epoch_secs, 7 * 300);
        assert_eq!(segs[0].files, vec![AUDIO_FILE_NAME, SCREEN_FILE_NAME]);
        assert_eq!(store.read_file(7, SCREEN_FILE_NAME).unwrap(), b"MP4");

        store.remove(7).unwrap();
        assert!(store.scan().unwrap().is_empty());
    }

    #[test]
    fn mp4_content_type_is_video_mp4() {
        assert_eq!(content_type_for(SCREEN_FILE_NAME), "video/mp4");
    }

    #[test]
    fn flac_content_type_is_audio_flac() {
        assert_eq!(content_type_for(AUDIO_FILE_NAME), "audio/flac");
        assert_eq!(
            content_type_for("system-audio.pcm"),
            "application/octet-stream"
        );
        assert_eq!(content_type_for("mic.pcm"), "application/octet-stream");
        assert_eq!(
            content_type_for("000000_1234567890abcdef_desktop_activity.jsonl"),
            "application/jsonl"
        );
    }

    #[test]
    fn scan_skips_empty_activity_files() {
        let root = temp_root();
        let seg = root.path().join("7");
        std::fs::create_dir_all(&seg).unwrap();
        std::fs::write(seg.join(SCREEN_FILE_NAME), b"MP4").unwrap();
        std::fs::write(seg.join("000000_empty_desktop_activity.jsonl"), b"").unwrap();
        std::fs::write(
            seg.join("000000_nonempty_desktop_activity.jsonl"),
            b"{\"v\":1}\n",
        )
        .unwrap();

        let store = LocalSealedStore::new(root.path(), 300);
        let segs = store.scan().unwrap();
        assert_eq!(segs.len(), 1);
        assert_eq!(
            segs[0].files,
            vec![
                "000000_nonempty_desktop_activity.jsonl".to_string(),
                SCREEN_FILE_NAME.to_string(),
            ]
        );
    }

    #[test]
    fn quarantine_moves_dir_aside_and_scan_ignores_it() {
        let root = temp_root();
        let seg = root.path().join("7");
        std::fs::create_dir_all(&seg).unwrap();
        std::fs::write(seg.join(SCREEN_FILE_NAME), b"MP4").unwrap();

        let store = LocalSealedStore::new(root.path(), 300);
        store.quarantine(7, "journal-a").unwrap();

        assert!(!root.path().join("7").exists());
        assert!(root.path().join("quarantine/7").is_dir());
        assert_eq!(
            std::fs::read(root.path().join(format!("quarantine/7/{SCREEN_FILE_NAME}"))).unwrap(),
            b"MP4"
        );
        assert_eq!(
            std::fs::read_to_string(
                root.path()
                    .join(format!("quarantine/7/{REFUSED_BY_MARKER}"))
            )
            .unwrap(),
            "journal-a"
        );
        assert!(store.scan().unwrap().is_empty());
    }

    #[test]
    fn coordinator_uploads_renamed_mp4_filename_unchanged() {
        let root = temp_root();
        let seg = root.path().join("9");
        std::fs::create_dir_all(&seg).unwrap();
        std::fs::write(seg.join(SCREEN_FILE_NAME), b"MP4").unwrap();

        let store = LocalSealedStore::new(root.path(), 300);
        let segs = store.scan().unwrap();

        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].files, vec![SCREEN_FILE_NAME]);
        assert_eq!(store.read_file(9, &segs[0].files[0]).unwrap(), b"MP4");
    }

    #[test]
    fn scan_reads_len_sidecar_and_filters_it_from_files() {
        let root = temp_root();
        let seg = root.path().join("10");
        std::fs::create_dir_all(&seg).unwrap();
        std::fs::write(seg.join(SCREEN_FILE_NAME), b"MP4").unwrap();
        std::fs::write(seg.join(LEN_FILE_NAME), b"42\n").unwrap();

        let store = LocalSealedStore::new(root.path(), 300);
        let segs = store.scan().unwrap();

        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].len_secs, Some(42));
        assert_eq!(segs[0].files, vec![SCREEN_FILE_NAME]);
    }

    #[test]
    fn scan_filters_len_tmp_from_files() {
        let root = temp_root();
        let seg = root.path().join("10");
        std::fs::create_dir_all(&seg).unwrap();
        std::fs::write(seg.join(LEN_TMP_MARKER), b"300").unwrap();

        let store = LocalSealedStore::new(root.path(), 300);
        let segs = store.scan().unwrap();

        assert_eq!(segs.len(), 1);
        assert!(segs[0].files.is_empty());
    }

    #[test]
    fn scan_missing_len_sidecar_reports_none() {
        let root = temp_root();
        let seg = root.path().join("11");
        std::fs::create_dir_all(&seg).unwrap();
        std::fs::write(seg.join(SCREEN_FILE_NAME), b"MP4").unwrap();

        let store = LocalSealedStore::new(root.path(), 300);
        let segs = store.scan().unwrap();

        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].len_secs, None);
    }

    #[test]
    fn seal_then_restart_scan_uses_persisted_len() {
        let root = temp_root();
        let key = SegmentKey {
            index: 12,
            boundary_epoch_secs: 12 * 300,
        };
        let mut fs_impl = platform_win::LocalSegmentFs::new(root.path().to_path_buf());
        fs_impl.open_incomplete(key).unwrap();

        let mut data = Vec::new();
        for _ in 0..(16_000 * 3) {
            data.extend_from_slice(&1000i16.to_le_bytes());
        }
        fs_impl
            .write_chunk(
                key,
                &CaptureChunk {
                    source: SourceKind::Mic,
                    seq: 1,
                    data,
                    format: Some(AudioFormat {
                        sample_rate_hz: 16_000,
                        channels: 1,
                        bits_per_sample: 16,
                        is_float: false,
                    }),
                    at_us: None,
                },
            )
            .unwrap();
        fs_impl.finalize(key, None).unwrap();
        drop(fs_impl);

        let store = LocalSealedStore::new(root.path(), 300);
        let segs = store.scan().unwrap();
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].len_secs, Some(3));

        let segment_key = observer_pl::civil::segment_key_string_local(
            segs[0].boundary_epoch_secs,
            0,
            segs[0].len_secs.unwrap_or(300),
        );
        assert!(segment_key.ends_with("_3"));
        assert!(!segment_key.ends_with("_300"));
    }

    #[test]
    fn missing_root_scans_empty() {
        let dir = tempfile::tempdir().unwrap();
        let store = LocalSealedStore::new(dir.path().join("missing"), 300);
        assert!(store.scan().unwrap().is_empty());
    }

    #[test]
    fn confirmed_marker_excludes_from_scan_and_lists_in_confirmed() {
        let root = temp_root();
        for idx in [3u64, 4] {
            let seg = root.path().join(idx.to_string());
            std::fs::create_dir_all(&seg).unwrap();
            std::fs::write(seg.join(AUDIO_FILE_NAME), b"FLAC").unwrap();
        }
        let store = LocalSealedStore::new(root.path(), 300);

        // Both pending initially; none confirmed.
        assert_eq!(store.scan().unwrap().len(), 2);
        assert!(store.confirmed().unwrap().is_empty());

        // Mark 3 confirmed -> scan (pending) skips it; confirmed lists it, with the
        // marker filtered out of `files` so it's never re-uploaded.
        store.mark_confirmed(3).unwrap();
        let pending = store.scan().unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].index, 4);
        let confirmed = store.confirmed().unwrap();
        assert_eq!(confirmed.len(), 1);
        assert_eq!(confirmed[0].index, 3);
        assert_eq!(confirmed[0].boundary_epoch_secs, 3 * 300);
        assert!(!confirmed[0].files.iter().any(|f| f == UPLOADED_MARKER));
        assert!(confirmed[0].files.contains(&AUDIO_FILE_NAME.to_string()));

        // A confirmed segment can still be removed (the prune path).
        store.remove(3).unwrap();
        assert!(store.confirmed().unwrap().is_empty());
    }

    #[test]
    fn list_entries_remove_entry_and_remove_dir() {
        let root = temp_root();
        let seg = root.path().join("5");
        std::fs::create_dir_all(&seg).unwrap();
        std::fs::write(seg.join("screen.mp4"), b"12345").unwrap();
        std::fs::write(seg.join("audio.flac"), b"123").unwrap();

        let store = LocalSealedStore::new(root.path(), 300);
        let entries = store.list_entries(5).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(
            entries[0],
            DirEntryFact {
                name: "audio.flac".to_string(),
                is_file: true,
                size_bytes: 3,
            }
        );
        assert_eq!(
            entries[1],
            DirEntryFact {
                name: "screen.mp4".to_string(),
                is_file: true,
                size_bytes: 5,
            }
        );

        store.remove_entry(5, "audio.flac").unwrap();
        let entries_after = store.list_entries(5).unwrap();
        assert_eq!(entries_after.len(), 1);
        assert_eq!(entries_after[0].name, "screen.mp4");

        store.remove_entry(5, "screen.mp4").unwrap();
        store.remove_dir(5).unwrap();
        assert!(!seg.exists());
    }

    #[test]
    fn write_and_read_ack_and_tmp_cleaning_on_scan() {
        use crate::ack::{JournalIdentity, UploadAck};
        use observer_pl::ingest::FileDescriptor;

        let root = temp_root();
        let seg = root.path().join("6");
        std::fs::create_dir_all(&seg).unwrap();
        std::fs::write(seg.join("screen.mp4"), b"12345").unwrap();

        let store = LocalSealedStore::new(root.path(), 300);
        assert_eq!(store.read_ack(6).unwrap(), None);

        let ack = UploadAck::new_upload(
            JournalIdentity {
                instance_id: "inst-1".into(),
                ca_fp_prefix: "1234".into(),
                client_cert_sha256: "abcd".into(),
            },
            "20260324",
            "120000_300",
            "120000_300",
            "ok",
            &[FileDescriptor {
                submitted: "screen.mp4".into(),
                written: "screen.mp4".into(),
                size: 5,
                sha256: "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855".into(),
                disposition: "written".into(),
            }],
        );

        store.write_ack(6, &ack).unwrap();
        let read_back = store.read_ack(6).unwrap();
        assert_eq!(read_back, Some(ack));

        // Stray .uploaded.tmp is unlinked on scan
        std::fs::write(seg.join(".uploaded.tmp"), b"stray").unwrap();
        assert!(seg.join(".uploaded.tmp").exists());
        let _ = store.scan().unwrap();
        assert!(!seg.join(".uploaded.tmp").exists());
    }

    #[test]
    fn quarantine_collision_naming() {
        let root = temp_root();
        let store = LocalSealedStore::new(root.path(), 300);

        let seg7 = root.path().join("7");
        std::fs::create_dir_all(&seg7).unwrap();
        std::fs::write(seg7.join("screen.mp4"), b"payload1").unwrap();
        store.quarantine(7, "journal-a").unwrap();
        assert!(root.path().join("quarantine/7").is_dir());

        std::fs::create_dir_all(&seg7).unwrap();
        std::fs::write(seg7.join("screen.mp4"), b"payload2").unwrap();
        store.quarantine(7, "journal-a").unwrap();
        assert!(root.path().join("quarantine/7-2").is_dir());

        std::fs::create_dir_all(&seg7).unwrap();
        std::fs::write(seg7.join("screen.mp4"), b"payload3").unwrap();
        store.quarantine(7, "journal-a").unwrap();
        assert!(root.path().join("quarantine/7-3").is_dir());
    }

    #[test]
    fn quarantined_media_dirs_count_and_modified() {
        let root = temp_root();
        let store = LocalSealedStore::new(root.path(), 300);

        assert_eq!(store.quarantined_media_dirs().unwrap(), 0);

        let q1 = root.path().join("quarantine/1");
        std::fs::create_dir_all(&q1).unwrap();
        std::fs::write(q1.join("screen.mp4"), b"media").unwrap();

        let q2 = root.path().join("quarantine/2-2");
        std::fs::create_dir_all(&q2).unwrap();
        std::fs::write(q2.join("audio.flac"), b"media").unwrap();

        // An empty quarantine dir without media files does not count
        let q3 = root.path().join("quarantine/3");
        std::fs::create_dir_all(&q3).unwrap();
        std::fs::write(q3.join(".len"), b"300").unwrap();

        let q_empty = root.path().join("quarantine/empty");
        std::fs::create_dir_all(&q_empty).unwrap();

        let q_partial = root.path().join("quarantine/partial");
        std::fs::create_dir_all(&q_partial).unwrap();
        std::fs::write(q_partial.join("clip.partial"), b"partial").unwrap();

        // The refusing journal's record is not media either
        let q4 = root.path().join("quarantine/4");
        std::fs::create_dir_all(&q4).unwrap();
        std::fs::write(q4.join(REFUSED_BY_MARKER), b"journal-a").unwrap();

        assert_eq!(store.quarantined_media_dirs().unwrap(), 3);

        // Test modified
        assert!(store.modified(1, "screen.mp4").is_err());
        let seg5 = root.path().join("5");
        std::fs::create_dir_all(&seg5).unwrap();
        std::fs::write(seg5.join("test.txt"), b"test").unwrap();
        assert!(store.modified(5, "test.txt").is_ok());
        assert!(store.modified(5, "missing.txt").is_err());
    }

    #[test]
    fn a_refused_segment_returns_to_pending_for_another_journal_only() {
        let root = temp_root();
        let store = LocalSealedStore::new(root.path(), 300);
        let seg = root.path().join("7");
        std::fs::create_dir_all(&seg).unwrap();
        std::fs::write(seg.join(SCREEN_FILE_NAME), b"MP4").unwrap();
        std::fs::write(seg.join(LEN_FILE_NAME), b"300").unwrap();
        store.quarantine(7, "journal-a").unwrap();

        // The journal that refused it does not get it back.
        assert_eq!(store.release_refused("journal-a").unwrap(), 0);
        assert!(store.scan().unwrap().is_empty());

        // A different journal does, with the media and LEN intact and no
        // trace of the old refusal.
        assert_eq!(store.release_refused("journal-b").unwrap(), 1);
        assert!(!root.path().join("quarantine/7").exists());
        let segs = store.scan().unwrap();
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].index, 7);
        assert_eq!(segs[0].len_secs, Some(300));
        assert_eq!(segs[0].files, vec![SCREEN_FILE_NAME]);
        assert!(!seg.join(REFUSED_BY_MARKER).exists());

        // Once is once: nothing left to release.
        assert_eq!(store.release_refused("journal-b").unwrap(), 0);
        assert_eq!(store.quarantined_media_dirs().unwrap(), 0);
    }

    #[test]
    fn release_leaves_set_asides_no_journal_refused() {
        let root = temp_root();
        let store = LocalSealedStore::new(root.path(), 300);
        // A seal collision and a recovery quarantine carry no refusing journal.
        let collision = root.path().join("quarantine/9");
        std::fs::create_dir_all(&collision).unwrap();
        std::fs::write(collision.join(SCREEN_FILE_NAME), b"MP4").unwrap();
        let recovered = root.path().join("quarantine/10.incomplete");
        std::fs::create_dir_all(&recovered).unwrap();
        std::fs::write(recovered.join(SCREEN_FILE_NAME), b"MP4").unwrap();

        assert_eq!(store.release_refused("journal-b").unwrap(), 0);
        assert!(collision.is_dir());
        assert!(recovered.is_dir());
        assert!(store.scan().unwrap().is_empty());
    }

    #[test]
    fn release_waits_while_the_index_is_already_pending() {
        let root = temp_root();
        let store = LocalSealedStore::new(root.path(), 300);
        for payload in [b"first".as_slice(), b"second".as_slice()] {
            let seg = root.path().join("7");
            std::fs::create_dir_all(&seg).unwrap();
            std::fs::write(seg.join(SCREEN_FILE_NAME), payload).unwrap();
            store.quarantine(7, "journal-a").unwrap();
        }
        assert!(root.path().join("quarantine/7").is_dir());
        assert!(root.path().join("quarantine/7-2").is_dir());

        // Only one can occupy index 7; the other waits for the next call.
        assert_eq!(store.release_refused("journal-b").unwrap(), 1);
        assert_eq!(store.scan().unwrap().len(), 1);
        assert_eq!(store.release_refused("journal-b").unwrap(), 0);

        store.remove(7).unwrap();
        assert_eq!(store.release_refused("journal-b").unwrap(), 1);
        assert_eq!(store.scan().unwrap().len(), 1);
        assert_eq!(store.quarantined_media_dirs().unwrap(), 0);
    }

    #[test]
    fn scan_drops_a_stray_refusal_record_from_a_pending_dir() {
        let root = temp_root();
        let seg = root.path().join("7");
        std::fs::create_dir_all(&seg).unwrap();
        std::fs::write(seg.join(SCREEN_FILE_NAME), b"MP4").unwrap();
        std::fs::write(seg.join(REFUSED_BY_MARKER), b"journal-a").unwrap();

        let store = LocalSealedStore::new(root.path(), 300);
        let segs = store.scan().unwrap();
        assert_eq!(segs[0].files, vec![SCREEN_FILE_NAME]);
        assert!(!seg.join(REFUSED_BY_MARKER).exists());
    }

    #[test]
    fn primary_source_prefers_screen_then_audio_then_activity_as_screen() {
        let seg = |files: &[&str]| SealedSegment {
            index: 1,
            boundary_epoch_secs: 300,
            len_secs: None,
            audio_sources: Vec::new(),
            files: files.iter().map(|s| (*s).to_string()).collect(),
        };
        assert_eq!(
            seg(&[
                SCREEN_FILE_NAME,
                AUDIO_FILE_NAME,
                "000000_a_desktop_activity.jsonl"
            ])
            .primary_source(),
            Some("screen")
        );
        assert_eq!(
            seg(&["screen.mp4", AUDIO_FILE_NAME]).primary_source(),
            Some("screen")
        );
        assert_eq!(
            seg(&[AUDIO_FILE_NAME, "000000_a_desktop_activity.jsonl"]).primary_source(),
            Some("audio")
        );
        assert_eq!(seg(&["mic.pcm"]).primary_source(), Some("audio"));
        assert_eq!(
            seg(&["000000_a_desktop_activity.jsonl"]).primary_source(),
            Some("screen")
        );
        assert_eq!(seg(&[]).primary_source(), None);
        assert_eq!(seg(&["unrelated.bin"]).primary_source(), None);
    }

    #[test]
    fn list_and_remove_quarantined_segment_enforces_flat_non_reparse_boundary() {
        let root = temp_root();
        let store = LocalSealedStore::new(root.path(), 300);

        // Missing quarantine dir lists cleanly as empty.
        assert!(store.list_quarantined_segments().unwrap().is_empty());

        let seg = root.path().join("42");
        std::fs::create_dir_all(&seg).unwrap();
        std::fs::write(seg.join(AUDIO_FILE_NAME), b"FLAC1234").unwrap();
        store.quarantine(42, "journal-a").unwrap();

        let listed = store.list_quarantined_segments().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "42");
        assert_eq!(listed[0].primary_source.as_deref(), Some("audio"));
        assert_eq!(listed[0].file_count, 1);
        assert_eq!(listed[0].total_bytes, 8);

        // Reject invalid segment names.
        for bad in ["", ".", "..", "a/b", r"a\b", "../42"] {
            assert!(
                store.remove_quarantined_segment(bad).is_err(),
                "expected invalid name {bad:?} to be rejected"
            );
        }

        // Reject nested subdirectory inside quarantined segment.
        let nested = root.path().join("quarantine/99");
        std::fs::create_dir_all(nested.join("sub")).unwrap();
        std::fs::write(nested.join("sub/file.bin"), b"x").unwrap();
        assert!(store.remove_quarantined_segment("99").is_err());
        assert!(nested.is_dir());

        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let outside = temp_root();
            let outside_file = outside.path().join("secret.txt");
            std::fs::write(&outside_file, b"keep").unwrap();

            // Target directory symlink must be rejected.
            symlink(outside.path(), root.path().join("quarantine/linkdir")).unwrap();
            assert!(store.remove_quarantined_segment("linkdir").is_err());
            assert!(outside_file.exists());

            // Nested file symlink inside quarantined segment must be rejected.
            let with_link = root.path().join("quarantine/100");
            std::fs::create_dir_all(&with_link).unwrap();
            symlink(&outside_file, with_link.join("bad.mp4")).unwrap();
            assert!(store.remove_quarantined_segment("100").is_err());
            assert!(outside_file.exists());
            assert!(with_link.exists());
        }

        // Valid flat quarantined segment removes cleanly.
        store.remove_quarantined_segment("42").unwrap();
        assert!(!root.path().join("quarantine/42").exists());

        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let sym_root = temp_root();
            let outside_q = temp_root();
            let target_seg = outside_q.path().join("77");
            std::fs::create_dir_all(&target_seg).unwrap();
            std::fs::write(target_seg.join("screen.mp4"), b"keep").unwrap();
            symlink(outside_q.path(), sym_root.path().join("quarantine")).unwrap();
            let sym_store = LocalSealedStore::new(sym_root.path().to_path_buf(), 300);
            assert!(sym_store.quarantined_media_dirs().is_err());
            assert!(sym_store.list_quarantined_segments().is_err());
            assert!(sym_store.remove_quarantined_segment("77").is_err());
            assert!(target_seg.join("screen.mp4").exists());
        }
    }
}
