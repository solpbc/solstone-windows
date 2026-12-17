// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! One writer per open input. Only sealed directories enter the send queue.
//! Part bytes become immutable when sealed. Retirement is a directory rename
//! so cleanup can fail without making an acknowledged item sendable again.

use super::{atomic, digest, invalid};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const MAX_PART: usize = 4 * 1024 * 1024;
const WRITING: usize = 2 * 1024 * 1024;
const RATE: u32 = 16_000;

#[derive(Serialize)]
struct Part<'a> {
    v: u8,
    source: &'static str,
    id: &'a str,
    index: usize,
    items: [Item; 1],
}

#[derive(Serialize)]
struct Item {
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    at_ms: Option<u64>,
    data: String,
}

#[derive(Serialize)]
struct Writing<'a> {
    typing_ms: &'a [[u64; 2]],
    text: &'a str,
}

#[derive(Serialize)]
struct Finish<'a> {
    v: u8,
    source: &'static str,
    id: &'a str,
    owner: bool,
    opened_at: &'a str,
    duration_ms: u64,
    parts: usize,
    parts_sha256: String,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Clip {
    at_us: u64,
    rate: u32,
    frames: u64,
}

#[derive(Serialize, Deserialize, Default)]
struct Snapshot {
    id: String,
    opened_at: String,
    duration_ms: u64,
    voice_end_ms: u64,
    #[serde(default)]
    clips: Vec<Clip>,
    hashes: Vec<[u8; 32]>,
    typing_ms: Vec<[u64; 2]>,
    text: String,
}

pub struct Draft {
    dir: PathBuf,
    data: Snapshot,
    typing: bool,
}

fn valid_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == b'-',
            14 => c == b'4',
            19 => matches!(c, b'8' | b'9' | b'a' | b'b'),
            _ => c.is_ascii_digit() || (b'a'..=b'f').contains(&c),
        })
}

fn read<T: serde::de::DeserializeOwned>(file: &Path) -> io::Result<T> {
    serde_json::from_slice(&fs::read(file)?).map_err(|_| invalid())
}

fn write<T: Serialize>(file: &Path, data: &T) -> io::Result<()> {
    atomic(file, &serde_json::to_vec(data)?)
}

impl Draft {
    pub fn start(root: &Path, id: String, opened_at: String) -> io::Result<Self> {
        if !valid_id(&id) {
            return Err(invalid());
        }
        fs::create_dir_all(root)?;
        let dir = root.join(format!("active-{id}"));
        fs::create_dir(&dir)?;
        let draft = Self {
            dir,
            data: Snapshot {
                id,
                opened_at,
                ..Snapshot::default()
            },
            typing: false,
        };
        draft.save()?;
        Ok(draft)
    }

    fn save(&self) -> io::Result<()> {
        write(&self.dir.join("snapshot.json"), &self.data)
    }

    fn advance(&mut self, ms: u64) -> io::Result<()> {
        if ms < self.data.duration_ms {
            return Err(invalid());
        }
        self.data.duration_ms = ms;
        if self.typing {
            self.data.typing_ms.last_mut().ok_or_else(invalid)?[1] = ms;
        }
        Ok(())
    }

    pub fn mode(&mut self, typing: bool, ms: u64) -> io::Result<()> {
        self.advance(ms)?;
        if typing && !self.typing {
            self.data.typing_ms.push([ms, ms]);
        }
        self.typing = typing;
        self.save()
    }

    /// Before changing the editor, make the previous draft ineligible for
    /// recovery. A failed replacement can be retried with the current string.
    pub fn begin_edit(&self) -> io::Result<()> {
        if !self.typing {
            return Err(invalid());
        }
        atomic(&self.dir.join("editing"), b"1")
    }

    pub fn replace(&mut self, ms: u64, text: String) -> io::Result<()> {
        let marker = self.dir.join("editing");
        if !self.typing || !marker.try_exists()? {
            return Err(invalid());
        }
        self.advance(ms)?;
        self.data.text = text;
        self.save()?;
        fs::remove_file(marker)
    }

