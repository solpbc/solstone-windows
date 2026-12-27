// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Windows platform glue.
//!
//! **Platform tier** — `windows-rs` quarantine; `unsafe` permitted here only.
//! Holds the OS-bound seams the engine and shell need: the session/power
//! notification pump, the per-session named-mutex single-instance gate, the
//! `%LocalAppData%` path layout, and the real `SegmentFs` / `RecoveryFs`
//! implementations that back the pure rotation and recovery logic.
//!
//! The filesystem implementations are std-only and host-testable. The
//! notification pump and named-mutex gate use Windows APIs only behind
//! `#[cfg(windows)]`; off-Windows they remain honest no-op stubs so the platform
//! crate compiles on the Linux dev host.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use observer_model::{
    AudioFormat, CaptureChunk, SegmentKey, SourceKind, AUDIO_FILE_NAME, AUDIO_SOURCES_FILE_NAME,
    LEN_FILE_NAME, SCREEN_FILE_NAME,
};
use observer_recovery::{RecoveryFs, StaleSegment};
use observer_segment::{is_live_segment, SegmentFs, DEFAULT_SEGMENT_SECS};

pub mod about_observation;
/// Where Windows registers an installed program (`App Paths`, safe `winreg`).
pub mod app_paths;
pub mod autostart;
pub mod connection_cost;
#[cfg(windows)]
#[allow(unsafe_code)]
pub mod dashboard_hello;
#[allow(unsafe_code)]
pub mod locale;
/// The top of Home and of the journal window, without a system bar.
#[cfg(windows)]
#[allow(unsafe_code)]
pub mod window_strip;
pub use connection_cost::{connection_cost, PlatformConnectionCost, PlatformConnectionCostKind};
#[allow(unsafe_code)]
pub mod desktop_activity;
pub use desktop_activity::{is_pump_ready, mark_pump_registration_finished};
pub mod caption_color;
/// Directory file ids for the Obsidian source (one enumeration per directory).
#[allow(unsafe_code)]
pub mod dir_file_ids;
#[allow(unsafe_code)]
pub mod file_picker;
/// The native folder picker.
#[allow(unsafe_code)]
pub mod folder_picker;
/// Windows platform hooks for the folder source (Cloud Files API, Zone.Identifier ADS, WIC conversion, NTFS file IDs).
pub mod folders;
#[allow(unsafe_code)]
pub mod local_offset;
#[allow(unsafe_code)]
pub mod log_save;
#[allow(unsafe_code)]
pub mod notice;
#[cfg(windows)]
#[allow(unsafe_code)]
pub mod page_eval;
/// RAII handle-based Windows power request guard for active import delivery.
pub mod power_hold;
pub mod scheme;
/// Windows' Screenshots folder, the folder listing and WIC conversion.
#[allow(unsafe_code)]
pub mod screenshots;
pub mod setup_over;
pub mod setup_restart;
pub mod toast;
pub mod window_focus;

/// Same-user named-pipe endpoints and client verification (Win32 security calls).
#[allow(unsafe_code)]
pub mod browser_pipe;
/// Native-messaging host registration (HKCU, safe `winreg`).
pub mod browser_registration;
#[cfg(windows)]
pub mod private_file;

#[cfg(windows)]
#[allow(unsafe_code)]
pub mod journal_document_filter;
#[cfg(windows)]
#[allow(unsafe_code)]
pub mod journal_import_channel;

pub use desktop_activity::DesktopActivityProbe;
pub use desktop_activity::{is_pump_degraded, is_session_eligible, set_pump_degraded};
pub use local_offset::WindowsLocalOffset;

/// The per-user data root: `%LocalAppData%\Solstone`. Falls back to a temp path
/// off-Windows so the type is host-constructible for tests.
pub fn local_data_root() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let mut p = PathBuf::from(local);
        p.push("Solstone");
        p
    } else {
        // Host fallback (dev/test). Production always has %LocalAppData%.
        let mut p = std::env::temp_dir();
        p.push("solstone");
        p
    }
}

/// The active segments directory under the data root.
pub fn segments_dir() -> PathBuf {
    local_data_root().join("segments")
}

/// The log directory under the data root (`make run` tails this).
pub fn logs_dir() -> PathBuf {
    local_data_root().join("logs")
}

fn incomplete_dir(root: &Path, key: SegmentKey) -> PathBuf {
    root.join(format!("{}.incomplete", key.index))
}

fn sealed_dir(root: &Path, key: SegmentKey) -> PathBuf {
    root.join(key.index.to_string())
}

fn source_file_name(source: SourceKind) -> &'static str {
    match source {
        SourceKind::Screen => SCREEN_FILE_NAME,
        SourceKind::SystemAudio => "system-audio.pcm",
        SourceKind::Mic => "mic.pcm",
        SourceKind::DesktopActivity => {
            unreachable!("desktop activity files are named per-process with segment key")
        }
    }
}

fn source_fmt_file_name(source: SourceKind) -> &'static str {
    match source {
        SourceKind::Screen => unreachable!("screen chunks do not have audio format sidecars"),
        SourceKind::SystemAudio => "system-audio.fmt.json",
        SourceKind::Mic => "mic.fmt.json",
        SourceKind::DesktopActivity => {
            unreachable!("desktop activity chunks do not have audio format sidecars")
        }
    }
}

fn source_timeline_file_name(source: SourceKind) -> &'static str {
    match source {
        SourceKind::Screen => unreachable!("screen chunks do not have timeline sidecars"),
        SourceKind::SystemAudio => "system-audio.timeline",
        SourceKind::Mic => "mic.timeline",
        SourceKind::DesktopActivity => {
            unreachable!("desktop activity chunks do not have timeline sidecars")
        }
    }
}

fn has_retained_activity(dir: &Path) -> io::Result<bool> {
    if !dir.is_dir() {
        return Ok(false);
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.ends_with("_desktop_activity.jsonl") {
            let meta = entry.metadata()?;
            if meta.is_file() && meta.len() > 0 {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn has_sealable_media(dir: &Path) -> io::Result<bool> {
    // Partial files are never counted as sealable media because only the bare
    // final per-source filenames are probed here.
    for name in [
        SCREEN_FILE_NAME,
        source_file_name(SourceKind::SystemAudio),
        source_file_name(SourceKind::Mic),
        AUDIO_FILE_NAME,
        PRIOR_AUDIO,
    ] {
        // Only a known absence or empty file can justify quarantine.
        // An uncertain input must reach finalize, which can defer it.
        match fs::metadata(dir.join(name)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Ok(meta) if meta.is_file() && meta.len() == 0 => continue,
            _ => return Ok(true),
        }
    }
    has_retained_activity(dir)
}

struct PresentSealAudioSource {
    pcm_path: PathBuf,
    fmt_path: PathBuf,
    timeline_path: PathBuf,
    bytes: Vec<u8>,
    timeline_bytes: Option<Vec<u8>>,
    format: AudioFormat,
}

enum SealAudioSource {
    Absent,
    Orphan,
    Present(PresentSealAudioSource),
}

impl SealAudioSource {
    fn combine_input(&self) -> Option<observer_audio::TimedSourceInput<'_>> {
        match self {
            Self::Present(source) => Some((
                source.bytes.as_slice(),
                source.format,
                source.timeline_bytes.as_deref(),
            )),
            Self::Absent | Self::Orphan => None,
        }
    }
}

fn read_seal_audio_source(dir: &Path, source: SourceKind) -> io::Result<SealAudioSource> {
    let pcm_path = dir.join(source_file_name(source));
    match fs::metadata(&pcm_path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(SealAudioSource::Absent),
        Err(e) => return Err(e),
        Ok(meta) if !meta.is_file() => return Err(io::Error::other("invalid audio input")),
        Ok(meta) if meta.len() == 0 => return Ok(SealAudioSource::Absent),
        Ok(_) => {}
    }

    let fmt_path = dir.join(source_fmt_file_name(source));
    let fmt_bytes = match fs::read(&fmt_path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(SealAudioSource::Orphan),
        Err(err) => return Err(err),
    };
    let Ok(format) = serde_json::from_slice::<AudioFormat>(&fmt_bytes) else {
        return Ok(SealAudioSource::Orphan);
    };

    let timeline_path = dir.join(source_timeline_file_name(source));
    let timeline_bytes = match fs::read(&timeline_path) {
        Ok(bytes) => Some(bytes),
        Err(err) if err.kind() == io::ErrorKind::NotFound => None,
        Err(err) => return Err(err),
    };

    Ok(SealAudioSource::Present(PresentSealAudioSource {
        bytes: fs::read(&pcm_path)?,
        pcm_path,
        fmt_path,
        timeline_path,
        timeline_bytes,
        format,
    }))
}

fn remove_audio_source_files(
    pcm_path: &Path,
    fmt_path: &Path,
    timeline_path: &Path,
) -> io::Result<()> {
    remove_marker_if_exists(pcm_path)?;
    remove_marker_if_exists(fmt_path)?;
    remove_marker_if_exists(timeline_path)?;
    Ok(())
}

fn remove_zero_byte_audio_sources(dir: &Path) -> io::Result<()> {
    for source in [SourceKind::Mic, SourceKind::SystemAudio] {
        let pcm_path = dir.join(source_file_name(source));
        if pcm_path.is_file() && pcm_path.metadata()?.len() == 0 {
            remove_audio_source_files(
                &pcm_path,
                &dir.join(source_fmt_file_name(source)),
                &dir.join(source_timeline_file_name(source)),
            )?;
        }
    }
    Ok(())
}

fn remove_present_audio_sources(sources: [&SealAudioSource; 2]) -> io::Result<()> {
    for source in sources {
        if let SealAudioSource::Present(source) = source {
            remove_audio_source_files(&source.pcm_path, &source.fmt_path, &source.timeline_path)?;
        }
    }
    Ok(())
}

const MIX_COMPLETE: &str = ".mix-complete";
const PRIOR_AUDIO: &str = ".prior.flac";
const PRIOR_SOURCES: &str = ".prior-sources";

fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn audio_sources(path: &Path) -> io::Result<Vec<String>> {
    serde_json::from_slice(&fs::read(path)?)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

// Only a synced pair can retire its inputs. Leave the marker in place
// through every unlink, including a prior mix used by a reopened window.
fn finish_mix(dir: &Path) -> io::Result<()> {
    let marker = dir.join(MIX_COMPLETE);
    if marker.try_exists()? {
        // A directory blocking marker creation is not a commit.
        if !fs::metadata(&marker)?.is_file()
            || fs::metadata(dir.join(AUDIO_FILE_NAME))?.len() == 0
            || audio_sources(&dir.join(AUDIO_SOURCES_FILE_NAME))?.is_empty()
        {
            return Err(io::Error::other("incomplete mix commit"));
        }
    } else {
        // An older writer could stop after removing mic.pcm. Mere presence
        // of audio.flac is insufficient: full raw inputs always win.
        if dir.join(PRIOR_AUDIO).try_exists()?
            || !dir.join(AUDIO_FILE_NAME).try_exists()?
            || dir.join(source_file_name(SourceKind::Mic)).try_exists()?
            || !dir.join(AUDIO_SOURCES_FILE_NAME).try_exists()?
        {
            return Ok(());
        }
        let sys = read_seal_audio_source(dir, SourceKind::SystemAudio)?;
        let Some(input) = sys.combine_input() else {
            return Ok(());
        };
        let origins = match audio_sources(&dir.join(AUDIO_SOURCES_FILE_NAME)) {
            Ok(origins) => origins,
            Err(e) if e.kind() == io::ErrorKind::InvalidData => return Ok(()),
            Err(e) => return Err(e),
        };
        if origins != ["microphone", "computer"]
            || !observer_audio::contains_computer_track(
                &fs::read(dir.join(AUDIO_FILE_NAME))?,
                input,
            )
            .map_err(io::Error::other)?
        {
            return Ok(());
        }
        write_synced(&marker, b"")?;
    }
    for source in [SourceKind::Mic, SourceKind::SystemAudio] {
        remove_audio_source_files(
            &dir.join(source_file_name(source)),
            &dir.join(source_fmt_file_name(source)),
            &dir.join(source_timeline_file_name(source)),
        )?;
    }
    remove_marker_if_exists(&dir.join(PRIOR_AUDIO))?;
    remove_marker_if_exists(&dir.join(PRIOR_SOURCES))?;
    remove_marker_if_exists(&marker)
}

// Before opening the first new writer, put any completed prefix beyond
// reach of the next encode. The rename commits this step before any append.
fn prepare_audio_append(dir: &Path) -> io::Result<()> {
    finish_mix(dir)?;
    if !dir.join(PRIOR_AUDIO).try_exists()?
        && dir.join(AUDIO_FILE_NAME).try_exists()?
        && dir.join(AUDIO_SOURCES_FILE_NAME).try_exists()?
        && !dir.join(source_file_name(SourceKind::Mic)).try_exists()?
        && !dir
            .join(source_file_name(SourceKind::SystemAudio))
            .try_exists()?
    {
        write_synced(
            &dir.join(PRIOR_SOURCES),
            &fs::read(dir.join(AUDIO_SOURCES_FILE_NAME))?,
        )?;
        fs::rename(dir.join(AUDIO_FILE_NAME), dir.join(PRIOR_AUDIO))?;
    }
    Ok(())
}

fn seal_audio_flac(dir: &Path) -> io::Result<()> {
    finish_mix(dir)?;
    let mic = read_seal_audio_source(dir, SourceKind::Mic)?;
    let sys = read_seal_audio_source(dir, SourceKind::SystemAudio)?;
    let prior = dir.join(PRIOR_AUDIO);
    if !prior.try_exists()? {
        // The previous process may have stopped before the prefix rename.
        remove_marker_if_exists(&dir.join(PRIOR_SOURCES))?;
    }
    if matches!(mic, SealAudioSource::Orphan) || matches!(sys, SealAudioSource::Orphan) {
        // Preserve untyped bytes as usual alongside the last good mix.
        // Leave the prefix intact until both canonical files are durable.
        if prior.try_exists()? {
            write_synced(&dir.join(AUDIO_FILE_NAME), &fs::read(&prior)?)?;
            write_synced(
                &dir.join(AUDIO_SOURCES_FILE_NAME),
                &fs::read(dir.join(PRIOR_SOURCES))?,
            )?;
            fs::remove_file(prior)?;
            remove_marker_if_exists(&dir.join(PRIOR_SOURCES))?;
        }
        return Ok(());
    }

    let previous = prior.try_exists()?.then(|| fs::read(prior)).transpose()?;
    let mut heard = if previous.is_some() {
        audio_sources(&dir.join(PRIOR_SOURCES))?
    } else {
        Vec::new()
    };
    let flac = observer_audio::extend_mix(
        previous.as_deref(),
        mic.combine_input(),
        sys.combine_input(),
    )
    .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;

    let Some(bytes) = flac else {
        remove_present_audio_sources([&mic, &sys])?;
        remove_zero_byte_audio_sources(dir)?;
        return Ok(());
    };

    for (source, kind) in [(&mic, "microphone"), (&sys, "computer")] {
        if matches!(source, SealAudioSource::Present(_)) && !heard.iter().any(|s| s == kind) {
            heard.push(kind.to_owned());
        }
    }
    write_synced(&dir.join(AUDIO_FILE_NAME), &bytes)?;
    write_synced(
        &dir.join(AUDIO_SOURCES_FILE_NAME),
        &serde_json::to_vec(&heard)?,
    )?;
    write_synced(&dir.join(MIX_COMPLETE), b"")?;
    finish_mix(dir)
}

/// Read only the 42-byte FLAC magic + STREAMINFO header to compute duration
/// without loading multi-megabyte sealed `audio.flac` payloads into memory.
fn read_flac_duration<R: io::Read>(mut reader: R) -> io::Result<Option<f64>> {
    let mut buf = [0u8; 42];
    let mut filled = 0;
    while filled < buf.len() {
        match reader.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        }
    }
    Ok(observer_audio::flac_duration_secs(&buf[..filled]))
}

/// Compute and durably persist the honest LEN sidecar for a sealed segment.
/// Reads the sealed audio.flac duration if present; else uses the video end
/// hint (normal seal) or the ceiling (recovery, hint None). Written BEFORE the
/// atomic rename so a persist failure fails the seal visibly (dir stays
/// .incomplete for recovery) rather than falling through to a nominal LEN.
fn persist_seal_len(dir: &Path, video_end_secs: Option<f64>, period_secs: u64) -> io::Result<u64> {
    let audio_secs = match File::open(dir.join(AUDIO_FILE_NAME)) {
        Ok(file) => read_flac_duration(file)?,
        Err(err) if err.kind() == io::ErrorKind::NotFound => None,
        Err(err) => return Err(err),
    };
    let retained_activity = has_retained_activity(dir)?;
    let len = observer_segment::duration::resolve_len_secs(
        audio_secs,
        video_end_secs,
        period_secs,
        retained_activity,
    );
    let mut file = File::create(dir.join(LEN_FILE_NAME))?;
    file.write_all(len.to_string().as_bytes())?;
    file.sync_all()?;
    Ok(len)
}

fn drop_entry(path: &Path) -> io::Result<()> {
    if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

fn next_quarantine_path(quarantine: &Path, preferred_name: &str) -> PathBuf {
    let mut candidate = quarantine.join(preferred_name);
    let mut counter = 2;
    while candidate.exists() {
        candidate = quarantine.join(format!("{preferred_name}-{counter}"));
        counter += 1;
    }
    candidate
}

fn remove_marker_if_exists(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err),
    }
}

fn seal_or_merge(incomplete: &Path, sealed: &Path, period_secs: u64) -> io::Result<()> {
    if !sealed.exists() {
        return fs::rename(incomplete, sealed);
    }

    let mut incoming_entries = Vec::new();
    let mut has_media_collision = false;
    let mut has_new_activity = false;

    for entry in fs::read_dir(incomplete)? {
        let entry = entry?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        let is_media =
            name_str != LEN_FILE_NAME && name_str != ".uploaded" && name_str != ".uploaded.tmp";
        if is_media && sealed.join(&name).exists() {
            has_media_collision = true;
        }
        if is_media && name_str.ends_with("_desktop_activity.jsonl") {
            let meta = entry.metadata()?;
            if meta.len() > 0 && !sealed.join(&name).exists() {
                has_new_activity = true;
            }
        }
        incoming_entries.push((entry.path(), name, is_media));
    }

    if has_new_activity {
        let temp_len_path = sealed.join(format!("{LEN_FILE_NAME}.tmp"));
        {
            let mut file = File::create(&temp_len_path)?;
            file.write_all(period_secs.to_string().as_bytes())?;
            file.sync_all()?;
        }
        if let Err(err) = fs::rename(&temp_len_path, sealed.join(LEN_FILE_NAME)) {
            let _ = fs::remove_file(&temp_len_path);
            return Err(err);
        }
        remove_marker_if_exists(&sealed.join(".uploaded"))?;
        remove_marker_if_exists(&sealed.join(".uploaded.tmp"))?;
    }

    if has_media_collision {
        // New immutable activity survives media-name collisions on a restart.
        // Invalidate the old acknowledgement before exposing any new file.
        if has_new_activity {
            for (source, name, is_payload) in &incoming_entries {
                if *is_payload
                    && name.to_string_lossy().ends_with("_desktop_activity.jsonl")
                    && !sealed.join(name).exists()
                    && source.metadata()?.len() > 0
                {
                    fs::rename(source, sealed.join(name))?;
                }
            }
        }
        let segments_root = sealed
            .parent()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no segments root"))?;
        let quarantine = segments_root.join("quarantine");
        fs::create_dir_all(&quarantine)?;
        let preferred = sealed
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("conflict");
        for (source, name, is_payload) in &incoming_entries {
            if !is_payload && name.to_string_lossy() != LEN_FILE_NAME && source.exists() {
                drop_entry(source)?;
            }
        }
        return fs::rename(incomplete, next_quarantine_path(&quarantine, preferred));
    }

    for (source, name, _is_media) in incoming_entries {
        let target = sealed.join(&name);
        if target.exists() {
            drop_entry(&source)?;
        } else {
            fs::rename(&source, target)?;
        }
    }
    fs::remove_dir(incomplete)?;

    Ok(())
}

fn remove_partial_media(dir: &Path) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name.ends_with(".partial") {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

fn absolute_string(path: &Path) -> io::Result<String> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };
    Ok(absolute.to_string_lossy().into_owned())
}

/// Outcome of the single-instance acquisition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceLock {
    /// This process owns the per-session lock; proceed.
    Acquired,
    /// Another instance already owns it in this interactive session.
    AlreadyRunning,
}

/// Acquire the per-session single-instance lock.
#[cfg(not(windows))]
pub fn acquire_single_instance(_name: &str) -> InstanceLock {
    InstanceLock::Acquired
}

/// Acquire the per-session single-instance lock.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn acquire_single_instance(name: &str) -> InstanceLock {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;

    let full_name = format!("Local\\{name}");
    let wide: Vec<u16> = full_name.encode_utf16().chain(Some(0)).collect();
    let handle = unsafe { CreateMutexW(None, true, PCWSTR(wide.as_ptr())) };
    let Ok(handle) = handle else {
        return InstanceLock::AlreadyRunning;
    };

    let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    let _held_for_process_lifetime = Box::leak(Box::new(handle));
    if already_exists {
        InstanceLock::AlreadyRunning
    } else {
        InstanceLock::Acquired
    }
}

/// Whether this PC runs on mains power. Only a reading of "on battery" says
/// no: a desktop with no battery, or a status Windows cannot report, is mains.
#[cfg(not(windows))]
pub fn on_mains_power() -> bool {
    true
}

/// Whether Windows Battery Saver / Energy Saver is currently active.
#[cfg(not(windows))]
pub fn battery_saver_on() -> bool {
    false
}

/// Whether this PC runs on mains power. Only a reading of "on battery" says
/// no: a desktop with no battery, or a status Windows cannot report, is mains.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn on_mains_power() -> bool {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: `status` is a valid, writable SYSTEM_POWER_STATUS for the call.
    match unsafe { GetSystemPowerStatus(&mut status) } {
        Ok(()) => status.ACLineStatus != 0,
        Err(_) => true,
    }
}

/// Whether Windows Battery Saver / Energy Saver is currently active
/// (`SYSTEM_POWER_STATUS.SystemStatusFlag != 0`).
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn battery_saver_on() -> bool {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: `status` is a valid, writable SYSTEM_POWER_STATUS for the call.
    match unsafe { GetSystemPowerStatus(&mut status) } {
        Ok(()) => status.SystemStatusFlag != 0,
        Err(_) => false,
    }
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn connectivity_became_available(prev: i32, next: i32, unknown: i32, none: i32) -> bool {
    prev != unknown && next != none && next != unknown && next != prev
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn connectivity_changed(prev: i32, next: i32, unknown: i32) -> bool {
    next != prev && next != unknown
}

/// False only while Windows reports that this PC has no network at all. Any
/// other reading, including none yet or one Windows cannot give, is true.
#[cfg(not(windows))]
pub fn network_available() -> bool {
    true
}

/// Register a lightweight, non-blocking wake callback invoked whenever Windows
/// reports network connectivity becoming available or changing while available.
#[cfg(not(windows))]
pub fn on_network_available(_callback: std::sync::Arc<dyn Fn() + Send + Sync>) {}

/// Register a lightweight, non-blocking wake callback invoked whenever Windows
/// reports any network connectivity level transition (gain, change, or loss).
#[cfg(not(windows))]
pub fn on_network_changed(_callback: std::sync::Arc<dyn Fn() + Send + Sync>) {}

/// False only while Windows reports that this PC has no network at all. Any
/// other reading, including none yet or one Windows cannot give, is true.
/// The first call subscribes to Windows' connectivity hint for the life of
/// the process; each later call reads the last hint Windows delivered.
#[cfg(windows)]
pub fn network_available() -> bool {
    network_hint::available()
}

/// Register a lightweight, non-blocking wake callback invoked whenever Windows
/// reports network connectivity becoming available or changing while available.
#[cfg(windows)]
pub fn on_network_available(callback: std::sync::Arc<dyn Fn() + Send + Sync>) {
    network_hint::on_available(callback);
}

/// Register a lightweight, non-blocking wake callback invoked whenever Windows
/// reports any network connectivity level transition (gain, change, or loss).
#[cfg(windows)]
pub fn on_network_changed(callback: std::sync::Arc<dyn Fn() + Send + Sync>) {
    network_hint::on_changed(callback);
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod network_hint {
    use std::sync::atomic::{AtomicI32, Ordering};
    use std::sync::{Arc, Mutex, Once, OnceLock};

    use windows::Win32::Foundation::{BOOLEAN, HANDLE, NO_ERROR};
    use windows::Win32::NetworkManagement::IpHelper::NotifyNetworkConnectivityHintChange;
    use windows::Win32::Networking::WinSock::{
        NetworkConnectivityLevelHintNone, NetworkConnectivityLevelHintUnknown,
        NL_NETWORK_CONNECTIVITY_HINT,
    };

    type WakeCallback = Arc<dyn Fn() + Send + Sync>;

    static LEVEL: AtomicI32 = AtomicI32::new(NetworkConnectivityLevelHintUnknown.0);
    static SUBSCRIBE: Once = Once::new();
    static CALLBACKS: OnceLock<Mutex<Vec<WakeCallback>>> = OnceLock::new();
    static CHANGED_CALLBACKS: OnceLock<Mutex<Vec<WakeCallback>>> = OnceLock::new();

    fn callbacks() -> &'static Mutex<Vec<WakeCallback>> {
        CALLBACKS.get_or_init(|| Mutex::new(Vec::new()))
    }

    fn changed_callbacks() -> &'static Mutex<Vec<WakeCallback>> {
        CHANGED_CALLBACKS.get_or_init(|| Mutex::new(Vec::new()))
    }

    unsafe extern "system" fn changed(
        _context: *const core::ffi::c_void,
        hint: NL_NETWORK_CONNECTIVITY_HINT,
    ) {
        let next = hint.ConnectivityLevel.0;
        let prev = LEVEL.swap(next, Ordering::AcqRel);
        if super::connectivity_changed(prev, next, NetworkConnectivityLevelHintUnknown.0) {
            let listeners = changed_callbacks()
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone();
            for listener in listeners {
                listener();
            }
        }
        if super::connectivity_became_available(
            prev,
            next,
            NetworkConnectivityLevelHintUnknown.0,
            NetworkConnectivityLevelHintNone.0,
        ) {
            let listeners = callbacks()
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone();
            for listener in listeners {
                listener();
            }
        }
    }

    fn ensure_subscribed() {
        SUBSCRIBE.call_once(|| {
            let mut handle = HANDLE::default();
            // SAFETY: `changed` matches the callback signature and only updates
            // atomic state + registered wake callbacks; `handle` is a valid
            // out-pointer. The subscription is kept for the life of the process
            // and never cancelled.
            let status = unsafe {
                NotifyNetworkConnectivityHintChange(
                    Some(changed),
                    None,
                    BOOLEAN::from(true),
                    &mut handle,
                )
            };
            if status != NO_ERROR {
                tracing::warn!(
                    target: "pump",
                    code = status.0,
                    "network connectivity hint unavailable"
                );
            }
        });
    }

    pub(super) fn on_available(callback: WakeCallback) {
        callbacks()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push(callback);
        ensure_subscribed();
    }

    pub(super) fn on_changed(callback: WakeCallback) {
        changed_callbacks()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push(callback);
        ensure_subscribed();
    }

    pub(super) fn available() -> bool {
        ensure_subscribed();
        LEVEL.load(Ordering::Acquire) != NetworkConnectivityLevelHintNone.0
    }
}

/// Read-only probe for application process presence via session mutex and process snapshot.
#[cfg(not(windows))]
pub fn probe_app_presence(
    _mutex_name: &str,
    _image_name: &str,
) -> (
    observer_model::SessionMutexView,
    observer_model::AppPopulation,
) {
    (
        observer_model::SessionMutexView::Failed,
        observer_model::AppPopulation::Unavailable,
    )
}

/// Read-only probe for application process presence via session mutex and process snapshot.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn probe_app_presence(
    mutex_name: &str,
    image_name: &str,
) -> (
    observer_model::SessionMutexView,
    observer_model::AppPopulation,
) {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_FILES,
    };
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};

    let mutex_view = {
        let full_name = format!("Local\\{mutex_name}");
        let wide: Vec<u16> = full_name.encode_utf16().chain(Some(0)).collect();
        let handle =
            unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, PCWSTR(wide.as_ptr())) };
        match handle {
            Ok(h) => {
                let _ = unsafe { CloseHandle(h) };
                observer_model::SessionMutexView::Exists
            }
            Err(error) => {
                let code = error.code();
                if code == ERROR_FILE_NOT_FOUND.into() {
                    observer_model::SessionMutexView::Missing
                } else if code == ERROR_ACCESS_DENIED.into() {
                    observer_model::SessionMutexView::Exists
                } else {
                    observer_model::SessionMutexView::Failed
                }
            }
        }
    };

    let app_population = {
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        match snapshot {
            Ok(handle) => {
                let mut entry = PROCESSENTRY32W {
                    dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                    ..Default::default()
                };
                let mut found = false;
                let mut error_occurred = false;
                let walking = match unsafe { Process32FirstW(handle, &mut entry) } {
                    Ok(()) => true,
                    Err(error) => {
                        if error.code() != ERROR_NO_MORE_FILES.into() {
                            error_occurred = true;
                        }
                        false
                    }
                };

                // The probing process is never its own "present" app: `--dump-state`
                // runs as `solstone-windows-app.exe` itself, so counting it would
                // make every query with no running app read as present-but-silent.
                let own_pid = std::process::id();
                if walking {
                    loop {
                        let len = entry
                            .szExeFile
                            .iter()
                            .position(|&c| c == 0)
                            .unwrap_or(entry.szExeFile.len());
                        let exe_name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                        if entry.th32ProcessID != own_pid
                            && exe_name.eq_ignore_ascii_case(image_name)
                        {
                            found = true;
                            break;
                        }
                        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
                        match unsafe { Process32NextW(handle, &mut entry) } {
                            Ok(()) => {}
                            Err(error) => {
                                if error.code() != ERROR_NO_MORE_FILES.into() {
                                    error_occurred = true;
                                }
                                break;
                            }
                        }
                    }
                }
                let _ = unsafe { CloseHandle(handle) };

                if found {
                    observer_model::AppPopulation::Holder
                } else if error_occurred {
                    observer_model::AppPopulation::Unavailable
                } else {
                    observer_model::AppPopulation::Empty
                }
            }
            Err(_) => observer_model::AppPopulation::Unavailable,
        }
    };

    (mutex_view, app_population)
}

#[cfg(all(test, windows))]
#[allow(unsafe_code)]
mod win_presence_tests {
    use super::*;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        CreateMutexW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE,
    };

    #[test]
    fn probe_random_mutex_is_missing_and_does_not_create() {
        let name = format!("SolstoneNonExistentTestMutex_{}", std::process::id());
        let (mutex_view, _) = probe_app_presence(&name, "nonexistent.exe");
        assert_eq!(mutex_view, observer_model::SessionMutexView::Missing);

        let full_name = format!("Local\\{name}");
        let wide: Vec<u16> = full_name.encode_utf16().chain(Some(0)).collect();
        let handle =
            unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, PCWSTR(wide.as_ptr())) };
        assert!(handle.is_err());
    }

    #[test]
    fn probe_test_created_mutex_is_exists_then_missing() {
        let name = format!("SolstonePresenceTestMutex_{}", std::process::id());
        let full_name = format!("Local\\{name}");
        let wide: Vec<u16> = full_name.encode_utf16().chain(Some(0)).collect();
        let handle = unsafe { CreateMutexW(None, true, PCWSTR(wide.as_ptr())) }.unwrap();

        let (mutex_view, _) = probe_app_presence(&name, "nonexistent.exe");
        assert_eq!(mutex_view, observer_model::SessionMutexView::Exists);

        unsafe {
            let _ = CloseHandle(handle);
        };

        let (mutex_view_after, _) = probe_app_presence(&name, "nonexistent.exe");
        assert_eq!(mutex_view_after, observer_model::SessionMutexView::Missing);
    }

    #[test]
    fn probe_does_not_count_the_probing_process() {
        let exe = std::env::current_exe().expect("test executable path");
        // Folder tests run subprocesses of this test binary concurrently. Give
        // this probe its own image name so those real siblings cannot satisfy it.
        const CHILD: &str = "SOLSTONE_PRESENCE_TEST_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let temp = tempfile::tempdir().unwrap();
            let child = temp
                .path()
                .join(format!("presence-{}.exe", std::process::id()));
            if std::fs::hard_link(&exe, &child).is_err() {
                std::fs::copy(&exe, &child).unwrap();
            }
            let status = std::process::Command::new(child)
                .args([
                    "--exact",
                    "win_presence_tests::probe_does_not_count_the_probing_process",
                ])
                .env(CHILD, "1")
                .status()
                .unwrap();
            assert!(status.success());
            return;
        }
        let image = exe
            .file_name()
            .and_then(|name| name.to_str())
            .expect("test executable name");
        let (_, pop) = probe_app_presence("nonexistent_mutex", image);
        assert_eq!(pop, observer_model::AppPopulation::Empty);
    }

    #[test]
    fn probe_nonexistent_image_population_is_empty() {
        let (_, pop) = probe_app_presence(
            "nonexistent_mutex",
            "definitely_not_a_real_process_name_12345.exe",
        );
        assert_eq!(pop, observer_model::AppPopulation::Empty);
    }
}

/// A session/power lifecycle notification the pump can deliver to the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemNotification {
    SessionLocked,
    SessionUnlocked,
    DisplayChanged,
    Suspending,
    /// Interactive wake (`PBT_APMRESUMESUSPEND`).
    Resumed,
    /// Automatic wake (`PBT_APMRESUMEAUTOMATIC`), sent on every wake from S3 or
    /// Modern Standby before (or without) user presence.
    ResumedAutomatic,
    /// Power source or battery status changed (`PBT_APMPOWERSTATUSCHANGE`).
    PowerStatusChanged,
    /// The owner pressed the configured global pause/resume hotkey. The shell maps
    /// this to a pause/resume toggle.
    HotkeyPressed,
    GlowPressed,
}

/// The ordinary pause shortcut and the independent private input shortcut.
#[cfg_attr(not(windows), allow(dead_code))]
const HOTKEY_ID: i32 = 1;
#[cfg(windows)]
const GLOW_ID: i32 = 2;

#[cfg(not(windows))]
/// The session/power notification pump.
#[derive(Debug, Default)]
pub struct NotificationPump;

#[cfg(not(windows))]
impl NotificationPump {
    pub fn new() -> Self {
        Self
    }

    /// Construct a pump bound to the owner's global hotkey. No-op off Windows.
    pub fn with_hotkey(
        _desired: std::sync::Arc<std::sync::Mutex<observer_hotkey::HotkeyConfig>>,
        _outcome: std::sync::Arc<std::sync::Mutex<observer_hotkey::HotkeyRegistration>>,
    ) -> Self {
        Self
    }

    pub fn is_degraded(&self) -> bool {
        false
    }