    // Only an actual stop or a new stream can shorten the committed prefix.
    // Device sample clocks can lead the host clock at either boundary.
    pub(crate) fn trim_at(&mut self, until: u64) -> io::Result<()> {
        if self.typing {
            return Err(invalid());
        }
        if let Some(clip) = self.data.clips.last_mut() {
            let frames = until
                .saturating_sub(clip.at_us)
                .saturating_mul(u64::from(clip.rate))
                / 1_000_000;
            if frames < clip.frames {
                if frames == 0 {
                    return Err(invalid());
                }
                clip.frames = frames;
                self.data.voice_end_ms = clip.at_us / 1000 + frames * 1000 / u64::from(clip.rate);
                self.data.duration_ms = self.data.duration_ms.min(until / 1000);
            }
        }
        Ok(())
    }

    pub(crate) fn record(
        &mut self,
        at_us: u64,
        rate: u32,
        samples: &[f32],
        new_stream: bool,
    ) -> io::Result<()> {
        use io::Write;
        if self.typing
            || samples.is_empty()
            || rate == 0
            || at_us / 1000 < self.data.typing_ms.last().map_or(0, |t| t[1])
        {
            return Err(invalid());
        }
        let mut index = self.data.clips.len();
        let mut clip = Clip {
            at_us,
            rate,
            frames: 0,
        };
        if let Some(last) = self
            .data
            .clips
            .last()
            .filter(|c| !new_stream && c.rate == rate)
        {
            index -= 1;
            clip = *last;
        } else if at_us / 1000 < self.data.voice_end_ms {
            self.trim_at(at_us)?;
            if at_us / 1000 < self.data.voice_end_ms {
                return Err(invalid());
            }
        }
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join(format!("mic-{index}")))?;
        if file.metadata()?.len() != clip.frames * 4 {
            return Err(invalid());
        }
        file.write_all(
            &samples
                .iter()
                .flat_map(|s| s.to_le_bytes())
                .collect::<Vec<_>>(),
        )?;
        file.sync_data()?;
        clip.frames += samples.len() as u64;
        if index == self.data.clips.len() {
            self.data.clips.push(clip);
        } else {
            self.data.clips[index] = clip;
        }
        self.data.voice_end_ms = clip.at_us / 1000 + clip.frames * 1000 / u64::from(rate);
        self.advance(self.data.voice_end_ms.max(self.data.duration_ms))?;
        self.save()
    }

    #[cfg(test)]
    pub(crate) fn voice(&mut self, at_ms: u64, samples: &[i16], until_ms: u64) -> io::Result<()> {
        self.record(
            at_ms * 1000,
            RATE,
            &samples
                .iter()
                .map(|s| f32::from(*s) / 32768.)
                .collect::<Vec<_>>(),
            true,
        )?;
        self.advance(until_ms)?;
        self.save()
    }

    fn part(&mut self, item: Item) -> io::Result<()> {
        let index = self.data.hashes.len();
        let bytes = serde_json::to_vec(&Part {
            v: 1,
            source: "glow",
            id: &self.data.id,
            index,
            items: [item],
        })?;
        if bytes.len() > MAX_PART {
            return Err(invalid());
        }
        atomic(&self.dir.join(format!("{index}.part")), &bytes)?;
        self.data.hashes.push(Sha256::digest(&bytes).into());
        Ok(())
    }

    pub fn close(mut self, ms: u64) -> io::Result<()> {
        self.advance(ms)?;
        self.save()?;
        self.seal()
    }

    fn seal(mut self) -> io::Result<()> {
        if self.dir.join("editing").try_exists()? {
            return Err(invalid());
        }
        let clip_count = self.data.clips.len();
        for (i, clip) in std::mem::take(&mut self.data.clips).into_iter().enumerate() {
            let file = fs::File::open(self.dir.join(format!("mic-{i}")))?;
            if file.metadata()?.len() < clip.frames.checked_mul(4).ok_or_else(invalid)? {
                return Err(invalid());
            }
            let mut offset = 0;
            observer_audio::microphone_pcm16(file, clip.frames, clip.rate, |samples| {
                self.part(Item {
                    kind: "voice",
                    at_ms: Some(clip.at_us / 1000 + offset / 16),
                    data: STANDARD.encode(wav(samples, offset)),
                })?;
                offset += samples.len() as u64;
                Ok(())
            })?;
        }
        if self.data.text.is_empty()
            && (self.data.duration_ms < 3000 || self.data.hashes.is_empty())
        {
            return retire(&self.dir, &self.data.id);
        }
        if !self.data.typing_ms.is_empty() {
            let bytes = serde_json::to_vec(&Writing {
                typing_ms: &self.data.typing_ms,
                text: &self.data.text,
            })?;
            for chunk in bytes.chunks(WRITING) {
                self.part(Item {
                    kind: "writing",
                    at_ms: None,
                    data: STANDARD.encode(chunk),
                })?;
            }
        }
        let mut sum = Sha256::new();
        for hash in &self.data.hashes {
            sum.update(hash);
        }
        let finish = serde_json::to_vec(&Finish {
            v: 1,
            source: "glow",
            id: &self.data.id,
            owner: true,
            opened_at: &self.data.opened_at,
            duration_ms: self.data.duration_ms,
            parts: self.data.hashes.len(),
            parts_sha256: format!("{:x}", sum.finalize()),
        })?;
        atomic(&self.dir.join("finish.json"), &finish)?;
        self.data.hashes.push(Sha256::digest(&finish).into());
        write(&self.dir.join("hashes.json"), &self.data.hashes)?;
        let ready = self.dir.with_file_name(format!("ready-{}", self.data.id));
        fs::rename(&self.dir, &ready)?;
        let _ = fs::remove_file(ready.join("snapshot.json"));
        for i in 0..clip_count {
            let _ = fs::remove_file(ready.join(format!("mic-{i}")));
        }
        Ok(())
    }
}

fn wav(samples: &[i16], offset: u64) -> Vec<u8> {
    let size = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(size as usize + 72);
    out.extend(b"RIFF");
    out.extend((64 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 2).to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    for s in samples {
        out.extend(s.to_le_bytes());
    }
    out.extend(b"LIST\x14\0\0\0glw1samp\x08\0\0\0");
    out.extend(offset.to_le_bytes());
    out
}

fn retire(dir: &Path, id: &str) -> io::Result<()> {
    let retired = dir.with_file_name(format!("retired-{id}"));
    fs::rename(dir, &retired)?;
    let _ = fs::remove_dir_all(retired);
    Ok(())
}

/// Called once before new openings. A damaged draft never blocks its neighbours.
pub fn recover(root: &Path) -> io::Result<()> {
    fs::create_dir_all(root)?;
    let mut result = Ok(());
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let name = entry.file_name();
        let Some((stage, id)) = name.to_str().and_then(|s| s.split_once('-')) else {
            continue;
        };
        if !valid_id(id) {
            continue;
        }
        let dir = entry.path();
        match stage {
            "retired" => {
                let _ = fs::remove_dir_all(dir);
            }
            "active" => {
                let restored = read::<Snapshot>(&dir.join("snapshot.json")).and_then(|data| {
                    if data.id != id {
                        return Err(invalid());
                    }
                    Draft {
                        dir,
                        data,
                        typing: false,
                    }
                    .seal()
                });
                if let Err(e) = restored {
                    result = Err(e);
                }
            }
            _ => (),
        }
    }
    result
}

#[derive(Default, Serialize, Deserialize)]
struct Progress {
    #[serde(default)]
    conflict: bool,
    binding: String,
    next: usize,
}

pub struct Pending {
    dir: PathBuf,
    id: String,
}
pub struct Request {
    pub index: Option<usize>,
    pub bytes: Vec<u8>,
    hash: String,
    binding: String,
    at: usize,
    id: String,
}

pub fn pending(root: &Path) -> io::Result<Vec<Pending>> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            if let Some(id) = entry
                .file_name()
                .to_str()
                .and_then(|s| s.strip_prefix("ready-"))
                .filter(|s| valid_id(s))
            {
                entries.push(Pending {
                    dir: entry.path(),
                    id: id.into(),
                });
            }
        }
    }
    Ok(entries)
}

#[derive(PartialEq, Eq, Debug)]
pub enum Outcome {
    More,
    Retired,
    Retry,
    RefreshStatus,
    Conflict,
}