    /// Drain any pending notifications. Empty on non-Windows hosts.
    pub fn poll(&mut self) -> Vec<SystemNotification> {
        Vec::new()
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod notification_pump {
    use std::sync::{Arc, Mutex, OnceLock};

    use observer_hotkey::{HotkeyConfig, HotkeyRegistration};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{
        GetLastError, ERROR_CLASS_ALREADY_EXISTS, ERROR_HOTKEY_ALREADY_REGISTERED, HANDLE,
        HINSTANCE, HWND, LPARAM, LRESULT, WPARAM,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Power::{
        RegisterSuspendResumeNotification, UnregisterSuspendResumeNotification, HPOWERNOTIFY,
    };
    use windows::Win32::System::RemoteDesktop::{
        WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
    };
    use windows::Win32::System::Threading::{GetCurrentThreadId, INFINITE};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
        MOD_SHIFT, MOD_WIN,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, MsgWaitForMultipleObjectsEx,
        PeekMessageW, PostThreadMessageW, RegisterClassW, TranslateMessage,
        DEVICE_NOTIFY_WINDOW_HANDLE, MSG, MWMO_INPUTAVAILABLE, PBT_APMPOWERSTATUSCHANGE,
        PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, PBT_APMSUSPEND, PM_REMOVE, QS_ALLINPUT,
        WINDOW_STYLE, WM_APP, WM_DISPLAYCHANGE, WM_HOTKEY, WM_POWERBROADCAST, WM_WTSSESSION_CHANGE,
        WNDCLASSW, WS_EX_TOOLWINDOW, WTS_CONSOLE_CONNECT, WTS_CONSOLE_DISCONNECT,
        WTS_REMOTE_CONNECT, WTS_REMOTE_DISCONNECT, WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
    };

    use super::{SystemNotification, HOTKEY_ID};

    static QUEUE: OnceLock<Mutex<Vec<SystemNotification>>> = OnceLock::new();

    const PUMP_CLASS: &str = "SolstoneNotificationPump";

    struct WindowSetup {
        hwnd: HWND,
        degraded: bool,
        power_notify: Option<HPOWERNOTIFY>,
    }

    fn queue() -> &'static Mutex<Vec<SystemNotification>> {
        QUEUE.get_or_init(|| Mutex::new(Vec::new()))
    }

    fn module_instance() -> HINSTANCE {
        unsafe {
            let module = GetModuleHandleW(PCWSTR::null()).ok();
            module.map_or(HINSTANCE::default(), HINSTANCE::from)
        }
    }

    fn build_window(class: &[u16]) -> WindowSetup {
        let instance = module_instance();
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                PCWSTR(class.as_ptr()),
                PCWSTR(class.as_ptr()),
                WINDOW_STYLE::default(),
                0,
                0,
                0,
                0,
                HWND::default(),
                None,
                instance,
                None,
            )
            .unwrap_or_default()
        };
        let mut degraded = false;
        let mut power_notify = None;
        if hwnd.is_invalid() {
            tracing::error!(target: "pump", "CreateWindowExW failed; pump degraded");
            degraded = true;
        } else {
            if let Err(err) =
                unsafe { WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) }
            {
                tracing::error!(
                    target: "pump",
                    %err,
                    "WTSRegisterSessionNotification failed; lock/unlock will not arrive"
                );
                degraded = true;
            }
            // Modern Standby (S0ix) delivers WM_POWERBROADCAST suspend/resume
            // notices only to windows explicitly registered here. Failure is
            // logged without marking `degraded` so the lock-screen privacy gate
            // is unaffected.
            match unsafe {
                RegisterSuspendResumeNotification(HANDLE(hwnd.0), DEVICE_NOTIFY_WINDOW_HANDLE)
            } {
                Ok(handle) => power_notify = Some(handle),
                Err(err) => {
                    tracing::warn!(
                        target: "pump",
                        %err,
                        "RegisterSuspendResumeNotification failed; Modern Standby sleep/wake notices may not arrive"
                    );
                }
            }
        }
        WindowSetup {
            hwnd,
            degraded,
            power_notify,
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let notification = match msg {
            WM_WTSSESSION_CHANGE
                if matches!(
                    wparam.0 as u32,
                    WTS_SESSION_LOCK | WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT
                ) =>
            {
                Some(SystemNotification::SessionLocked)
            }
            WM_WTSSESSION_CHANGE
                if matches!(
                    wparam.0 as u32,
                    WTS_SESSION_UNLOCK | WTS_CONSOLE_CONNECT | WTS_REMOTE_CONNECT
                ) =>
            {
                Some(SystemNotification::SessionUnlocked)
            }
            WM_DISPLAYCHANGE => Some(SystemNotification::DisplayChanged),
            WM_POWERBROADCAST if wparam.0 == PBT_APMSUSPEND as usize => {
                Some(SystemNotification::Suspending)
            }
            WM_POWERBROADCAST if wparam.0 == PBT_APMRESUMEAUTOMATIC as usize => {
                Some(SystemNotification::ResumedAutomatic)
            }
            WM_POWERBROADCAST if wparam.0 == PBT_APMRESUMESUSPEND as usize => {
                Some(SystemNotification::Resumed)
            }
            WM_POWERBROADCAST if wparam.0 == PBT_APMPOWERSTATUSCHANGE as usize => {
                Some(SystemNotification::PowerStatusChanged)
            }
            // Our global hotkey fired. We register it against this window, so the
            // message lands here when the pump drains its thread's queue.
            WM_HOTKEY if wparam.0 == super::GLOW_ID as usize => {
                Some(SystemNotification::GlowPressed)
            }
            WM_HOTKEY if wparam.0 == HOTKEY_ID as usize => Some(SystemNotification::HotkeyPressed),
            _ => None,
        };
        if let Some(notification) = notification {
            queue().lock().unwrap().push(notification);
            return if msg == WM_POWERBROADCAST {
                LRESULT(1)
            } else {
                LRESULT(0)
            };
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    fn wide_z(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// Win32 modifier mask for a config (always with `MOD_NOREPEAT` so a held
    /// combo fires once, not repeatedly).
    fn modifiers_for(config: &HotkeyConfig) -> HOT_KEY_MODIFIERS {
        let mut mods = MOD_NOREPEAT;
        if config.ctrl {
            mods |= MOD_CONTROL;
        }
        if config.alt {
            mods |= MOD_ALT;
        }
        if config.shift {
            mods |= MOD_SHIFT;
        }
        if config.win {
            mods |= MOD_WIN;
        }
        mods
    }

    /// Attempt to register `config` as the global hotkey on `hwnd`. Maps the
    /// single-registrant failure (`ERROR_HOTKEY_ALREADY_REGISTERED`) to the honest
    /// [`HotkeyRegistration::ComboTaken`] rather than a silent no-op.
    fn register_combo(hwnd: HWND, id: i32, config: &HotkeyConfig) -> HotkeyRegistration {
        match unsafe { RegisterHotKey(hwnd, id, modifiers_for(config), config.vk) } {
            Ok(()) => HotkeyRegistration::Registered,
            Err(error) => {
                if error.code() == ERROR_HOTKEY_ALREADY_REGISTERED.to_hresult() {
                    HotkeyRegistration::ComboTaken
                } else {
                    eprintln!("hotkey: RegisterHotKey failed: {error}");
                    HotkeyRegistration::Failed
                }
            }
        }
    }

    /// Shared state for the optional global hotkey the pump manages: the owner's
    /// desired config (written by the shell over IPC) and the honest registration
    /// outcome the pump reports back (read by Settings).
    struct HotkeyBinding {
        desired: Arc<Mutex<HotkeyConfig>>,
        outcome: Arc<Mutex<HotkeyRegistration>>,
        /// The config we last attempted to register, so we only re-register on a
        /// real change instead of every poll.
        applied: Option<HotkeyConfig>,
        /// Whether a hotkey id is currently registered with the OS.
        registered: bool,
    }

    /// The session/power notification pump (and, optionally, the global hotkey).
    #[derive(Debug)]
    pub struct NotificationPump {
        hwnd: HWND,
        degraded: bool,
        power_notify: Option<HPOWERNOTIFY>,
        hotkey: Option<HotkeyBinding>,
        glow: Option<HotkeyBinding>,
        thread: u32,
    }

    /// Wakes a pump blocked in [`NotificationPump::wait`], from any thread, so
    /// it reconciles a changed hotkey at once.
    #[derive(Debug, Clone, Copy)]
    pub struct PumpWaker {
        thread: u32,
    }

    impl PumpWaker {
        pub fn wake(&self) {
            unsafe {
                let _ = PostThreadMessageW(self.thread, WM_APP, WPARAM(0), LPARAM(0));
            }
        }
    }

    impl std::fmt::Debug for HotkeyBinding {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("HotkeyBinding")
                .field("applied", &self.applied)
                .field("registered", &self.registered)
                .finish()
        }
    }

    impl Default for NotificationPump {
        fn default() -> Self {
            Self::new()
        }
    }

    impl NotificationPump {
        pub fn new() -> Self {
            let setup = Self::create_window();
            Self {
                hwnd: setup.hwnd,
                degraded: setup.degraded,
                power_notify: setup.power_notify,
                hotkey: None,
                glow: None,
                thread: unsafe { GetCurrentThreadId() },
            }
        }

        /// Construct a pump that also owns the owner's global pause/resume hotkey.
        /// The pump reconciles registration from `desired` on every [`poll`] (on
        /// its own thread, where `RegisterHotKey`/`WM_HOTKEY` must live) and writes
        /// the honest result into `outcome`.
        pub fn with_hotkey(
            desired: Arc<Mutex<HotkeyConfig>>,
            outcome: Arc<Mutex<HotkeyRegistration>>,
        ) -> Self {
            let setup = Self::create_window();
            Self {
                hwnd: setup.hwnd,
                degraded: setup.degraded,
                power_notify: setup.power_notify,
                glow: None,
                hotkey: Some(HotkeyBinding {
                    desired,
                    outcome,
                    applied: None,
                    registered: false,
                }),
                thread: unsafe { GetCurrentThreadId() },
            }
        }

        /// A waker for this pump's thread.
        pub fn waker(&self) -> PumpWaker {
            PumpWaker {
                thread: self.thread,
            }
        }

        /// Block until a message reaches this thread: a notification, a hotkey
        /// press, or a [`PumpWaker`]. [`poll`](Self::poll) then drains it.
        pub fn wait(&self) {
            unsafe {
                let _ =
                    MsgWaitForMultipleObjectsEx(None, INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
        }

        pub fn is_degraded(&self) -> bool {
            self.degraded
        }

        fn create_window() -> WindowSetup {
            let class = wide_z(PUMP_CLASS);
            unsafe {
                let instance = module_instance();
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(wnd_proc),
                    hInstance: instance,
                    lpszClassName: PCWSTR(class.as_ptr()),
                    ..Default::default()
                };
                let atom = RegisterClassW(&wc);
                let register_degraded = if atom == 0 {
                    let err = GetLastError();
                    if err == ERROR_CLASS_ALREADY_EXISTS {
                        tracing::debug!(target: "pump", "pump window class already registered");
                        false
                    } else {
                        tracing::error!(target: "pump", ?err, "RegisterClassW failed");
                        true
                    }
                } else {
                    false
                };
                let built = build_window(&class);
                WindowSetup {
                    hwnd: built.hwnd,
                    degraded: register_degraded || built.degraded,
                    power_notify: built.power_notify,
                }
            }
        }

        /// Reconcile the OS hotkey registration with the owner's desired config.
        /// Only acts when the desired config changed since the last poll; writes
        /// the honest outcome back so Settings can show it.
        pub fn set_glow_hotkey(
            &mut self,
            desired: Arc<Mutex<HotkeyConfig>>,
            outcome: Arc<Mutex<HotkeyRegistration>>,
        ) {
            self.glow = Some(HotkeyBinding {
                desired,
                outcome,
                applied: None,
                registered: false,
            });
        }

        fn reconcile_hotkey(hwnd: HWND, id: i32, slot: &mut Option<HotkeyBinding>) {
            let Some(binding) = slot.as_mut() else {
                return;
            };
            let desired = binding
                .desired
                .lock()
                .map(|c| *c)
                .unwrap_or_else(|_| HotkeyConfig::default());
            if binding.applied == Some(desired) {
                return;
            }
            // Drop any currently-registered combo before (re)registering.
            if binding.registered {
                unsafe {
                    let _ = UnregisterHotKey(hwnd, id);
                }
                binding.registered = false;
            }
            let outcome = if desired.is_armed() {
                let result = register_combo(hwnd, id, &desired);
                binding.registered = result == HotkeyRegistration::Registered;
                result
            } else {
                HotkeyRegistration::Inactive
            };
            binding.applied = Some(desired);
            if let Ok(mut out) = binding.outcome.lock() {
                *out = outcome;
            }
        }

        /// Drain any pending notifications. Every message on this thread is
        /// taken, the waker's thread message included, so a later
        /// [`wait`](Self::wait) blocks until something new arrives.
        pub fn poll(&mut self) -> Vec<SystemNotification> {
            Self::reconcile_hotkey(self.hwnd, HOTKEY_ID, &mut self.hotkey);
            Self::reconcile_hotkey(self.hwnd, super::GLOW_ID, &mut self.glow);
            unsafe {
                let mut message = MSG::default();
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
            let mut guard = queue().lock().unwrap();
            std::mem::take(&mut *guard)
        }
    }

    impl Drop for NotificationPump {
        fn drop(&mut self) {
            if let Some(handle) = self.power_notify.take() {
                unsafe {
                    let _ = UnregisterSuspendResumeNotification(handle);
                }
            }
            if self.glow.as_ref().is_some_and(|b| b.registered) {
                // SAFETY: same window and thread used for registration.
                unsafe {
                    let _ = UnregisterHotKey(self.hwnd, super::GLOW_ID);
                }
            }
            if let Some(binding) = &self.hotkey {
                if binding.registered {
                    unsafe {
                        let _ = UnregisterHotKey(self.hwnd, HOTKEY_ID);
                    }
                }
            }
        }
    }

    #[cfg(all(test, windows))]
    mod tests {
        use super::*;
        use windows::Win32::UI::WindowsAndMessaging::{GetParent, IsWindowVisible, SendMessageW};

        // Serialize tests that inspect the process-global notification `QUEUE`.
        static QUEUE_TEST_LOCK: Mutex<()> = Mutex::new(());

        #[test]
        fn pump_window_is_hidden_top_level() {
            let _serial = QUEUE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let pump = NotificationPump::new();

            assert!(!pump.hwnd.is_invalid());
            assert!(unsafe { GetParent(pump.hwnd) }
                .unwrap_or_default()
                .is_invalid());
            assert!(!unsafe { IsWindowVisible(pump.hwnd).as_bool() });
            assert!(!pump.is_degraded());
            assert!(pump.power_notify.is_some());
        }

        #[test]
        fn build_window_degrades_on_unregistered_class() {
            let _serial = QUEUE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let setup = build_window(&wide_z("SolstonePumpNeverRegisteredXYZ"));
            assert!(setup.degraded);
            assert!(setup.power_notify.is_none());

            let mut pump = NotificationPump {
                hwnd: setup.hwnd,
                degraded: setup.degraded,
                power_notify: setup.power_notify,
                hotkey: None,
                glow: None,
                thread: unsafe { GetCurrentThreadId() },
            };
            assert!(pump.is_degraded());
            assert!(pump.poll().is_empty());
        }

        #[test]
        fn pump_registers_suspend_resume_and_delivers_power_broadcasts() {
            let _serial = QUEUE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let mut pump = NotificationPump::new();
            assert!(pump.power_notify.is_some());
            // Drain anything queued before this test started.
            let _ = pump.poll();

            let r_suspend = unsafe {
                SendMessageW(
                    pump.hwnd,
                    WM_POWERBROADCAST,
                    WPARAM(PBT_APMSUSPEND as usize),
                    LPARAM(0),
                )
            };
            let r_auto = unsafe {
                SendMessageW(
                    pump.hwnd,
                    WM_POWERBROADCAST,
                    WPARAM(PBT_APMRESUMEAUTOMATIC as usize),
                    LPARAM(0),
                )
            };
            let r_interactive = unsafe {
                SendMessageW(
                    pump.hwnd,
                    WM_POWERBROADCAST,
                    WPARAM(PBT_APMRESUMESUSPEND as usize),
                    LPARAM(0),
                )
            };
            assert_eq!(r_suspend, LRESULT(1));
            assert_eq!(r_auto, LRESULT(1));
            assert_eq!(r_interactive, LRESULT(1));

            assert_eq!(
                pump.poll(),
                vec![
                    SystemNotification::Suspending,
                    SystemNotification::ResumedAutomatic,
                    SystemNotification::Resumed,
                ]
            );
        }

        #[test]
        fn a_drained_pump_sleeps_until_it_is_woken() {
            let _serial = QUEUE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let mut pump = NotificationPump::new();
            let waker = pump.waker();
            pump.poll();
            let started = std::time::Instant::now();
            let wake = std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(600));
                waker.wake();
            });
            pump.wait();
            let slept = started.elapsed();
            wake.join().unwrap();
            assert!(
                slept >= std::time::Duration::from_millis(500),
                "the pump woke after {slept:?} with nothing to do"
            );
            assert!(pump.poll().is_empty());

            // The waker's message is drained, so the next wait sleeps again.
            let waker = pump.waker();
            let started = std::time::Instant::now();
            let wake = std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(600));
                waker.wake();
            });
            pump.wait();
            assert!(started.elapsed() >= std::time::Duration::from_millis(500));
            wake.join().unwrap();
        }
    }
}

#[cfg(windows)]
pub use notification_pump::{NotificationPump, PumpWaker};

const FLUSH_INTERVAL: Duration = Duration::from_secs(1);
/// 512 KiB accommodates >1 s of 48 kHz stereo f32 PCM (384 KB/s) per source so
/// steady-state chunks flush cleanly on the 1 s `FLUSH_INTERVAL` cadence.
const AUDIO_PCM_BUF_CAPACITY: usize = 512 * 1024;
const AUDIO_TIMELINE_BUF_CAPACITY: usize = 8 * 1024;

#[derive(Debug)]
struct SegmentHandle {
    file: io::BufWriter<File>,
    /// The open timeline, kept for the segment's chunks. Flushed and dropped
    /// before a reconcile, which replaces the file.
    timeline: Option<io::BufWriter<File>>,
    last_flush: Option<Instant>,
    timeline_valid: bool,
}

/// First write flushes immediately so recovery's file-length check promptly sees
/// durable data; after that, flush no more than about once per second per source.
fn flush_due(elapsed_since_last: Option<Duration>) -> bool {
    match elapsed_since_last {
        None => true,
        Some(duration) => duration >= FLUSH_INTERVAL,
    }
}

fn intake_from_spans(boundary_epoch_secs: u64, spans: &[(u64, u64)]) -> Option<i64> {
    let end = spans.iter().map(|(_, end)| *end).max()?;
    (end > 0).then_some((boundary_epoch_secs as i64).saturating_add((end / 1_000_000) as i64))
}

fn timeline_spans_for(dir: &Path, source: SourceKind) -> io::Result<Vec<(u64, u64)>> {
    let timeline_path = dir.join(source_timeline_file_name(source));
    let bytes = match fs::read(&timeline_path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err),
    };
    let fmt_path = dir.join(source_fmt_file_name(source));
    let rate = match fs::read(&fmt_path) {
        Ok(fmt_bytes) => serde_json::from_slice::<AudioFormat>(&fmt_bytes)
            .ok()
            .map(|format| {
                source_counters::pcm_byte_rate(
                    format.sample_rate_hz,
                    format.channels,
                    format.bits_per_sample,
                )
            })
            .unwrap_or(0),
        Err(err) if err.kind() == io::ErrorKind::NotFound => 0,
        Err(err) => return Err(err),
    };
    Ok(source_counters::spans_from_timeline(
        &String::from_utf8_lossy(&bytes),
        rate,
    ))
}

/// `Ok(None)` when both timelines fail to read. An absent file adds nothing,
/// and a zero byte rate adds nothing from that source alone.
fn audio_timeline_spans(dir: &Path) -> io::Result<Option<Vec<(u64, u64)>>> {
    let mut spans = Vec::new();
    let mut unreadable = 0u8;
    for source in [SourceKind::Mic, SourceKind::SystemAudio] {
        match timeline_spans_for(dir, source) {
            Ok(part) => spans.extend(part),
            Err(_) => unreadable += 1,
        }
    }
    if unreadable == 2 {
        return Ok(None);
    }
    if unreadable > 0 {
        return Err(io::Error::other("audio timeline unreadable"));
    }
    Ok(Some(spans))
}

fn seal_audio_counters(
    counters: Option<&source_counters::SharedCounters>,
    key: SegmentKey,
    dir: &Path,
    seal: bool,
) -> io::Result<()> {
    let Some(counters) = counters else {
        return Ok(());
    };
    if !dir.is_dir() {
        return Ok(());
    }
    match audio_timeline_spans(dir)? {
        None => {
            if seal {
                Err(io::Error::other("audio timelines unreadable"))
            } else {
                Ok(())
            }
        }
        Some(spans) => {
            let intake = intake_from_spans(key.boundary_epoch_secs, &spans);
            if counters.seal_audio(key.index, Some(&spans), intake, seal) {
                Ok(())
            } else {
                Err(io::Error::other("source counters did not save"))
            }
        }
    }
}

/// Drop the counter records of sealed segments whose folder is no longer
/// `.incomplete`: neither recovery nor the writer reaches those again. The
/// segment being sealed keeps its record, because a restart inside its window
/// opens the same segment again and that audio must not count twice. The seal
/// that follows writes the result.
fn forget_sealed(
    counters: Option<&source_counters::SharedCounters>,
    root: &Path,
    sealing: SegmentKey,
) {
    if let Some(counters) = counters {
        counters.forget_sealed(|index| {
            index == sealing.index || root.join(format!("{index}.incomplete")).exists()
        });
    }
}

/// Real `%LocalAppData%`-backed segment filesystem.
pub struct LocalSegmentFs {
    root: PathBuf,
    handles: BTreeMap<(SegmentKey, SourceKind), SegmentHandle>,
    counters: Option<source_counters::SharedCounters>,
    on_sealed: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
    #[cfg(test)]
    pub fail_set_len: bool,
}

impl std::fmt::Debug for LocalSegmentFs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalSegmentFs")
            .field("root", &self.root)
            .field("handles", &self.handles)
            .field("counters", &self.counters)
            .field("has_on_sealed", &self.on_sealed.is_some())
            .finish()
    }
}

impl LocalSegmentFs {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            handles: BTreeMap::new(),
            counters: None,
            on_sealed: None,
            #[cfg(test)]
            fail_set_len: false,
        }
    }

    pub fn set_counters(&mut self, counters: source_counters::SharedCounters) {
        self.counters = Some(counters);
    }

    /// Register a callback invoked once whenever `finalize` seals or merges a
    /// segment directory cleanly (`Ok(())`). Never invoked on `Err`.
    pub fn set_on_sealed(&mut self, hook: std::sync::Arc<dyn Fn() + Send + Sync>) {
        self.on_sealed = Some(hook);
    }
}

impl Default for LocalSegmentFs {
    fn default() -> Self {
        Self::new(segments_dir())
    }
}

// A predecessor has PCM without a timeline; a crash can also leave a PCM
// suffix after its last timing row. Account for that prefix before appending a
// new timed row, or the decoder would associate the new offset with old bytes.
fn reconcile_audio_timeline(dir: &Path, source: SourceKind, pcm_len: u64) -> io::Result<()> {
    let timeline_path = dir.join(source_timeline_file_name(source));
    let bytes = match fs::read(&timeline_path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error),
    };
    let mut covered = 0u64;
    let entries: Vec<_> = observer_audio::parse_timeline(&bytes)
        .into_iter()
        .filter_map(|(start, len)| {
            let keep = (len as u64).min(pcm_len.saturating_sub(covered));
            covered += keep;
            (keep > 0).then_some((start, keep))
        })
        .collect();
    let mut normalized = Vec::new();
    for (start, len) in &entries {
        writeln!(normalized, "{start} {len}")?;
    }
    if covered == pcm_len && normalized == bytes {
        return Ok(());
    }
    let format: AudioFormat =
        serde_json::from_slice(&fs::read(dir.join(source_fmt_file_name(source)))?)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let byte_rate = u64::from(format.sample_rate_hz)
        .saturating_mul(u64::from(format.channels))
        .saturating_mul(u64::from(format.bits_per_sample / 8));
    if byte_rate == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid audio format",
        ));
    }
    let end_us = entries.iter().fold(0u64, |end, (start, len)| {
        end.max(*start)
            .saturating_add((*len).saturating_mul(1_000_000) / byte_rate)
    });
    if covered < pcm_len {
        writeln!(normalized, "{end_us} {}", pcm_len - covered)?;
    }
    let temporary = timeline_path.with_extension("timeline.tmp");
    let mut file = File::create(&temporary)?;
    file.write_all(&normalized)?;
    file.sync_all()?;
    drop(file);
    fs::rename(temporary, timeline_path)
}

impl SegmentFs for LocalSegmentFs {
    type Error = io::Error;

    fn existing_incomplete(&mut self, key: SegmentKey) -> Result<Option<String>, Self::Error> {
        let dir = incomplete_dir(&self.root, key);
        match fs::metadata(&dir) {
            Ok(meta) if meta.is_dir() => absolute_string(&dir).map(Some),
            Ok(_) => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "incomplete segment is not a directory",
            )),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn open_incomplete(&mut self, key: SegmentKey) -> Result<String, Self::Error> {
        fs::create_dir_all(&self.root)?;
        let dir = incomplete_dir(&self.root, key);
        fs::create_dir_all(&dir)?;
        absolute_string(&dir)
    }

    fn has_sealable_media(&self, key: SegmentKey) -> bool {
        self.handles.keys().any(|(k, _)| *k == key)
            || has_sealable_media(&incomplete_dir(&self.root, key)).unwrap_or(true)
    }

    fn write_chunk(&mut self, key: SegmentKey, chunk: &CaptureChunk) -> Result<(), Self::Error> {
        if chunk.source == SourceKind::Screen || chunk.source == SourceKind::DesktopActivity {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "screen frames are encoded through ScreenEncoder and desktop activity uses append_activity",
            ));
        }
        let dir = incomplete_dir(&self.root, key);
        let handle_key = (key, chunk.source);
        if let std::collections::btree_map::Entry::Vacant(entry) = self.handles.entry(handle_key) {
            fs::create_dir_all(&dir)?;
            prepare_audio_append(&dir)?;
            if let Some(format) = chunk.format {
                let sidecar_path = dir.join(source_fmt_file_name(chunk.source));
                if !sidecar_path.exists() {
                    let mut sidecar = File::create(sidecar_path)?;
                    serde_json::to_writer(&mut sidecar, &format)
                        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
                    sidecar.sync_all()?;
                }
            }
            let path = dir.join(source_file_name(chunk.source));
            let file = OpenOptions::new().create(true).append(true).open(path)?;
            entry.insert(SegmentHandle {
                file: io::BufWriter::with_capacity(AUDIO_PCM_BUF_CAPACITY, file),
                timeline: None,
                last_flush: None,
                timeline_valid: false,
            });
        }
        let handle = self.handles.get_mut(&handle_key).expect("handle inserted");
        if chunk.at_us.is_some() && !handle.timeline_valid {
            // Flush both buffered writers before dropping the timeline handle
            // and reading file metadata so buffered PCM bytes and timed rows
            // survive reconciliation and no open handle blocks rename on Windows.
            handle.file.flush()?;
            if let Some(timeline) = handle.timeline.as_mut() {
                timeline.flush()?;
            }
            handle.timeline = None;
            reconcile_audio_timeline(&dir, chunk.source, handle.file.get_ref().metadata()?.len())?;
        }
        handle.timeline_valid = false;
        handle.file.write_all(&chunk.data)?;
        if let Some(us) = chunk.at_us {
            let timeline = match &mut handle.timeline {
                Some(timeline) => timeline,
                None => {
                    let file = OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(dir.join(source_timeline_file_name(chunk.source)))?;
                    handle.timeline.insert(io::BufWriter::with_capacity(
                        AUDIO_TIMELINE_BUF_CAPACITY,
                        file,
                    ))
                }
            };
            writeln!(timeline, "{us} {}", chunk.data.len())?;
            handle.timeline_valid = true;
        }
        // Commit durability on a ~1s per-handle cadence, not per chunk. Audio
        // flows here at the 100ms WASAPI pull cadence from two sources, so
        // per-chunk writes were ~200-400 syscalls/sec. The first chunk flushes
        // and syncs immediately so recovery's file-length check sees nonzero
        // promptly; steady state flushes+syncs both PCM and timeline ~1/sec per
        // source, capping crash exposure to <=~1s of audio per source.
        // finalize flushes+syncs every handle at seal.
        let elapsed = handle
            .last_flush
            .map(|last_flush| Instant::now().duration_since(last_flush));
        if flush_due(elapsed) {
            handle.file.flush()?;
            handle.file.get_ref().sync_all()?;
            if let Some(timeline) = handle.timeline.as_mut() {
                timeline.flush()?;
                timeline.get_ref().sync_all()?;
            }
            handle.last_flush = Some(Instant::now());
        }
        Ok(())
    }

    fn append_activity(
        &mut self,
        key: SegmentKey,
        file_name: &str,
        line: &str,
        committed_len: u64,
    ) -> Result<(), Self::Error> {
        let inc_dir = incomplete_dir(&self.root, key);
        let sealed_dir = self.root.join(key.index.to_string());
        if !inc_dir.exists() && sealed_dir.exists() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "sealed activity artifacts are immutable",
            ));
        }
        fs::create_dir_all(&inc_dir)?;
        let dir = inc_dir;
        let path = dir.join(file_name);
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&path)?;
        let current_len = file.metadata()?.len();
        if current_len < committed_len {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "activity file is shorter than its committed offset",
            ));
        }
        if current_len > committed_len {
            #[cfg(test)]
            if self.fail_set_len {
                return Err(io::Error::other("simulated set_len failure"));
            }
            file.set_len(committed_len)?;
            file.sync_data()?;
        }
        file.seek(SeekFrom::Start(committed_len))?;
        if let Err(err) = file.write_all(line.as_bytes()) {
            file.set_len(committed_len)?;
            file.sync_data()?;
            return Err(err);
        }
        if let Err(err) = file.sync_data() {
            file.set_len(committed_len)?;
            file.sync_data()?;
            return Err(err);
        }
        Ok(())
    }

    fn finalize(
        &mut self,
        key: SegmentKey,
        video_end_secs: Option<f64>,
    ) -> Result<(), Self::Error> {
        let to_drop: Vec<_> = self
            .handles
            .keys()
            .copied()
            .filter(|(handle_key, _)| *handle_key == key)
            .collect();
        // Flush and sync every matching handle in place before removing any
        // entry from self.handles so an I/O failure never loses the handle or
        // lets BufWriter::drop swallow the error.
        for &handle_key in &to_drop {
            if let Some(handle) = self.handles.get_mut(&handle_key) {
                handle.file.flush()?;
                handle.file.get_ref().sync_all()?;
                if let Some(timeline) = handle.timeline.as_mut() {
                    timeline.flush()?;
                    timeline.get_ref().sync_all()?;
                }
            }
        }
        for handle_key in to_drop {
            self.handles.remove(&handle_key);
        }
        let dir = incomplete_dir(&self.root, key);
        remove_partial_media(&dir)?;
        forget_sealed(self.counters.as_ref(), &self.root, key);
        seal_audio_counters(self.counters.as_ref(), key, &dir, true)?;
        seal_audio_flac(&dir)?;
        persist_seal_len(&dir, video_end_secs, DEFAULT_SEGMENT_SECS)?;
        seal_or_merge(&dir, &sealed_dir(&self.root, key), DEFAULT_SEGMENT_SECS)?;
        if let Some(on_sealed) = &self.on_sealed {
            on_sealed();
        }
        Ok(())
    }
}

/// Real `%LocalAppData%`-backed recovery filesystem (`observer-recovery` seam).
#[derive(Debug)]
pub struct LocalRecoveryFs {
    root: PathBuf,
    period_secs: u64,
    counters: Option<source_counters::SharedCounters>,
}

impl LocalRecoveryFs {
    pub fn new(root: PathBuf, period_secs: u64) -> Self {
        Self {
            root,
            period_secs,
            counters: None,
        }
    }

    pub fn set_counters(&mut self, counters: source_counters::SharedCounters) {
        self.counters = Some(counters);
    }
}

impl Default for LocalRecoveryFs {
    fn default() -> Self {
        Self::new(segments_dir(), DEFAULT_SEGMENT_SECS)
    }
}

impl RecoveryFs for LocalRecoveryFs {
    type Error = io::Error;