impl Pending {
    pub fn conflict(&self, binding: &str) -> bool {
        read::<Progress>(&self.dir.join("progress.json"))
            .is_ok_and(|p| p.binding == binding && p.conflict)
    }
    pub fn next(&self, binding: &str) -> io::Result<Request> {
        if binding.is_empty() {
            return Err(invalid());
        }
        let hashes: Vec<[u8; 32]> = read(&self.dir.join("hashes.json"))?;
        let progress = self.dir.join("progress.json");
        let current = if progress.try_exists()? {
            read::<Progress>(&progress)?
        } else {
            Progress::default()
        };
        let at = if current.binding == binding {
            if current.conflict {
                return Err(invalid());
            }
            current.next
        } else {
            write(
                &progress,
                &Progress {
                    conflict: false,
                    binding: binding.into(),
                    next: 0,
                },
            )?;
            0
        };
        let expected = hashes.get(at).ok_or_else(invalid)?;
        let index = (at + 1 < hashes.len()).then_some(at);
        let path = self
            .dir
            .join(index.map_or_else(|| "finish.json".into(), |i| format!("{i}.part")));
        if fs::metadata(&path)?.len() > MAX_PART as u64 {
            return Err(invalid());
        }
        let bytes = fs::read(path)?;
        if Sha256::digest(&bytes)[..] != expected[..] {
            return Err(invalid());
        }
        Ok(Request {
            index,
            hash: digest(&bytes),
            bytes,
            binding: binding.into(),
            at,
            id: self.id.clone(),
        })
    }

    /// The caller holds the current pairing while committing this result.
    pub fn accept(
        &self,
        binding: &str,
        request: Request,
        status: u16,
        body: &[u8],
    ) -> io::Result<Outcome> {
        let path = self.dir.join("progress.json");
        let mut progress: Progress = read(&path)?;
        if binding != request.binding
            || binding != progress.binding
            || request.id != self.id
            || progress.conflict
            || progress.next != request.at
        {
            return Err(invalid());
        }
        if matches!(status, 404 | 405) {
            return Ok(Outcome::RefreshStatus);
        }
        let receipt: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
        if status == 409 && receipt["reason_code"] == "glow_conflict" {
            progress.conflict = true;
            write(&path, &progress)?;
            return Ok(Outcome::Conflict);
        }
        if status == 409 && receipt["reason_code"] == "glow_incomplete" {
            progress.next = 0;
            write(&path, &progress)?;
            return Ok(Outcome::Retry);
        }
        if !matches!(status, 200 | 201)
            || receipt.as_object().map(|m| m.len())
                != Some(if request.index.is_some() { 3 } else { 2 })
            || receipt["id"] != self.id
            || receipt["sha256"] != request.hash
            || receipt.get("index") != request.index.map(Value::from).as_ref()
        {
            return Ok(Outcome::Retry);
        }
        if request.index.is_none() {
            retire(&self.dir, &self.id)?;
            return Ok(Outcome::Retired);
        }
        progress.next += 1;
        write(&path, &progress)?;
        Ok(Outcome::More)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const ID: &str = "00000000-0000-4000-8000-000000000001";
    const TIME: &str = "2026-12-12T23:59:58.000-07:00";
    fn start(root: &Path) -> Draft {
        Draft::start(root, ID.into(), TIME.into()).unwrap()
    }
    fn only(root: &Path) -> Pending {
        let mut q = pending(root).unwrap();
        assert_eq!(q.len(), 1);
        q.pop().unwrap()
    }
    fn ack(q: &Pending, r: Request) -> Outcome {
        let mut body = json!({"id":ID,"sha256":digest(&r.bytes)});
        if let Some(i) = r.index {
            body["index"] = i.into();
        }
        let binding = r.binding.clone();
        q.accept(&binding, r, 200, &serde_json::to_vec(&body).unwrap())
            .unwrap()
    }

    #[test]
    fn failed_restart_retains_committed_speech() {
        let temp = tempfile::tempdir().unwrap();
        let mut draft = start(temp.path());
        draft.voice(0, &[3; 1600], 3000).unwrap();
        fs::create_dir(draft.dir.join("mic-1")).unwrap();
        assert!(draft.voice(3000, &[42; 16], 3001).is_err());
        draft.close(3001).unwrap();
        let q = only(temp.path());
        assert_eq!(ack(&q, q.next("a").unwrap()), Outcome::More);
        assert_eq!(q.next("a").unwrap().index, None);
    }

    #[test]
    fn checkpoints_do_not_cut_the_sample_clock() {
        let capture = |packet: usize| {
            let temp = tempfile::tempdir().unwrap();
            let mut d = start(temp.path());
            let samples: Vec<_> = (0..(44100 * 3 + 157))
                .map(|i| ((i % 373) as f32 - 180.) / 200.)
                .collect();
            for (i, slice) in samples.chunks(packet).enumerate() {
                d.record(
                    (i * packet) as u64 * 1_000_000 / 44100,
                    44100,
                    slice,
                    i == 0,
                )
                .unwrap();
            }
            assert_eq!(d.data.clips.len(), 1);
            drop(d);
            recover(temp.path()).unwrap();
            let r = only(temp.path()).next("test").unwrap();
            let item: Value = serde_json::from_slice(&r.bytes).unwrap();
            STANDARD
                .decode(item["items"][0]["data"].as_str().unwrap())
                .unwrap()
        };
        let recovered = capture(1777);
        assert_eq!(
            recovered.len(),
            72 + 2 * ((44100 * 3 + 157) * 16000u64 / 44100) as usize
        );
        assert_eq!(recovered, capture(200000));
        assert_eq!(STANDARD.encode(wav(&[-2],960000)), "UklGRkIAAABXQVZFZm10IBAAAAABAAEAgD4AAAB9AAACABAAZGF0YQIAAAD+/0xJU1QUAAAAZ2x3MXNhbXAIAAAAAKYOAAAAAAA=");
    }

    #[test]
    fn real_drains_keep_negative_jitter_and_bound_the_stop() {
        use observer_model::{AudioFormat, CaptureChunk, CaptureSink, SourceKind};
        for (rate, second, end) in [(44100, 9999, 20001), (16000, 9900, 19900)] {
            for split in [false, true] {
                let temp = tempfile::tempdir().unwrap();
                let mut draft = start(temp.path());
                let mic = crate::audio::Microphone::default();
                for (seq, at) in [0, second].into_iter().enumerate() {
                    let n = rate / 100;
                    mic.emit(CaptureChunk {
                        source: SourceKind::Mic,
                        seq: seq as u64,
                        data: (0..n)
                            .flat_map(|i| ((seq as u32 * n + i) as i16).to_le_bytes())
                            .collect(),
                        format: Some(AudioFormat {
                            sample_rate_hz: rate,
                            channels: 1,
                            bits_per_sample: 16,
                            is_float: false,
                        }),
                        at_us: Some(at),
                    });
                    if split {
                        mic.checkpoint(&mut draft, 0, 0, None).unwrap();
                    }
                }
                mic.checkpoint(&mut draft, 0, 0, Some(end)).unwrap();
                let frames = (end * u64::from(rate) / 1_000_000).min(u64::from(rate) / 50);
                assert_eq!(draft.data.clips[0].frames, frames);
                let bytes = fs::read(draft.dir.join("mic-0")).unwrap();
                for (i, b) in bytes.chunks_exact(4).take(frames as usize).enumerate() {
                    assert_eq!(f32::from_le_bytes(b.try_into().unwrap()), i as f32 / 32768.);
                }
                draft.mode(true, end / 1000).unwrap();
                draft.close(3000).unwrap();
            }
        }
    }

    #[test]
    fn short_committed_file_keeps_the_draft() {
        let temp = tempfile::tempdir().unwrap();
        let mut d = start(temp.path());
        d.record(0, 16000, &[0.1; 100], true).unwrap();
        let dir = d.dir.clone();
        fs::write(dir.join("mic-0"), [0; 399]).unwrap();
        assert!(d.close(3000).is_err());
        assert!(dir.join("snapshot.json").exists());
    }

    #[test]
    fn one_file_until_stream_restart() {
        let temp = tempfile::tempdir().unwrap();
        let mut d = start(temp.path());
        for i in 0..60 {
            d.record(i * 2_000_000, 16000, &vec![i as f32 / 128.; 32000], i == 0)
                .unwrap();
        }
        d.record(120_000_000, 16000, &[0.5], false).unwrap();
        d.record(120_000_100, 16000, &[0.25], true).unwrap();
        assert_eq!(d.data.clips.len(), 2);
        assert!(d.data.hashes.is_empty());
        d.close(120010).unwrap();
        let q = only(temp.path());
        for (i, offset) in [0_u64, 960000, 1920000, 0].into_iter().enumerate() {
            let r = q.next("a").unwrap();
            let body: Value = serde_json::from_slice(&r.bytes).unwrap();
            let data = STANDARD
                .decode(body["items"][0]["data"].as_str().unwrap())
                .unwrap();
            assert_eq!(data.len(), if i < 2 { 1_920_072 } else { 74 });
            assert_eq!(&data[data.len() - 8..], &offset.to_le_bytes());
            assert_eq!(ack(&q, r), Outcome::More);
        }
        assert_eq!(q.next("a").unwrap().index, None);
    }

    #[test]
    fn typed_contract_vector() {
        let d = tempfile::tempdir().unwrap();
        let mut draft = Draft::start(
            d.path(),
            "db54e2b0-708d-4074-bab8-fd5578e77180".into(),
            TIME.into(),
        )
        .unwrap();
        draft.mode(true, 10).unwrap();
        draft.begin_edit().unwrap();
        draft.replace(20, "café".into()).unwrap();
        draft.close(20).unwrap();
        let q = only(d.path());
        let part = q.next("a").unwrap();
        let part_receipt=br#"{"id":"db54e2b0-708d-4074-bab8-fd5578e77180","index":0,"sha256":"d3dfe0d0d3f060921a425dcc86fe338c8b8786d4c70f12076009d88dc314a9ab"}"#;
        assert_eq!(
            q.accept("a", part, 201, part_receipt).unwrap(),
            Outcome::More
        );
        let finish = q.next("a").unwrap();
        let final_receipt=br#"{"id":"db54e2b0-708d-4074-bab8-fd5578e77180","sha256":"6f88330e0e2d7cb085d615e57f77e6bea1d62b6f2b0dc502c7d25187959ded31"}"#;
        assert_eq!(
            q.accept("a", finish, 200, final_receipt).unwrap(),
            Outcome::Retired
        );
    }

    #[test]
    fn crash_uses_durable_time_including_silent_samples() {
        for (ms, has_voice, keep) in [
            (2999, true, false),
            (3000, true, true),
            (10000, false, false),
        ] {
            let d = tempfile::tempdir().unwrap();
            let root = d.path();
            let mut draft = start(root);
            if has_voice {
                draft.voice(0, &[0; 17], ms).unwrap();
            }
            draft.mode(true, ms).unwrap();
            draft.begin_edit().unwrap();
            draft.replace(ms, "erase".into()).unwrap();
            draft.begin_edit().unwrap();
            draft.replace(ms, String::new()).unwrap();
            drop(draft);
            recover(root).unwrap();
            assert_eq!(pending(root).unwrap().len(), usize::from(keep));
            if keep {
                let q = only(root);
                let r = q.next("a").unwrap();
                let part: Value = serde_json::from_slice(&r.bytes).unwrap();
                let data = STANDARD
                    .decode(part["items"][0]["data"].as_str().unwrap())
                    .unwrap();
                assert_eq!(&data[..4], b"RIFF");
                assert_eq!(&data[44..78], &[0; 34]);
                assert_eq!(ack(&q, r), Outcome::More);
                let r = q.next("a").unwrap();
                let part: Value = serde_json::from_slice(&r.bytes).unwrap();
                let data = STANDARD
                    .decode(part["items"][0]["data"].as_str().unwrap())
                    .unwrap();
                assert_eq!(
                    serde_json::from_slice::<Value>(&data).unwrap(),
                    json!({"typing_ms":[[3000,3000]],"text":""})
                );
                assert_eq!(ack(&q, r), Outcome::More);
                let finish: Value = serde_json::from_slice(&q.next("a").unwrap().bytes).unwrap();
                assert_eq!(finish["duration_ms"], ms);
                assert_eq!(finish["opened_at"], TIME);
            }
        }
    }

    #[test]
    fn interrupted_replacement_never_delivers_an_older_string() {
        let d = tempfile::tempdir().unwrap();
        let mut draft = start(d.path());
        draft.mode(true, 1).unwrap();
        draft.begin_edit().unwrap();
        draft.replace(2, "erase".into()).unwrap();
        draft.begin_edit().unwrap();
        fs::create_dir(draft.dir.join("snapshot.new")).unwrap();
        assert!(draft.replace(3, String::new()).is_err());
        drop(draft);
        assert!(recover(d.path()).is_err());
        assert!(pending(d.path()).unwrap().is_empty());
    }

    #[test]
    fn long_writing_and_lost_finish_across_pairings() {
        let d = tempfile::tempdir().unwrap();
        let mut draft = start(d.path());
        draft.mode(true, 10).unwrap();
        draft.begin_edit().unwrap();
        let text = "🌱".repeat(WRITING / 4);
        draft.replace(11, text.clone()).unwrap();
        draft.close(12).unwrap();
        let q = only(d.path());
        let mut sum = Sha256::new();
        let mut joined = Vec::new();
        for i in 0..2 {
            let r = q.next("a").unwrap();
            assert_eq!(r.index, Some(i));
            assert!(r.bytes.len() < MAX_PART);
            sum.update(Sha256::digest(&r.bytes));
            let part: Value = serde_json::from_slice(&r.bytes).unwrap();
            joined.extend(
                STANDARD
                    .decode(part["items"][0]["data"].as_str().unwrap())
                    .unwrap(),
            );
            assert_eq!(ack(&q, r), Outcome::More);
        }
        assert_eq!(
            serde_json::from_slice::<Value>(&joined).unwrap(),
            json!({"typing_ms":[[10,12]],"text":text})
        );
        let lost = q.next("a").unwrap();
        assert!(lost.index.is_none());
        let body: Value = serde_json::from_slice(&lost.bytes).unwrap();
        assert_eq!(body["parts_sha256"], format!("{:x}", sum.finalize()));
        let q = only(d.path());
        assert_eq!(q.next("a").unwrap().bytes, lost.bytes);
        assert_eq!(q.next("b").unwrap().index, Some(0));
        assert!(q.accept("b", lost, 201, b"{}").is_err());
        for _ in 0..2 {
            assert_eq!(ack(&q, q.next("b").unwrap()), Outcome::More);
        }
        assert_eq!(ack(&q, q.next("b").unwrap()), Outcome::Retired);
        recover(d.path()).unwrap();
        assert!(pending(d.path()).unwrap().is_empty());
    }

    #[test]
    fn conflict_holds_one_glow_across_restart_and_new_pair_restarts_at_zero() {
        let d = tempfile::tempdir().unwrap();
        let mut draft = start(d.path());
        draft.voice(0, &[1; 32], 2).unwrap();
        draft.close(3000).unwrap();
        let q = only(d.path());
        assert_eq!(ack(&q, q.next("a").unwrap()), Outcome::More);
        assert_eq!(
            q.accept(
                "a",
                q.next("a").unwrap(),
                409,
                br#"{"reason_code":"glow_conflict"}"#
            )
            .unwrap(),
            Outcome::Conflict
        );
        recover(d.path()).unwrap();
        let q = only(d.path());
        assert!(q.conflict("a"));
        assert!(q.next("a").is_err());
        assert!(!q.conflict("b"));
        assert_eq!(q.next("b").unwrap().index, Some(0));
    }

    #[test]
    fn validates_receipts_and_local_bytes() {
        let d = tempfile::tempdir().unwrap();
        let mut draft = start(d.path());
        draft.voice(0, &vec![-1; 960_000], 60_000).unwrap();
        draft.close(60_000).unwrap();
        let q = only(d.path());
        let r = q.next("a").unwrap();
        let h = digest(&r.bytes);
        for (status, id, index, hash) in [
            (202, ID, 0, h.as_str()),
            (200, "wrong", 0, &h),
            (201, ID, 1, &h),
            (201, ID, 0, "wrong"),
        ] {
            let reply = json!({"id":id,"index":index,"sha256":hash});
            assert_eq!(
                q.accept(
                    "a",
                    q.next("a").unwrap(),
                    status,
                    &serde_json::to_vec(&reply).unwrap()
                )
                .unwrap(),
                Outcome::Retry
            );
        }
        assert_eq!(ack(&q, r), Outcome::More);
        assert_eq!(
            q.accept(
                "a",
                q.next("a").unwrap(),
                409,
                br#"{"error":"incomplete","detail":"missing","reason_code":"glow_incomplete"}"#
            )
            .unwrap(),
            Outcome::Retry
        );
        assert_eq!(q.next("a").unwrap().index, Some(0));
        fs::write(q.dir.join("0.part"), b"x").unwrap();
        assert!(q.next("a").is_err());
    }
}