    fn scan_incomplete(&mut self) -> Result<Vec<StaleSegment>, Self::Error> {
        if !self.root.exists() {
            return Ok(Vec::new());
        }

        // Boundary-based staleness. The single-instance named mutex is acquired
        // at boot, before the engine and its capture sources start (a second
        // launch exits immediately), so recovery is guaranteed no concurrent
        // writer — there is no live writer to race. That removes the need for
        // the old age/mtime heuristic, which could delay sealing a genuinely
        // orphaned segment by up to one segment-plus-margin window. The only
        // directory recovery must leave untouched is the one whose aligned
        // window contains *now*: the engine re-opens and *continues* it on
        // restart. Every other `.incomplete` (a past window the prior run was
        // sealing when it crashed — including one it had only just crossed into
        // — or an anomalous future window from a backward clock step) is a real
        // orphan and is swept on the spot.
        let now_epoch_secs = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs())
            .unwrap_or(0);
        let mut stale = Vec::new();
        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let Some(index_text) = name.strip_suffix(".incomplete") else {
                continue;
            };
            let Ok(index) = index_text.parse::<u64>() else {
                continue;
            };
            let key = SegmentKey {
                boundary_epoch_secs: index * self.period_secs,
                index,
            };
            if let Err(error) = seal_audio_counters(self.counters.as_ref(), key, &path, false) {
                tracing::warn!(target: "storage", %error, "audio counter reconcile skipped");
            }
            if is_live_segment(key, now_epoch_secs, self.period_secs) {
                continue;
            }
            stale.push(StaleSegment {
                key,
                path: absolute_string(&path)?,
                has_usable_data: has_sealable_media(&path)?,
            });
        }
        stale.sort_by_key(|seg| seg.key);
        Ok(stale)
    }

    fn finalize(&mut self, seg: &StaleSegment) -> Result<(), Self::Error> {
        // Never abandon usable captured data: a truncated PCM is still usable,
        // a moov-less mp4 is not. Drop dead screen partials before sealing the
        // remaining final media files.
        let dir = Path::new(&seg.path);
        remove_partial_media(dir)?;
        forget_sealed(self.counters.as_ref(), &self.root, seg.key);
        seal_audio_counters(self.counters.as_ref(), seg.key, dir, true)?;
        seal_audio_flac(dir)?;
        persist_seal_len(dir, None, self.period_secs)?;
        seal_or_merge(dir, &sealed_dir(&self.root, seg.key), self.period_secs)
    }

    fn quarantine(&mut self, seg: &StaleSegment) -> Result<(), Self::Error> {
        if let Some(counters) = &self.counters {
            if !counters.quarantine(seg.key.index) {
                return Err(io::Error::other("source counters did not save"));
            }
        }
        let quarantine = self.root.join("quarantine");
        fs::create_dir_all(&quarantine)?;
        let preferred = format!("{}.incomplete", seg.key.index);
        let target = next_quarantine_path(&quarantine, &preferred);
        fs::rename(&seg.path, target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use observer_segment::segment_for;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    fn temp_root(name: &str) -> PathBuf {
        let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "solstone-platform-win-{name}-{}-{id}",
            std::process::id()
        ))
    }

    fn key(index: u64) -> SegmentKey {
        SegmentKey {
            boundary_epoch_secs: index * DEFAULT_SEGMENT_SECS,
            index,
        }
    }

    #[test]
    fn a_timeline_is_counted_once_when_the_segment_is_sealed() {
        let root = temp_root("timeline-counter");
        let counters_dir = root.join("counters");
        fs::create_dir_all(&counters_dir).unwrap();
        let counters = source_counters::SharedCounters::open(&counters_dir, "2026-11-09").unwrap();
        let key = key(10);
        let dir = root.join(format!("{}.incomplete", key.index));
        fs::create_dir_all(&dir).unwrap();
        let rate = 16_000u32 * 2;
        fs::write(
            dir.join("mic.fmt.json"),
            serde_json::to_vec(&AudioFormat {
                sample_rate_hz: 16_000,
                channels: 1,
                bits_per_sample: 16,
                is_float: false,
            })
            .unwrap(),
        )
        .unwrap();
        fs::write(dir.join("mic.timeline"), format!("0 {rate}\n")).unwrap();
        fs::write(dir.join("mic.pcm"), vec![0u8; rate as usize]).unwrap();

        let mut recovery = LocalRecoveryFs::new(root.clone(), DEFAULT_SEGMENT_SECS);
        recovery.set_counters(counters.clone());
        let stale = recovery.scan_incomplete().unwrap();
        assert_eq!(counters.audio_seconds(), 1);
        let seg = stale.iter().find(|seg| seg.key.index == key.index).unwrap();
        recovery.finalize(seg).unwrap();
        assert_eq!(counters.audio_seconds(), 1);
        let segments = |dir: &Path| {
            let value: serde_json::Value =
                serde_json::from_slice(&fs::read(dir.join("counters.json")).unwrap()).unwrap();
            value["segments"]
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(segments(&counters_dir), vec!["10".to_string()]);

        // The next seal drops the record of the one whose folder is sealed.
        let mut segment_fs = LocalSegmentFs::new(root.clone());
        segment_fs.set_counters(counters.clone());
        let next = SegmentKey {
            boundary_epoch_secs: 11 * DEFAULT_SEGMENT_SECS,
            index: 11,
        };
        segment_fs.open_incomplete(next).unwrap();
        segment_fs.finalize(next, None).unwrap();
        assert_eq!(segments(&counters_dir), vec!["11".to_string()]);
        assert_eq!(counters.audio_seconds(), 1);
        let again = source_counters::SharedCounters::open(&counters_dir, "2026-11-10").unwrap();
        assert_eq!(again.audio_seconds(), 1);
        assert_eq!(again.audio_seconds(), counters.audio_seconds());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn flush_due_flushes_first_chunk_and_at_interval() {
        assert!(flush_due(None));
        assert!(!flush_due(Some(FLUSH_INTERVAL - Duration::from_millis(1))));
        assert!(flush_due(Some(FLUSH_INTERVAL)));
    }

    fn chunk(source: SourceKind, data: &[u8]) -> CaptureChunk {
        CaptureChunk {
            source,
            seq: 0,
            data: data.to_vec(),
            format: None,
            at_us: None,
        }
    }

    fn audio_format() -> AudioFormat {
        AudioFormat {
            sample_rate_hz: 16_000,
            channels: 1,
            bits_per_sample: 16,
            is_float: false,
        }
    }

    fn pcm_i16(samples: &[i16]) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(samples.len() * 2);
        for sample in samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        bytes
    }

    fn audio_chunk(source: SourceKind, samples: &[i16]) -> CaptureChunk {
        CaptureChunk {
            source,
            seq: 0,
            data: pcm_i16(samples),
            format: Some(audio_format()),
            at_us: None,
        }
    }

    fn write_audio_file(dir: &Path, source: SourceKind, samples: &[i16]) {
        fs::write(dir.join(source_file_name(source)), pcm_i16(samples)).unwrap();
        fs::write(
            dir.join(source_fmt_file_name(source)),
            serde_json::to_vec(&audio_format()).unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn startup_defers_an_unreadable_only_track_instead_of_quarantining() {
        let root = temp_root("blocked-sole-track");
        let k = key(7);
        let dir = incomplete_dir(&root, k);
        fs::create_dir_all(&dir).unwrap();
        write_audio_file(&dir, SourceKind::Mic, &[123; 16000]);
        let blocked = dir.join("mic.pcm");
        let saved = root.join("saved");
        fs::rename(&blocked, &saved).unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("mic.pcm", &blocked).unwrap();
            assert_ne!(
                fs::metadata(&blocked).unwrap_err().kind(),
                io::ErrorKind::NotFound
            );
        }
        #[cfg(not(unix))]
        fs::create_dir(&blocked).unwrap();
        let mut recovery = LocalRecoveryFs::new(root.clone(), DEFAULT_SEGMENT_SECS);
        assert_eq!(
            observer_recovery::recover_all(&mut recovery).unwrap(),
            [observer_recovery::RecoveryOutcome::Deferred(k)]
        );
        assert!(!root.join("quarantine").exists());
        #[cfg(unix)]
        fs::remove_file(&blocked).unwrap();
        #[cfg(not(unix))]
        fs::remove_dir(&blocked).unwrap();
        fs::rename(saved, blocked).unwrap();
        LocalSegmentFs::new(root.clone()).finalize(k, None).unwrap();
        assert_eq!(len_sidecar(&root, k.index), "1");
        assert!(sealed_dir(&root, k).join(AUDIO_FILE_NAME).is_file());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unreadable_input_defers_the_pair_before_any_retirement() {
        let root = temp_root("blocked-track");
        let k = key(7);
        let dir = incomplete_dir(&root, k);
        fs::create_dir_all(&dir).unwrap();
        write_audio_file(&dir, SourceKind::Mic, &[100; 16000]);
        write_audio_file(&dir, SourceKind::SystemAudio, &[200; 16000]);
        let blocked = dir.join("system-audio.pcm");
        let saved = root.join("saved");
        fs::rename(&blocked, &saved).unwrap();
        fs::create_dir(&blocked).unwrap();
        let mut writer = LocalSegmentFs::new(root.clone());
        assert!(writer.finalize(k, None).is_err());
        assert!(dir.join("mic.pcm").exists());
        assert!(!dir.join(MIX_COMPLETE).exists());
        fs::remove_dir(&blocked).unwrap();
        fs::rename(saved, blocked).unwrap();
        writer.finalize(k, None).unwrap();
        assert_eq!(
            audio_sources(&sealed_dir(&root, k).join(AUDIO_SOURCES_FILE_NAME)).unwrap(),
            ["microphone", "computer"]
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn legacy_interrupted_mix_keeps_both_tracks_on_recovery() {
        let root = temp_root("mix");
        let k = key(11);
        let dir = incomplete_dir(&root, k);
        fs::create_dir_all(&dir).unwrap();
        let sys = vec![115i16; 16000];
        let mic = vec![1821i16; 32000];
        write_audio_file(&dir, SourceKind::SystemAudio, &sys);
        write_audio_file(&dir, SourceKind::Mic, &mic);
        seal_audio_flac(&dir).unwrap();
        let before = fs::read(dir.join(AUDIO_FILE_NAME)).unwrap();
        // Recreate the bytes at interruption after the first raw source is removed.
        write_audio_file(&dir, SourceKind::SystemAudio, &sys);
        let mut recovery = LocalRecoveryFs::new(root.clone(), DEFAULT_SEGMENT_SECS);
        let stale = recovery.scan_incomplete().unwrap();
        recovery.finalize(&stale[0]).unwrap();
        let sealed = sealed_dir(&root, k);
        let after = fs::read(sealed.join(AUDIO_FILE_NAME)).unwrap();
        assert_eq!(
            audio_sources(&sealed.join(AUDIO_SOURCES_FILE_NAME)).unwrap(),
            ["microphone", "computer"]
        );
        assert_eq!(len_sidecar(&root, 11), "2");
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(before, after);
    }

    #[test]
    fn retry_and_reopen_at_each_mix_cleanup_step_keep_the_full_window() {
        let mic = vec![1800i16; 32000];
        let sys = vec![115i16; 16000];
        let fresh = vec![500i16; 16000];
        let k = key(11);
        for step in 0..=6 {
            let root = temp_root("mix-reopen");
            let dir = incomplete_dir(&root, k);
            fs::create_dir_all(&dir).unwrap();
            let counts = root.join("counts");
            fs::create_dir_all(&counts).unwrap();
            let counters = source_counters::SharedCounters::open(&counts, "2026-12-22").unwrap();
            write_audio_file(&dir, SourceKind::Mic, &mic);
            write_audio_file(&dir, SourceKind::SystemAudio, &sys);
            fs::write(dir.join("mic.timeline"), b"0 64000\n").unwrap();
            fs::write(dir.join("system-audio.timeline"), b"0 32000\n").unwrap();
            seal_audio_counters(Some(&counters), k, &dir, true).unwrap();
            assert_eq!(counters.audio_seconds(), 2);
            let before = observer_audio::combine_to_flac(
                Some((&pcm_i16(&mic), audio_format())),
                Some((&pcm_i16(&sys), audio_format())),
            )
            .unwrap()
            .unwrap();
            fs::write(dir.join(AUDIO_FILE_NAME), &before).unwrap();
            fs::write(
                dir.join(AUDIO_SOURCES_FILE_NAME),
                br#"["microphone","computer"]"#,
            )
            .unwrap();
            // Also exercise an older writer with no cleanup marker.
            if step != 1 {
                fs::write(dir.join(MIX_COMPLETE), b"").unwrap();
            }
            for name in [
                "mic.pcm",
                "mic.fmt.json",
                "mic.timeline",
                "system-audio.pcm",
                "system-audio.fmt.json",
                "system-audio.timeline",
            ]
            .into_iter()
            .take(step)
            {
                fs::remove_file(dir.join(name)).unwrap();
            }
            let mut writer = LocalSegmentFs::new(root.clone());
            writer.set_counters(counters.clone());
            if step % 2 == 0 {
                writer.finalize(k, None).unwrap();
                assert_eq!(
                    fs::read(sealed_dir(&root, k).join(AUDIO_FILE_NAME)).unwrap(),
                    before
                );
                assert_eq!(counters.audio_seconds(), 2);
            } else {
                writer.existing_incomplete(k).unwrap().unwrap();
                writer.open_incomplete(k).unwrap();
                let mut chunk = audio_chunk(SourceKind::Mic, &fresh);
                chunk.at_us = Some(3_000_000);
                writer.write_chunk(k, &chunk).unwrap();
                // Block completion before raw retirement, then recover.
                fs::remove_file(dir.join(AUDIO_SOURCES_FILE_NAME)).unwrap();
                fs::create_dir(dir.join(AUDIO_SOURCES_FILE_NAME)).unwrap();
                assert!(writer.finalize(k, None).is_err());
                fs::remove_dir(dir.join(AUDIO_SOURCES_FILE_NAME)).unwrap();
                let mut recovery = LocalRecoveryFs::new(root.clone(), DEFAULT_SEGMENT_SECS);
                recovery.set_counters(counters.clone());
                let stale = recovery.scan_incomplete().unwrap();
                recovery.finalize(&stale[0]).unwrap();
                let sealed = sealed_dir(&root, k);
                let mut all = mic.clone();
                all.resize(48000, 0);
                all.extend_from_slice(&fresh);
                let expected = observer_audio::combine_to_flac(
                    Some((&pcm_i16(&all), audio_format())),
                    Some((&pcm_i16(&sys), audio_format())),
                )
                .unwrap()
                .unwrap();
                assert_eq!(fs::read(sealed.join(AUDIO_FILE_NAME)).unwrap(), expected);
                assert_eq!(len_sidecar(&root, 11), "4");
                assert_eq!(counters.audio_seconds(), 3);
                assert_eq!(
                    audio_sources(&sealed.join(AUDIO_SOURCES_FILE_NAME)).unwrap(),
                    ["microphone", "computer"]
                );
                for name in [PRIOR_SOURCES, PRIOR_AUDIO, MIX_COMPLETE] {
                    assert!(!sealed.join(name).exists());
                }
            }
            fs::remove_dir_all(root).unwrap();
        }
    }

    fn len_sidecar(root: &Path, index: u64) -> String {
        fs::read_to_string(root.join(format!("{index}/{LEN_FILE_NAME}"))).unwrap()
    }

    #[test]
    fn data_root_is_under_solstone() {
        assert!(local_data_root().ends_with("Solstone") || local_data_root().ends_with("solstone"));
    }

    #[test]
    fn single_instance_acquires_on_host() {
        assert_eq!(acquire_single_instance("test"), InstanceLock::Acquired);
    }

    #[test]
    fn segment_lifecycle_writes_audio_source_files_and_finalizes() {
        let root = temp_root("segment");
        let _ = fs::remove_dir_all(&root);
        let mut fs_impl = LocalSegmentFs::new(root.clone());
        let key = key(7);

        let path = fs_impl.open_incomplete(key).unwrap();
        assert!(PathBuf::from(path).ends_with("7.incomplete"));
        assert!(root.join("7.incomplete").is_dir());

        fs_impl
            .write_chunk(key, &audio_chunk(SourceKind::SystemAudio, &[1000; 16]))
            .unwrap();
        fs_impl
            .write_chunk(key, &audio_chunk(SourceKind::Mic, &[2000; 16]))
            .unwrap();
        fs_impl.finalize(key, None).unwrap();

        assert!(!root.join("7.incomplete").exists());
        assert!(root.join(format!("7/{AUDIO_FILE_NAME}")).is_file());
        assert!(!root.join("7/system-audio.pcm").exists());
        assert!(!root.join("7/mic.pcm").exists());
        assert!(!root.join("7/system-audio.fmt.json").exists());
        assert!(!root.join("7/mic.fmt.json").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn timed_audio_seal_matches_sidecar_placement() {
        let root = temp_root("timed-seal");
        let _ = fs::remove_dir_all(&root);
        let mut fs_impl = LocalSegmentFs::new(root.clone());
        let key = key(8);

        fs_impl.open_incomplete(key).unwrap();

        let sys_samples = vec![1000i16; 1600];
        let mic_samples = vec![2000i16; 1600];

        let mut sys_chunk = audio_chunk(SourceKind::SystemAudio, &sys_samples);
        sys_chunk.at_us = Some(0);

        let mut mic_chunk = audio_chunk(SourceKind::Mic, &mic_samples);
        mic_chunk.at_us = Some(100_000); // 100ms later = 1600 samples at 16kHz

        fs_impl.write_chunk(key, &sys_chunk).unwrap();
        fs_impl.write_chunk(key, &mic_chunk).unwrap();

        assert!(root.join("8.incomplete/system-audio.timeline").is_file());
        assert!(root.join("8.incomplete/mic.timeline").is_file());

        fs_impl.finalize(key, None).unwrap();

        assert!(!root.join("8.incomplete").exists());
        assert!(root.join(format!("8/{AUDIO_FILE_NAME}")).is_file());
        assert!(!root.join("8/system-audio.pcm").exists());
        assert!(!root.join("8/mic.pcm").exists());
        assert!(!root.join("8/system-audio.fmt.json").exists());
        assert!(!root.join("8/mic.fmt.json").exists());
        assert!(!root.join("8/system-audio.timeline").exists());
        assert!(!root.join("8/mic.timeline").exists());

        let flac_bytes = fs::read(root.join(format!("8/{AUDIO_FILE_NAME}"))).unwrap();
        let expected = observer_audio::combine_timed_to_flac(
            Some((
                &pcm_i16(&mic_samples),
                audio_format(),
                Some(b"100000 3200\n"),
            )),
            Some((&pcm_i16(&sys_samples), audio_format(), Some(b"0 3200\n"))),
        )
        .unwrap()
        .unwrap();

        assert_eq!(flac_bytes, expected);
        assert_eq!(observer_audio::flac_duration_secs(&flac_bytes), Some(0.2));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_segments_chunks_reuse_one_open_timeline() {
        let root = temp_root("timeline-handle");
        let _ = fs::remove_dir_all(&root);
        let mut fs_impl = LocalSegmentFs::new(root.clone());
        let key = key(9);
        fs_impl.open_incomplete(key).unwrap();
        let mut first = audio_chunk(SourceKind::Mic, &[1000; 1600]);
        first.at_us = Some(0);
        fs_impl.write_chunk(key, &first).unwrap();
        let timeline = root.join("9.incomplete/mic.timeline");
        let moved = root.join("9.incomplete/moved.timeline");
        fs::rename(&timeline, &moved).unwrap();
        let mut second = audio_chunk(SourceKind::Mic, &[1000; 1600]);
        second.at_us = Some(100_000);
        fs_impl.write_chunk(key, &second).unwrap();
        assert!(
            !timeline.exists(),
            "the second chunk opened the timeline again"
        );
        // Drop the buffered SegmentHandle so the second chunk's timeline line
        // flushes through the reused handle before reading `moved.timeline`.
        drop(fs_impl);
        assert_eq!(fs::read(&moved).unwrap(), b"0 3200\n100000 3200\n");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn resumed_timed_audio_preserves_legacy_prefix_and_crash_suffix() {
        for timeline in [
            None,
            Some(b"0 3200\npartial".as_slice()),
            Some(b"0 6400\npartial".as_slice()),
            Some(b"0 6400".as_slice()),
        ] {
            let root = temp_root("resume-timeline");
            let mut previous = LocalSegmentFs::new(root.clone());
            let key = key(8);
            previous.open_incomplete(key).unwrap();
            previous
                .write_chunk(key, &audio_chunk(SourceKind::Mic, &vec![1200; 1600]))
                .unwrap();
            previous
                .write_chunk(key, &audio_chunk(SourceKind::Mic, &vec![1800; 1600]))
                .unwrap();
            drop(previous);
            if let Some(timeline) = timeline {
                fs::write(root.join("8.incomplete/mic.timeline"), timeline).unwrap();
            }
            let mut resumed = LocalSegmentFs::new(root.clone());
            let mut next = audio_chunk(SourceKind::Mic, &vec![2400; 1600]);
            next.at_us = Some(1_000_000);
            resumed.write_chunk(key, &next).unwrap();
            resumed.finalize(key, None).unwrap();
            let actual = fs::read(root.join(format!("8/{AUDIO_FILE_NAME}"))).unwrap();
            let mut pcm = pcm_i16(&vec![1200; 1600]);
            pcm.extend(pcm_i16(&vec![1800; 1600]));
            pcm.extend(pcm_i16(&vec![2400; 1600]));
            let expected = observer_audio::combine_timed_to_flac(
                Some((&pcm, audio_format(), Some(b"0 6400\n1000000 3200\n"))),
                None,
            )
            .unwrap()
            .unwrap();
            assert_eq!(actual, expected);
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn normal_seal_persists_len_from_audio_flac_duration() {
        let root = temp_root("normal-audio-len");
        let _ = fs::remove_dir_all(&root);
        let mut fs_impl = LocalSegmentFs::new(root.clone());
        let key = key(15);
        let samples = vec![1000; 48_000];

        fs_impl.open_incomplete(key).unwrap();
        fs_impl
            .write_chunk(key, &audio_chunk(SourceKind::Mic, &samples))
            .unwrap();
        fs_impl.finalize(key, Some(120.0)).unwrap();

        assert_eq!(len_sidecar(&root, 15), "3");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn normal_seal_video_only_persists_len_from_video_end_hint() {
        let root = temp_root("normal-video-len");
        let _ = fs::remove_dir_all(&root);
        let mut fs_impl = LocalSegmentFs::new(root.clone());
        let key = key(16);

        fs_impl.open_incomplete(key).unwrap();
        fs::write(root.join("16.incomplete").join(SCREEN_FILE_NAME), b"mp4").unwrap();
        fs_impl.finalize(key, Some(120.0)).unwrap();

        assert_eq!(len_sidecar(&root, 16), "120");

        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn normal_seal_len_persist_failure_leaves_incomplete_unsealed() {
        use std::os::unix::fs::PermissionsExt;

        let root = temp_root("normal-len-failure");
        let _ = fs::remove_dir_all(&root);
        let mut fs_impl = LocalSegmentFs::new(root.clone());
        let key = key(19);

        fs_impl.open_incomplete(key).unwrap();
        let incomplete = root.join("19.incomplete");
        fs::write(incomplete.join(SCREEN_FILE_NAME), b"mp4").unwrap();

        let mut perms = fs::metadata(&incomplete).unwrap().permissions();
        perms.set_mode(0o555);
        fs::set_permissions(&incomplete, perms).unwrap();

        let err = fs_impl.finalize(key, Some(120.0)).unwrap_err();

        let mut perms = fs::metadata(&incomplete).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&incomplete, perms).unwrap();

        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
        assert!(incomplete.is_dir());
        assert!(!root.join("19").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn sidecar_is_written_once_across_reopened_segment_fs() {
        let root = temp_root("sidecar-once");
        let _ = fs::remove_dir_all(&root);
        let key = key(11);
        let first = AudioFormat {
            sample_rate_hz: 16_000,
            channels: 1,
            bits_per_sample: 16,
            is_float: false,
        };
        let second = AudioFormat {
            sample_rate_hz: 48_000,
            channels: 2,
            bits_per_sample: 32,
            is_float: true,
        };

        let mut fs_impl = LocalSegmentFs::new(root.clone());
        fs_impl.open_incomplete(key).unwrap();
        fs_impl
            .write_chunk(
                key,
                &CaptureChunk {
                    source: SourceKind::SystemAudio,
                    seq: 0,
                    data: pcm_i16(&[1000; 16]),
                    format: Some(first),
                    at_us: None,
                },
            )
            .unwrap();
        drop(fs_impl);

        let mut fs_impl = LocalSegmentFs::new(root.clone());
        fs_impl
            .write_chunk(
                key,
                &CaptureChunk {
                    source: SourceKind::SystemAudio,
                    seq: 1,
                    data: pcm_i16(&[2000; 16]),
                    format: Some(second),
                    at_us: None,
                },
            )
            .unwrap();

        let sidecar: AudioFormat = serde_json::from_slice(
            &fs::read(root.join("11.incomplete/system-audio.fmt.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(sidecar, first);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn segment_finalize_leaves_all_audio_raw_when_any_source_is_orphan() {
        let root = temp_root("mixed-orphan");
        let _ = fs::remove_dir_all(&root);
        let mut fs_impl = LocalSegmentFs::new(root.clone());
        let key = key(14);

        fs_impl.open_incomplete(key).unwrap();
        fs_impl
            .write_chunk(key, &audio_chunk(SourceKind::Mic, &[2000; 16]))
            .unwrap();
        let incomplete = root.join("14.incomplete");
        fs::write(
            incomplete.join(source_file_name(SourceKind::SystemAudio)),
            pcm_i16(&[1000; 16]),
        )
        .unwrap();

        assert!(has_sealable_media(&incomplete).unwrap());

        fs_impl.finalize(key, None).unwrap();

        let sealed = root.join("14");
        assert!(!sealed.join(AUDIO_FILE_NAME).exists());
        assert!(sealed.join("mic.pcm").is_file());
        assert!(sealed.join("system-audio.pcm").is_file());
        assert!(sealed.join("mic.fmt.json").is_file());
        assert!(!sealed.join("system-audio.fmt.json").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn segment_finalize_removes_sub_frame_and_zero_byte_audio_sources() {
        let root = temp_root("sub-frame-audio");
        let _ = fs::remove_dir_all(&root);
        let mut fs_impl = LocalSegmentFs::new(root.clone());
        let key = key(15);

        fs_impl.open_incomplete(key).unwrap();
        let incomplete = root.join("15.incomplete");
        let fmt = audio_format();
        // One byte is less than one 2-byte mono i16 frame, so combine_timed_to_flac returns None.
        fs::write(incomplete.join(source_file_name(SourceKind::Mic)), [0x7f]).unwrap();
        fs::write(
            incomplete.join(source_fmt_file_name(SourceKind::Mic)),
            serde_json::to_vec(&fmt).unwrap(),
        )
        .unwrap();
        fs::write(
            incomplete.join(source_timeline_file_name(SourceKind::Mic)),
            b"",
        )
        .unwrap();
        // Zero-byte system audio with sidecars is also cleaned up rather than uploaded raw.
        fs::write(
            incomplete.join(source_file_name(SourceKind::SystemAudio)),
            b"",
        )
        .unwrap();
        fs::write(
            incomplete.join(source_fmt_file_name(SourceKind::SystemAudio)),
            serde_json::to_vec(&fmt).unwrap(),
        )
        .unwrap();

        fs_impl.finalize(key, None).unwrap();

        let sealed = root.join("15");
        assert!(!sealed.join(AUDIO_FILE_NAME).exists());
        assert!(!sealed.join(AUDIO_SOURCES_FILE_NAME).exists());
        assert!(!sealed.join(source_file_name(SourceKind::Mic)).exists());
        assert!(!sealed.join(source_fmt_file_name(SourceKind::Mic)).exists());
        assert!(!sealed
            .join(source_timeline_file_name(SourceKind::Mic))
            .exists());
        assert!(!sealed
            .join(source_file_name(SourceKind::SystemAudio))
            .exists());
        assert!(!sealed
            .join(source_fmt_file_name(SourceKind::SystemAudio))
            .exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn segment_fs_rejects_screen_chunks() {
        let root = temp_root("segment-screen-reject");
        let _ = fs::remove_dir_all(&root);
        let mut fs_impl = LocalSegmentFs::new(root.clone());
        let key = key(8);

        fs_impl.open_incomplete(key).unwrap();
        let error = fs_impl
            .write_chunk(key, &chunk(SourceKind::Screen, b"raw-rgba"))
            .unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert!(!root
            .join(format!("8.incomplete/{SCREEN_FILE_NAME}"))
            .exists());

        let _ = fs::remove_dir_all(&root);
    }

    fn now_epoch_secs() -> u64 {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    }

    #[test]
    fn recovery_scan_keeps_current_boundary_sweeps_past() {
        let root = temp_root("staleness");
        let _ = fs::remove_dir_all(&root);

        // A past-window orphan (index 1 -> boundary epoch 300, i.e. 1970): the
        // prior run was sealing it when it crashed. It must be swept regardless
        // of its (here, fresh) mtime — boundary identity, not age, decides.
        fs::create_dir_all(root.join("1.incomplete")).unwrap();
        fs::write(
            root.join(format!("1.incomplete/{SCREEN_FILE_NAME}")),
            b"orphan",
        )
        .unwrap();

        // The live segment for *now*: its aligned window contains the wall
        // clock, so the engine will re-open and continue it. Recovery must
        // leave it untouched.
        let live = segment_for(now_epoch_secs(), DEFAULT_SEGMENT_SECS);
        fs::create_dir_all(root.join(format!("{}.incomplete", live.index))).unwrap();
        fs::write(
            root.join(format!("{}.incomplete/{SCREEN_FILE_NAME}", live.index)),
            b"live",
        )
        .unwrap();

        let mut recovery = LocalRecoveryFs::new(root.clone(), DEFAULT_SEGMENT_SECS);
        let stale = recovery.scan_incomplete().unwrap();

        // Only the past-window orphan is returned; the live segment is skipped.
        assert_eq!(stale.len(), 1);
        assert_eq!(stale[0].key, key(1));
        assert!(stale[0].has_usable_data);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn recovery_scan_uses_custom_period_for_keys_and_live_window() {
        let root = temp_root("custom-period");
        let _ = fs::remove_dir_all(&root);
        let period_secs = 60;
        let live = segment_for(now_epoch_secs(), period_secs);
        let stale_index = live.index - 1;

        fs::create_dir_all(root.join(format!("{stale_index}.incomplete"))).unwrap();
        fs::write(
            root.join(format!("{stale_index}.incomplete/{SCREEN_FILE_NAME}")),
            b"stale",
        )
        .unwrap();
        fs::create_dir_all(root.join(format!("{}.incomplete", live.index))).unwrap();
        fs::write(
            root.join(format!("{}.incomplete/{SCREEN_FILE_NAME}", live.index)),
            b"live",
        )
        .unwrap();

        let mut recovery = LocalRecoveryFs::new(root.clone(), period_secs);
        let stale = recovery.scan_incomplete().unwrap();

        assert_eq!(stale.len(), 1);
        assert_eq!(
            stale[0].key,
            SegmentKey {
                boundary_epoch_secs: stale_index * period_secs,
                index: stale_index,
            }
        );
        assert!(stale[0].has_usable_data);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn recovery_finalizes_just_crossed_prior_boundary_immediately() {
        // The cross-boundary stale-finalize case W1 left open: the prior run
        // crossed into the current window, then crashed seconds later, leaving
        // the immediately-preceding window's `.incomplete` with a *fresh* mtime.
        // The old age guard would have skipped it for up to ~360 s; boundary
        // recovery seals it on the spot and never loses its usable data.
        let root = temp_root("cross-boundary");
        let _ = fs::remove_dir_all(&root);

        let live = segment_for(now_epoch_secs(), DEFAULT_SEGMENT_SECS);
        let prior_index = live.index - 1; // the window immediately before now

        fs::create_dir_all(root.join(format!("{prior_index}.incomplete"))).unwrap();
        fs::write(
            root.join(format!("{prior_index}.incomplete/{SCREEN_FILE_NAME}")),
            b"just-crossed",
        )
        .unwrap();

        let mut recovery = LocalRecoveryFs::new(root.clone(), DEFAULT_SEGMENT_SECS);
        let stale = recovery.scan_incomplete().unwrap();

        assert_eq!(stale.len(), 1);
        assert_eq!(stale[0].key.index, prior_index);
        assert!(
            stale[0].has_usable_data,
            "a just-crossed orphan with captured frames must be finalized, not lost"
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn recovery_seals_partial_screen_with_usable_audio_and_drops_partial() {
        let root = temp_root("partial-audio");
        let _ = fs::remove_dir_all(&root);
        let orphan = root.join("2.incomplete");
        fs::create_dir_all(&orphan).unwrap();
        fs::write(
            orphan.join(format!("{SCREEN_FILE_NAME}.partial")),
            b"moovless",
        )
        .unwrap();
        write_audio_file(&orphan, SourceKind::SystemAudio, &[1000; 16]);

        let mut recovery = LocalRecoveryFs::new(root.clone(), DEFAULT_SEGMENT_SECS);
        let stale = recovery.scan_incomplete().unwrap();
        assert_eq!(stale.len(), 1);
        assert!(stale[0].has_usable_data);

        recovery.finalize(&stale[0]).unwrap();

        assert!(root.join(format!("2/{AUDIO_FILE_NAME}")).is_file());
        assert!(!root.join("2/system-audio.pcm").exists());
        assert!(!root.join("2/system-audio.fmt.json").exists());
        assert!(!root.join(format!("2/{SCREEN_FILE_NAME}.partial")).exists());
        assert!(!root.join("2.incomplete").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn recovery_seal_persists_len_from_audio_flac_duration() {
        let root = temp_root("recovery-audio-len");
        let _ = fs::remove_dir_all(&root);
        let orphan = root.join("17.incomplete");
        let samples = vec![1000; 48_000];
        fs::create_dir_all(&orphan).unwrap();
        write_audio_file(&orphan, SourceKind::Mic, &samples);

        let mut recovery = LocalRecoveryFs::new(root.clone(), DEFAULT_SEGMENT_SECS);
        let stale = recovery.scan_incomplete().unwrap();
        assert_eq!(stale.len(), 1);

        recovery.finalize(&stale[0]).unwrap();

        assert_eq!(len_sidecar(&root, 17), "3");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn recovery_seal_orphaned_audio_uses_ceiling_len() {
        let root = temp_root("recovery-orphan-len");
        let _ = fs::remove_dir_all(&root);
        let orphan = root.join("18.incomplete");
        fs::create_dir_all(&orphan).unwrap();
        fs::write(orphan.join("mic.pcm"), pcm_i16(&[1000; 16])).unwrap();

        let mut recovery = LocalRecoveryFs::new(root.clone(), DEFAULT_SEGMENT_SECS);
        let stale = recovery.scan_incomplete().unwrap();
        assert_eq!(stale.len(), 1);

        recovery.finalize(&stale[0]).unwrap();

        assert_eq!(len_sidecar(&root, 18), "300");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn local_segment_finalize_merges_when_sealed_dir_already_exists() {
        let root = temp_root("normal-merge-existing");
        let _ = fs::remove_dir_all(&root);
        let mut fs_impl = LocalSegmentFs::new(root.clone());
        let key = key(20);
        let sealed = root.join("20");

        fs_impl.open_incomplete(key).unwrap();
        fs_impl
            .write_chunk(key, &audio_chunk(SourceKind::Mic, &[2000; 16]))
            .unwrap();
        fs::create_dir_all(&sealed).unwrap();
        fs::write(sealed.join(SCREEN_FILE_NAME), b"existing-mp4").unwrap();
        fs::write(sealed.join(LEN_FILE_NAME), b"99").unwrap();

        fs_impl.finalize(key, None).unwrap();

        assert!(!root.join("20.incomplete").exists());
        assert_eq!(
            fs::read(sealed.join(SCREEN_FILE_NAME)).unwrap(),
            b"existing-mp4"
        );
        assert!(sealed.join(AUDIO_FILE_NAME).is_file());
        assert_eq!(
            fs::read_to_string(sealed.join(LEN_FILE_NAME)).unwrap(),
            "99"
        );

        let audio_files = fs::read_dir(&sealed)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name() == AUDIO_FILE_NAME)
            .count();
        assert_eq!(audio_files, 1);
        assert!(!root.join("quarantine").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn recovery_finalize_merges_with_existing_sealed_target() {
        let root = temp_root("recovery-merge-existing");
        let _ = fs::remove_dir_all(&root);
        let sealed = root.join("21");
        let orphan = root.join("21.incomplete");
        fs::create_dir_all(&sealed).unwrap();
        fs::create_dir_all(&orphan).unwrap();
        fs::write(sealed.join(SCREEN_FILE_NAME), b"existing-mp4").unwrap();
        fs::write(sealed.join(LEN_FILE_NAME), b"10").unwrap();
        fs::write(orphan.join(AUDIO_FILE_NAME), b"flac").unwrap();
        fs::write(orphan.join(LEN_FILE_NAME), b"3").unwrap();

        let mut recovery = LocalRecoveryFs::new(root.clone(), DEFAULT_SEGMENT_SECS);
        let seg = StaleSegment {
            key: key(21),
            path: absolute_string(&orphan).unwrap(),
            has_usable_data: true,
        };

        recovery.finalize(&seg).unwrap();

        assert!(!orphan.exists());
        assert_eq!(
            fs::read(sealed.join(SCREEN_FILE_NAME)).unwrap(),
            b"existing-mp4"
        );
        assert_eq!(fs::read(sealed.join(AUDIO_FILE_NAME)).unwrap(), b"flac");
        assert_eq!(
            fs::read_to_string(sealed.join(LEN_FILE_NAME)).unwrap(),
            "10"
        );
        assert!(!root.join("quarantine").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn recovery_converges_after_audio_flac_written_before_pcm_delete() {
        let root = temp_root("seal-crash-before-delete");
        let _ = fs::remove_dir_all(&root);
        let orphan = root.join("6.incomplete");
        fs::create_dir_all(&orphan).unwrap();
        fs::write(orphan.join(AUDIO_FILE_NAME), b"stale-flac").unwrap();
        write_audio_file(&orphan, SourceKind::Mic, &[3000; 16]);

        let mut recovery = LocalRecoveryFs::new(root.clone(), DEFAULT_SEGMENT_SECS);
        let stale = recovery.scan_incomplete().unwrap();
        assert_eq!(stale.len(), 1);
        assert!(stale[0].has_usable_data);

        recovery.finalize(&stale[0]).unwrap();

        assert!(root.join(format!("6/{AUDIO_FILE_NAME}")).is_file());
        assert!(!root.join("6/mic.pcm").exists());
        assert!(!root.join("6/mic.fmt.json").exists());
        assert!(!root.join("6.incomplete").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn recovery_seals_audio_flac_only_after_pcm_delete_before_rename() {
        let root = temp_root("seal-crash-after-delete");
        let _ = fs::remove_dir_all(&root);
        let orphan = root.join("7.incomplete");
        fs::create_dir_all(&orphan).unwrap();
        fs::write(orphan.join(AUDIO_FILE_NAME), b"flac").unwrap();

        let mut recovery = LocalRecoveryFs::new(root.clone(), DEFAULT_SEGMENT_SECS);
        let stale = recovery.scan_incomplete().unwrap();
        assert_eq!(stale.len(), 1);
        assert!(stale[0].has_usable_data);

        recovery.finalize(&stale[0]).unwrap();

        assert_eq!(
            fs::read(root.join(format!("7/{AUDIO_FILE_NAME}"))).unwrap(),
            b"flac"
        );
        assert!(!root.join("7.incomplete").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn seal_records_which_sources_the_audio_holds() {
        let cases: [(&[SourceKind], &str); 3] = [
            (&[SourceKind::SystemAudio], r#"["computer"]"#),
            (&[SourceKind::Mic], r#"["microphone"]"#),
            (
                &[SourceKind::Mic, SourceKind::SystemAudio],
                r#"["microphone","computer"]"#,
            ),
        ];
        for (index, (sources, expected)) in cases.into_iter().enumerate() {
            let root = temp_root(&format!("audio-sources-{index}"));
            let _ = fs::remove_dir_all(&root);
            let mut fs_impl = LocalSegmentFs::new(root.clone());
            let key = key(20);
            fs_impl.open_incomplete(key).unwrap();
            for source in sources {
                fs_impl
                    .write_chunk(key, &audio_chunk(*source, &[1000; 16]))
                    .unwrap();
            }
            fs_impl.finalize(key, None).unwrap();

            assert_eq!(
                fs::read_to_string(root.join(format!("20/{AUDIO_SOURCES_FILE_NAME}"))).unwrap(),
                expected
            );
            let _ = fs::remove_dir_all(&root);
        }

        // No audio, no claim about it.
        let root = temp_root("audio-sources-none");
        let _ = fs::remove_dir_all(&root);
        let mut fs_impl = LocalSegmentFs::new(root.clone());
        fs_impl.open_incomplete(key(21)).unwrap();
        fs_impl.finalize(key(21), None).unwrap();
        assert!(!root.join(format!("21/{AUDIO_SOURCES_FILE_NAME}")).exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn finalize_with_no_audio_sources_writes_no_audio_flac() {
        let root = temp_root("no-audio");
        let _ = fs::remove_dir_all(&root);
        let mut fs_impl = LocalSegmentFs::new(root.clone());
        let key = key(12);

        fs_impl.open_incomplete(key).unwrap();
        fs_impl.finalize(key, None).unwrap();

        assert!(root.join("12").is_dir());
        assert!(!root.join(format!("12/{AUDIO_FILE_NAME}")).exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn recovery_leaves_pre_upgrade_pcm_orphan_without_sidecar() {
        let root = temp_root("pcm-orphan");
        let _ = fs::remove_dir_all(&root);
        let orphan = root.join("13.incomplete");
        fs::create_dir_all(&orphan).unwrap();
        fs::write(orphan.join("system-audio.pcm"), pcm_i16(&[1000; 16])).unwrap();

        let mut recovery = LocalRecoveryFs::new(root.clone(), DEFAULT_SEGMENT_SECS);
        let stale = recovery.scan_incomplete().unwrap();
        assert_eq!(stale.len(), 1);
        assert!(stale[0].has_usable_data);

        recovery.finalize(&stale[0]).unwrap();

        assert!(root.join("13/system-audio.pcm").is_file());
        assert!(!root.join(format!("13/{AUDIO_FILE_NAME}")).exists());
        assert!(!root.join("13.incomplete").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn recovery_quarantines_partial_only_orphan() {
        let root = temp_root("partial-only");
        let _ = fs::remove_dir_all(&root);
        let orphan = root.join("3.incomplete");
        fs::create_dir_all(&orphan).unwrap();
        fs::write(
            orphan.join(format!("{SCREEN_FILE_NAME}.partial")),
            b"moovless",
        )
        .unwrap();

        let mut recovery = LocalRecoveryFs::new(root.clone(), DEFAULT_SEGMENT_SECS);
        let stale = recovery.scan_incomplete().unwrap();
        assert_eq!(stale.len(), 1);
        assert!(!stale[0].has_usable_data);

        recovery.quarantine(&stale[0]).unwrap();

        assert!(root.join("quarantine/3.incomplete").is_dir());
        assert!(root
            .join(format!(
                "quarantine/3.incomplete/{SCREEN_FILE_NAME}.partial"
            ))
            .is_file());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn recovery_seals_finalized_screen_mp4_without_partial() {
        let root = temp_root("final-screen");
        let _ = fs::remove_dir_all(&root);
        let orphan = root.join("4.incomplete");
        fs::create_dir_all(&orphan).unwrap();
        fs::write(orphan.join(SCREEN_FILE_NAME), b"mp4").unwrap();

        let mut recovery = LocalRecoveryFs::new(root.clone(), DEFAULT_SEGMENT_SECS);
        let stale = recovery.scan_incomplete().unwrap();
        assert_eq!(stale.len(), 1);
        assert!(stale[0].has_usable_data);

        recovery.finalize(&stale[0]).unwrap();

        assert!(root.join(format!("4/{SCREEN_FILE_NAME}")).is_file());
        assert!(!root.join("4.incomplete").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn recovery_quarantines_empty_orphan() {
        let root = temp_root("empty-orphan");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("5.incomplete")).unwrap();

        let mut recovery = LocalRecoveryFs::new(root.clone(), DEFAULT_SEGMENT_SECS);
        let stale = recovery.scan_incomplete().unwrap();
        assert_eq!(stale.len(), 1);
        assert!(!stale[0].has_usable_data);

        recovery.quarantine(&stale[0]).unwrap();

        assert!(root.join("quarantine/5.incomplete").is_dir());
        assert!(!root.join("5.incomplete").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn recovery_finalize_and_quarantine_rename_dirs() {
        let root = temp_root("recovery");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("3.incomplete")).unwrap();
        fs::write(root.join("3.incomplete/system-audio.pcm"), b"pcm").unwrap();
        fs::create_dir_all(root.join("4.incomplete")).unwrap();

        let mut recovery = LocalRecoveryFs::new(root.clone(), DEFAULT_SEGMENT_SECS);
        let seg3 = StaleSegment {
            key: key(3),
            path: absolute_string(&root.join("3.incomplete")).unwrap(),
            has_usable_data: true,
        };
        let seg4 = StaleSegment {
            key: key(4),
            path: absolute_string(&root.join("4.incomplete")).unwrap(),
            has_usable_data: false,
        };

        recovery.finalize(&seg3).unwrap();
        recovery.quarantine(&seg4).unwrap();

        assert!(root.join("3").is_dir());
        assert!(root.join("quarantine/4.incomplete").is_dir());
        assert!(!root.join("3.incomplete").exists());
        assert!(!root.join("4.incomplete").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn recovery_quarantine_collision_naming() {
        let root = temp_root("quarantine-collisions");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("quarantine/5.incomplete")).unwrap();

        let mut recovery = LocalRecoveryFs::new(root.clone(), DEFAULT_SEGMENT_SECS);
        let orphan1 = root.join("5.incomplete");
        fs::create_dir_all(&orphan1).unwrap();
        let seg1 = StaleSegment {
            key: key(5),
            path: absolute_string(&orphan1).unwrap(),
            has_usable_data: false,
        };
        recovery.quarantine(&seg1).unwrap();
        assert!(root.join("quarantine/5.incomplete-2").is_dir());

        fs::create_dir_all(&orphan1).unwrap();
        recovery.quarantine(&seg1).unwrap();
        assert!(root.join("quarantine/5.incomplete-3").is_dir());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn seal_or_merge_sets_aside_the_whole_incoming_set_after_a_failed_attempt() {
        let root = temp_root("seal-merge-retry");
        let _ = fs::remove_dir_all(&root);
        let sealed_dir = root.join("10");
        fs::create_dir_all(&sealed_dir).unwrap();
        fs::write(sealed_dir.join(LEN_FILE_NAME), "300").unwrap();
        fs::write(sealed_dir.join(SCREEN_FILE_NAME), b"original screen").unwrap();

        let incoming = root.join("10.incomplete");
        fs::create_dir_all(&incoming).unwrap();
        fs::write(incoming.join(LEN_FILE_NAME), "290").unwrap();
        fs::write(incoming.join(SCREEN_FILE_NAME), b"conflicting screen").unwrap();
        fs::write(incoming.join(AUDIO_FILE_NAME), b"new audio").unwrap();
        fs::write(incoming.join(".uploaded"), b"").unwrap();

        // The quarantine cannot be created: the attempt fails and moves nothing.
        fs::write(root.join("quarantine"), b"not a directory").unwrap();
        assert!(seal_or_merge(&incoming, &sealed_dir, 300).is_err());
        assert_eq!(
            fs::read(incoming.join(SCREEN_FILE_NAME)).unwrap(),
            b"conflicting screen"
        );
        assert_eq!(
            fs::read(incoming.join(AUDIO_FILE_NAME)).unwrap(),
            b"new audio"
        );
        assert_eq!(
            fs::read_to_string(incoming.join(LEN_FILE_NAME)).unwrap(),
            "290"
        );
        assert!(!sealed_dir.join(AUDIO_FILE_NAME).exists());

        // The retry sets the whole incoming set aside and merges nothing.
        fs::remove_file(root.join("quarantine")).unwrap();
        seal_or_merge(&incoming, &sealed_dir, 300).unwrap();
        assert!(!incoming.exists());
        assert!(!sealed_dir.join(AUDIO_FILE_NAME).exists());
        assert_eq!(
            fs::read(sealed_dir.join(SCREEN_FILE_NAME)).unwrap(),
            b"original screen"
        );
        assert_eq!(
            fs::read_to_string(sealed_dir.join(LEN_FILE_NAME)).unwrap(),
            "300"
        );
        let set_aside = root.join("quarantine/10");
        assert_eq!(
            fs::read(set_aside.join(SCREEN_FILE_NAME)).unwrap(),
            b"conflicting screen"
        );
        assert_eq!(
            fs::read(set_aside.join(AUDIO_FILE_NAME)).unwrap(),
            b"new audio"
        );
        assert_eq!(
            fs::read_to_string(set_aside.join(LEN_FILE_NAME)).unwrap(),
            "290"
        );
        assert!(!set_aside.join(".uploaded").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn seal_or_merge_drops_len_conflict_and_quarantines_media_conflict() {
        let root = temp_root("seal-merge-conflicts");
        let _ = fs::remove_dir_all(&root);
        let sealed_dir = root.join("10");
        fs::create_dir_all(&sealed_dir).unwrap();
        fs::write(sealed_dir.join(LEN_FILE_NAME), "300").unwrap();
        fs::write(sealed_dir.join(SCREEN_FILE_NAME), b"original screen").unwrap();

        let incoming = root.join("10.incomplete");
        fs::create_dir_all(&incoming).unwrap();
        fs::write(incoming.join(LEN_FILE_NAME), "300").unwrap();
        fs::write(incoming.join(SCREEN_FILE_NAME), b"conflicting screen").unwrap();
        fs::write(incoming.join(AUDIO_FILE_NAME), b"new audio").unwrap();

        seal_or_merge(&incoming, &sealed_dir, 300).unwrap();

        assert_eq!(
            fs::read(sealed_dir.join(SCREEN_FILE_NAME)).unwrap(),
            b"original screen"
        );
        assert_eq!(
            fs::read_to_string(sealed_dir.join(LEN_FILE_NAME)).unwrap(),
            "300"
        );
        assert!(!sealed_dir.join(AUDIO_FILE_NAME).exists());
        assert!(!incoming.exists());
        assert!(root.join("quarantine/10").is_dir());
        assert_eq!(
            fs::read(root.join(format!("quarantine/10/{SCREEN_FILE_NAME}"))).unwrap(),
            b"conflicting screen"
        );
        assert_eq!(
            fs::read(root.join(format!("quarantine/10/{AUDIO_FILE_NAME}"))).unwrap(),
            b"new audio"
        );
        assert_eq!(
            fs::read_to_string(root.join(format!("quarantine/10/{LEN_FILE_NAME}"))).unwrap(),
            "300"
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn seal_or_merge_len_rewrite_failure_leaves_incoming_recoverable() {
        let root = temp_root("seal-merge-len-failure");
        let _ = fs::remove_dir_all(&root);
        let sealed_dir = root.join("10");
        fs::create_dir_all(&sealed_dir).unwrap();
        fs::write(sealed_dir.join(LEN_FILE_NAME), "60").unwrap();
        fs::write(sealed_dir.join(AUDIO_FILE_NAME), b"existing audio").unwrap();
        fs::write(sealed_dir.join(".uploaded"), b"ack").unwrap();

        let incoming = root.join("10.incomplete");
        fs::create_dir_all(&incoming).unwrap();
        let act_name = "2026-10-19T120000_test1_desktop_activity.jsonl";
        fs::write(incoming.join(act_name), b"{\"v\":1}\n").unwrap();

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&sealed_dir, fs::Permissions::from_mode(0o555)).unwrap();
            let res = seal_or_merge(&incoming, &sealed_dir, 300);
            assert!(res.is_err());
            assert!(incoming.exists());
            assert!(incoming.join(act_name).exists());
            assert_eq!(
                fs::read_to_string(sealed_dir.join(LEN_FILE_NAME)).unwrap(),
                "60"
            );
            assert!(sealed_dir.join(".uploaded").exists());
            fs::set_permissions(&sealed_dir, fs::Permissions::from_mode(0o755)).unwrap();
        }

        seal_or_merge(&incoming, &sealed_dir, 300).unwrap();
        assert_eq!(
            fs::read_to_string(sealed_dir.join(LEN_FILE_NAME)).unwrap(),
            "300"
        );
        assert!(sealed_dir.join(act_name).exists());
        assert!(sealed_dir.join(AUDIO_FILE_NAME).exists());
        assert!(!sealed_dir.join(".uploaded").exists());
        assert!(!incoming.exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn has_retained_activity_metadata_error_propagates() {
        let root = temp_root("has-retained-act-meta-err");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let act_file = root.join("test_desktop_activity.jsonl");
        fs::write(&act_file, b"data").unwrap();

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&root, fs::Permissions::from_mode(0o000)).unwrap();
            let res = has_retained_activity(&root);
            fs::set_permissions(&root, fs::Permissions::from_mode(0o755)).unwrap();
            assert!(res.is_err());
        }

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn append_activity_repairs_torn_tail_but_never_mutates_a_sealed_artifact() {
        let root = temp_root("append-act-torn-tail");
        let _ = fs::remove_dir_all(&root);
        let mut fs_impl = LocalSegmentFs::new(root.clone());
        let k = key(20);
        let file_name = "test_desktop_activity.jsonl";

        // First write: line 1
        fs_impl
            .append_activity(k, file_name, "line 1\n", 0)
            .unwrap();
        let inc_dir = root.join("20.incomplete");
        let path = inc_dir.join(file_name);
        assert_eq!(fs::read_to_string(&path).unwrap(), "line 1\n");

        // Simulate torn tail written directly into the file
        {
            let mut file = OpenOptions::new().append(true).open(&path).unwrap();
            file.write_all(b"torn extra bytes").unwrap();
            file.sync_data().unwrap();
        }
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "line 1\ntorn extra bytes"
        );

        // Next append with committed_len 7 truncates torn tail and writes line 2
        fs_impl
            .append_activity(k, file_name, "line 2\n", 7)
            .unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "line 1\nline 2\n");

        // Simulate segment sealing to final directory with .uploaded marker
        let sealed_dir = root.join("20");
        fs::rename(&inc_dir, &sealed_dir).unwrap();
        let ack = serde_json::json!({
            "schema": "solstone.local-upload-ack.v1",
            "files": [
                {
                    "submitted": "other_file.flac",
                    "written": "other_file.flac",
                    "size": 100,
                    "sha256": "abcdef",
                }
            ]
        });
        fs::write(
            sealed_dir.join(".uploaded"),
            serde_json::to_vec(&ack).unwrap(),
        )
        .unwrap();
        assert!(sealed_dir.join(".uploaded").exists());

        // Even an unacknowledged sealed file is immutable.
        assert!(fs_impl
            .append_activity(k, file_name, "line 3\n", 14)
            .is_err());
        assert_eq!(
            fs::read_to_string(sealed_dir.join(file_name)).unwrap(),
            "line 1\nline 2\n"
        );
        assert!(sealed_dir.join(".uploaded").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn mixed_restart_media_collision_preserves_unique_activity_and_invalidates_ack() {
        for recovery in [false, true] {
            let root = temp_root(if recovery {
                "mixed-recovery"
            } else {
                "mixed-finalize"
            });
            let k = key(20);
            let sealed = root.join("20");
            let inc = root.join("20.incomplete");
            fs::create_dir_all(&sealed).unwrap();
            fs::create_dir_all(&inc).unwrap();
            fs::write(sealed.join("screen.mp4"), b"old-screen").unwrap();
            fs::write(sealed.join("old_desktop_activity.jsonl"), b"old-activity\n").unwrap();
            fs::write(sealed.join(".len"), b"20").unwrap();
            fs::write(sealed.join(".uploaded"), b"old-ack").unwrap();
            fs::write(inc.join("screen.mp4"), b"new-screen").unwrap();
            fs::write(inc.join("new_desktop_activity.jsonl"), b"new-activity\n").unwrap();
            if recovery {
                LocalRecoveryFs::new(root.clone(), 300)
                    .finalize(&StaleSegment {
                        key: k,
                        path: inc.to_string_lossy().into_owned(),
                        has_usable_data: true,
                    })
                    .unwrap();
            } else {
                LocalSegmentFs::new(root.clone())
                    .finalize(k, Some(20.0))
                    .unwrap();
            }
            assert_eq!(fs::read(sealed.join("screen.mp4")).unwrap(), b"old-screen");
            assert_eq!(
                fs::read(sealed.join("old_desktop_activity.jsonl")).unwrap(),
                b"old-activity\n"
            );
            assert_eq!(
                fs::read(sealed.join("new_desktop_activity.jsonl")).unwrap(),
                b"new-activity\n"
            );
            assert_eq!(fs::read_to_string(sealed.join(".len")).unwrap(), "300");
            assert!(!sealed.join(".uploaded").exists());
            let quarantined = fs::read_dir(root.join("quarantine"))
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .path();
            assert_eq!(
                fs::read(quarantined.join("screen.mp4")).unwrap(),
                b"new-screen"
            );
            assert!(!inc.exists());
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn append_activity_refuses_a_missing_committed_prefix() {
        let root = temp_root("missing-activity-prefix");
        let mut segment_fs = LocalSegmentFs::new(root.clone());
        assert!(segment_fs
            .append_activity(key(20), "new_desktop_activity.jsonl", "second\n", 7)
            .is_err());
        assert_eq!(
            fs::metadata(root.join("20.incomplete/new_desktop_activity.jsonl"))
                .unwrap()
                .len(),
            0
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn append_activity_truncate_failure_propagates_error() {
        let root = temp_root("append-act-truncate-fail");
        let _ = fs::remove_dir_all(&root);
        let mut fs_impl = LocalSegmentFs::new(root.clone());
        let k = key(21);
        let file_name = "test_desktop_activity.jsonl";
        let inc_dir = root.join("21.incomplete");
        fs::create_dir_all(&inc_dir).unwrap();
        let path = inc_dir.join(file_name);
        fs::write(&path, b"line 1\ntorn bytes").unwrap();

        // Force set_len to fail
        fs_impl.fail_set_len = true;

        let res = fs_impl.append_activity(k, file_name, "line 2\n", 7);
        assert!(res.is_err());

        // Initial torn file was not modified
        assert_eq!(fs::read_to_string(&path).unwrap(), "line 1\ntorn bytes");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn append_activity_corrupt_uploaded_marker_propagates_error_and_keeps_marker() {
        let root = temp_root("append-act-corrupt-uploaded");
        let _ = fs::remove_dir_all(&root);
        let mut fs_impl = LocalSegmentFs::new(root.clone());
        let k = key(23);
        let file_name = "test_desktop_activity.jsonl";
        let sealed_dir = root.join("23");
        fs::create_dir_all(&sealed_dir).unwrap();
        let path = sealed_dir.join(file_name);
        fs::write(&path, b"line 1\n").unwrap();

        fs::write(sealed_dir.join(".uploaded"), b"corrupt not json").unwrap();

        let res = fs_impl.append_activity(k, file_name, "line 2\n", 7);
        assert!(res.is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "line 1\n");
        assert!(sealed_dir.join(".uploaded").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn append_activity_refuses_to_append_into_already_uploaded_file() {
        let root = temp_root("append-act-already-uploaded");
        let _ = fs::remove_dir_all(&root);
        let mut fs_impl = LocalSegmentFs::new(root.clone());
        let k = key(22);
        let file_name = "test_desktop_activity.jsonl";
        let sealed_dir = root.join("22");
        fs::create_dir_all(&sealed_dir).unwrap();
        let path = sealed_dir.join(file_name);
        fs::write(&path, b"line 1\n").unwrap();

        let ack = serde_json::json!({
            "schema": "solstone.local-upload-ack.v1",
            "files": [
                {
                    "submitted": file_name,
                    "written": file_name,
                    "size": 7,
                    "sha256": "abcdef",
                }
            ]
        });
        fs::write(
            sealed_dir.join(".uploaded"),
            serde_json::to_vec(&ack).unwrap(),
        )
        .unwrap();

        let res = fs_impl.append_activity(k, file_name, "line 2\n", 7);
        assert!(res.is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "line 1\n");
        assert!(sealed_dir.join(".uploaded").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn connectivity_transition_fires_only_when_network_becomes_or_changes_available() {
        const UNKNOWN: i32 = 0;
        const NONE: i32 = 1;
        const LOCAL: i32 = 2;
        const INTERNET: i32 = 3;

        // Initial reading from Unknown never spurs a spurious wake.
        assert!(!connectivity_became_available(
            UNKNOWN, INTERNET, UNKNOWN, NONE
        ));
        assert!(!connectivity_became_available(UNKNOWN, NONE, UNKNOWN, NONE));

        // Dropping offline or staying unchanged does not fire.
        assert!(!connectivity_became_available(
            INTERNET, NONE, UNKNOWN, NONE
        ));
        assert!(!connectivity_became_available(
            INTERNET, INTERNET, UNKNOWN, NONE
        ));
        assert!(!connectivity_became_available(NONE, NONE, UNKNOWN, NONE));

        // Coming back online or changing between available levels fires.
        assert!(connectivity_became_available(NONE, INTERNET, UNKNOWN, NONE));
        assert!(connectivity_became_available(NONE, LOCAL, UNKNOWN, NONE));
        assert!(connectivity_became_available(
            LOCAL, INTERNET, UNKNOWN, NONE
        ));
        assert!(connectivity_became_available(
            INTERNET, LOCAL, UNKNOWN, NONE
        ));

        // Bidirectional connectivity_changed fires on gain, change, loss, and
        // startup Unknown -> None/Internet (so booting offline wakes link state),
        // while staying silent on unchanged levels or Unknown targets.
        assert!(connectivity_changed(UNKNOWN, INTERNET, UNKNOWN));
        assert!(connectivity_changed(UNKNOWN, NONE, UNKNOWN));
        assert!(!connectivity_changed(INTERNET, UNKNOWN, UNKNOWN));
        assert!(!connectivity_changed(INTERNET, INTERNET, UNKNOWN));
        assert!(!connectivity_changed(NONE, NONE, UNKNOWN));
        assert!(connectivity_changed(INTERNET, NONE, UNKNOWN));
        assert!(connectivity_changed(NONE, INTERNET, UNKNOWN));
        assert!(connectivity_changed(LOCAL, INTERNET, UNKNOWN));
    }

    #[test]
    fn audio_bufwriter_buffers_between_flushes_reconciles_and_flushes_on_finalize() {
        // (a) Chunk 1 flushes+syncs immediately; chunk 2 stays buffered in userspace
        // until flush_due fires (tested by backdating handle.last_flush).
        let root_a = temp_root("audio-buf-flush-due");
        let _ = fs::remove_dir_all(&root_a);
        let mut fs_a = LocalSegmentFs::new(root_a.clone());
        let ka = key(40);
        fs_a.open_incomplete(ka).unwrap();
        let mut c1 = audio_chunk(SourceKind::Mic, &[1200; 1600]);
        c1.at_us = Some(0);
        fs_a.write_chunk(ka, &c1).unwrap();
        let pcm_path = root_a.join("40.incomplete/mic.pcm");
        let tl_path = root_a.join("40.incomplete/mic.timeline");
        let pcm_len_1 = fs::metadata(&pcm_path).unwrap().len();
        let tl_len_1 = fs::metadata(&tl_path).unwrap().len();
        assert_eq!(pcm_len_1, 3200);
        assert_eq!(tl_len_1, b"0 3200\n".len() as u64);

        let mut c2 = audio_chunk(SourceKind::Mic, &[1400; 1600]);
        c2.at_us = Some(100_000);
        fs_a.write_chunk(ka, &c2).unwrap();
        // Within < FLUSH_INTERVAL: both .pcm and .timeline remain buffered in userspace.
        assert_eq!(fs::metadata(&pcm_path).unwrap().len(), pcm_len_1);
        assert_eq!(fs::metadata(&tl_path).unwrap().len(), tl_len_1);

        // Backdate last_flush so chunk 3 triggers flush_due on both .pcm and .timeline.
        fs_a.handles
            .get_mut(&(ka, SourceKind::Mic))
            .unwrap()
            .last_flush = Some(Instant::now() - FLUSH_INTERVAL - Duration::from_millis(10));
        let mut c3 = audio_chunk(SourceKind::Mic, &[1600; 1600]);
        c3.at_us = Some(200_000);
        fs_a.write_chunk(ka, &c3).unwrap();
        assert_eq!(fs::metadata(&pcm_path).unwrap().len(), 9600);
        assert_eq!(
            fs::read(&tl_path).unwrap(),
            b"0 3200\n100000 3200\n200000 3200\n"
        );
        drop(fs_a);
        let _ = fs::remove_dir_all(&root_a);

        // (b) timed -> buffered timed (non-contiguous timestamp) -> untimed -> timed
        // flushes both file and timeline before reconcile_audio_timeline, preserving the
        // buffered timed row and producing the exact combined audio.flac byte-for-byte.
        let root_b = temp_root("audio-buf-reconcile");
        let _ = fs::remove_dir_all(&root_b);
        let mut fs_b = LocalSegmentFs::new(root_b.clone());
        let kb = key(41);
        fs_b.open_incomplete(kb).unwrap();
        let s1 = [500i16; 1600];
        let s2 = [600i16; 1600];
        let s3 = [700i16; 1600];
        let s4 = [800i16; 1600];
        let mut t1 = audio_chunk(SourceKind::Mic, &s1);
        t1.at_us = Some(0);
        fs_b.write_chunk(kb, &t1).unwrap();
        let mut t2 = audio_chunk(SourceKind::Mic, &s2);
        // Non-contiguous offset (250 ms, 150 ms gap after t1) falsifies a missing
        // timeline.flush() before reconcile_audio_timeline (which would collapse
        // t2 + u3 into `100000 6400` instead of preserving `250000 3200`).
        t2.at_us = Some(250_000);
        fs_b.write_chunk(kb, &t2).unwrap();
        // Untimed chunk (buffered), followed by timed chunk that triggers reconcile_audio_timeline.
        let u3 = audio_chunk(SourceKind::Mic, &s3);
        fs_b.write_chunk(kb, &u3).unwrap();
        let mut t4 = audio_chunk(SourceKind::Mic, &s4);
        t4.at_us = Some(500_000);
        fs_b.write_chunk(kb, &t4).unwrap();
        // Reconcile flushed t2 + synthesized u3 at 250000 + 100000 = 350000 before opening t4's buffer.
        assert_eq!(
            fs::read(root_b.join("41.incomplete/mic.timeline")).unwrap(),
            b"0 3200\n250000 3200\n350000 3200\n"
        );
        fs_b.finalize(kb, None).unwrap();
        let sealed_b = root_b.join("41");
        let flac_b = fs::read(sealed_b.join(AUDIO_FILE_NAME)).unwrap();
        let mut combined_pcm = Vec::new();
        combined_pcm.extend_from_slice(&pcm_i16(&s1));
        combined_pcm.extend_from_slice(&pcm_i16(&s2));
        combined_pcm.extend_from_slice(&pcm_i16(&s3));
        combined_pcm.extend_from_slice(&pcm_i16(&s4));
        let expected_flac = observer_audio::combine_timed_to_flac(
            Some((
                &combined_pcm,
                audio_format(),
                Some(b"0 3200\n250000 3200\n350000 3200\n500000 3200\n"),
            )),
            None,
        )
        .unwrap()
        .unwrap();
        assert_eq!(flac_b, expected_flac);
        assert_eq!(observer_audio::flac_duration_secs(&flac_b), Some(0.6));
        let _ = fs::remove_dir_all(&root_b);

        // (c) >= 2 timed chunks of >= 1 s each (16_000 mono i16 samples = 32 KB << 512 KiB)
        // within < FLUSH_INTERVAL followed by finalize with SharedCounters attached flushes+syncs
        // both buffers before seal_audio_counters / seal_audio_flac so .len == "2",
        // counters.audio_seconds() == 2, and audio.flac has exact 2.0 s duration.
        let root_c = temp_root("audio-buf-finalize-counters");
        let _ = fs::remove_dir_all(&root_c);
        let counters_dir = root_c.join("counters");
        fs::create_dir_all(&counters_dir).unwrap();
        let counters = source_counters::SharedCounters::open(&counters_dir, "2026-12-22").unwrap();
        let mut fs_c = LocalSegmentFs::new(root_c.clone());
        fs_c.set_counters(counters.clone());
        let kc = key(42);
        fs_c.open_incomplete(kc).unwrap();
        let one_sec_samples: Vec<i16> = (0..16_000).map(|i| ((i * 17) % 10_000) as i16).collect();
        let mut s1 = audio_chunk(SourceKind::Mic, &one_sec_samples);
        s1.at_us = Some(0);
        fs_c.write_chunk(kc, &s1).unwrap();
        let mut s2 = audio_chunk(SourceKind::Mic, &one_sec_samples);
        s2.at_us = Some(1_000_000);
        fs_c.write_chunk(kc, &s2).unwrap();
        // Verify chunk 2 was still buffered prior to finalize.
        assert_eq!(
            fs::metadata(root_c.join("42.incomplete/mic.pcm"))
                .unwrap()
                .len(),
            32_000
        );
        fs_c.finalize(kc, None).unwrap();

        let sealed_c = root_c.join("42");
        assert_eq!(
            fs::read_to_string(sealed_c.join(LEN_FILE_NAME)).unwrap(),
            "2"
        );
        assert_eq!(counters.audio_seconds(), 2);
        let flac_c = fs::read(sealed_c.join(AUDIO_FILE_NAME)).unwrap();
        assert_eq!(observer_audio::flac_duration_secs(&flac_c), Some(2.0));
        let _ = fs::remove_dir_all(&root_c);
    }

    #[test]
    fn read_flac_duration_reads_at_most_42_bytes_and_persist_seal_len_propagates_errors() {
        struct ChunkedInterruptedReader {
            data: Vec<u8>,
            pos: usize,
            bytes_read: usize,
            interrupt_next: bool,
        }

        impl io::Read for ChunkedInterruptedReader {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                if self.interrupt_next {
                    self.interrupt_next = false;
                    return Err(io::Error::new(io::ErrorKind::Interrupted, "eintr"));
                }
                self.interrupt_next = true;
                if self.pos >= self.data.len() {
                    return Ok(0);
                }
                let take = buf.len().min(7).min(self.data.len() - self.pos);
                buf[..take].copy_from_slice(&self.data[self.pos..self.pos + take]);
                self.pos += take;
                self.bytes_read += take;
                Ok(take)
            }
        }

        // Produce a genuine multi-KB FLAC file to verify exact parity reading <= 42 bytes.
        let samples: Vec<i16> = (0..16_000).map(|i| ((i * 29) % 12_000) as i16).collect();
        let root = temp_root("flac-header-42b");
        let _ = fs::remove_dir_all(&root);
        let mut fs_impl = LocalSegmentFs::new(root.clone());
        let k = key(43);
        fs_impl.open_incomplete(k).unwrap();
        let mut chunk = audio_chunk(SourceKind::Mic, &samples);
        chunk.at_us = Some(0);
        fs_impl.write_chunk(k, &chunk).unwrap();
        fs_impl.finalize(k, None).unwrap();
        let flac_bytes = fs::read(root.join("43").join(AUDIO_FILE_NAME)).unwrap();
        assert!(flac_bytes.len() > 1000, "test FLAC must be >> 42 bytes");
        let full_duration = observer_audio::flac_duration_secs(&flac_bytes);
        assert_eq!(full_duration, Some(1.0));

        let mut reader = ChunkedInterruptedReader {
            data: flac_bytes,
            pos: 0,
            bytes_read: 0,
            interrupt_next: true,
        };
        let header_duration = read_flac_duration(&mut reader).unwrap();
        assert_eq!(header_duration, full_duration);
        assert!(
            reader.bytes_read <= 42,
            "expected <= 42 bytes read, read {}",
            reader.bytes_read
        );

        // Short (< 42 bytes) file returns Ok(None) without UnexpectedEof.
        let mut short_reader = ChunkedInterruptedReader {
            data: b"fLaC\x00short".to_vec(),
            pos: 0,
            bytes_read: 0,
            interrupt_next: false,
        };
        assert_eq!(read_flac_duration(&mut short_reader).unwrap(), None);

        // persist_seal_len: NotFound -> falls back to hint (None audio_secs).
        let not_found_dir = root.join("not-found-audio");
        fs::create_dir_all(&not_found_dir).unwrap();
        assert_eq!(persist_seal_len(&not_found_dir, Some(7.0), 300).unwrap(), 7);

        // persist_seal_len: portable non-NotFound error (directory at audio.flac) propagates Err.
        let bad_dir = root.join("dir-as-audio");
        fs::create_dir_all(bad_dir.join(AUDIO_FILE_NAME)).unwrap();
        assert!(persist_seal_len(&bad_dir, Some(7.0), 300).is_err());

        let _ = fs::remove_dir_all(&root);
    }
}
