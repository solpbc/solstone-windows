// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Screen H.264 encoder seam.
//!
//! The Windows implementation owns the Media Foundation sink-writer worker; the
//! non-Windows implementation is an inert compile-time stub.

/// Double-buffered NV12 storage owned by an active segment (`SegmentState`) so
/// consecutive frames alternate between two backing `Vec<u8>` buffers with zero
/// steady-state heap reallocations, while dropping the segment releases both
/// buffers when capture pauses or stops.
#[derive(Default)]
#[cfg_attr(not(windows), allow(dead_code))]
struct Nv12DoubleBuffer {
    pending: Option<Vec<u8>>,
    spare: Vec<u8>,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Nv12DoubleBuffer {
    /// Convert `frame` into `spare`, submit `pending` if `emit_prev` is true
    /// (leaving `pending` untouched if `submit` returns `Err`), then swap the
    /// submitted buffer back into `spare` and install the new frame as `pending`.
    fn push_frame<F>(
        &mut self,
        frame: &observer_model::ScreenFrame,
        emit_prev: bool,
        submit: F,
    ) -> Result<(), observer_model::EncoderError>
    where
        F: FnOnce(&[u8]) -> Result<(), observer_model::EncoderError>,
    {
        observer_nv12::rgba_or_bgra_to_nv12_into(frame, &mut self.spare).map_err(|error| {
            observer_model::EncoderError::new(
                observer_model::EncoderErrorKind::EncodeFailed,
                format!("NV12 conversion failed: {error}"),
            )
        })?;

        if emit_prev {
            let prev = self
                .pending
                .as_deref()
                .expect("pending nv12 present when push emits");
            submit(prev)?;
        }

        let next = std::mem::take(&mut self.spare);
        if let Some(old) = self.pending.replace(next) {
            self.spare = old;
        }
        Ok(())
    }

    /// Submit the final pending frame if present, leaving `pending` untouched
    /// if `submit` returns `Err` and recycling it back into `spare` on `Ok`.
    fn flush_pending<F>(&mut self, submit: F) -> Result<(), observer_model::EncoderError>
    where
        F: FnOnce(&[u8]) -> Result<(), observer_model::EncoderError>,
    {
        if let Some(prev) = self.pending.as_deref() {
            submit(prev)?;
            if let Some(done) = self.pending.take() {
                self.spare = done;
            }
        }
        Ok(())
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod imp {
    use std::os::windows::ffi::OsStrExt;
    use std::path::PathBuf;
    use std::ptr;
    use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
    use std::sync::{mpsc, Arc, Mutex};
    use std::thread::{self, JoinHandle};

    use observer_model::{
        EncoderConfig, EncoderError, EncoderErrorKind, EncoderHealth, ScreenEncoder, ScreenFrame,
        SCREEN_FILE_NAME,
    };
    use observer_sample_timing::{SampleTimer, MIN_SAMPLE_DURATION_100NS};
    use observer_segment::DEFAULT_SEGMENT_SECS;
    use windows::core::{Interface, GUID, HRESULT, PCWSTR, VARIANT};
    use windows::Win32::Media::MediaFoundation::{
        eAVEncCommonRateControlMode_Quality, eAVEncH264VProfile_High, CODECAPI_AVEncCommonQuality,
        CODECAPI_AVEncCommonRateControlMode, CODECAPI_AVEncMPVGOPSize, ICodecAPI, IMFAttributes,
        IMFMediaType, IMFSinkWriter, MFCreateAttributes, MFCreateMediaType, MFCreateMemoryBuffer,
        MFCreateSample, MFCreateSinkWriterFromURL, MFMediaType_Video, MFShutdown, MFStartup,
        MFTranscodeContainerType_MPEG4, MFVideoFormat_H264, MFVideoFormat_NV12,
        MFVideoInterlace_Progressive, MFSTARTUP_FULL, MF_E_DXGI_DEVICE_NOT_INITIALIZED,
        MF_E_DXGI_NEW_VIDEO_DEVICE, MF_E_HW_MFT_FAILED_START_STREAMING, MF_E_NEW_VIDEO_DEVICE,
        MF_MT_AVG_BITRATE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_INTERLACE_MODE,
        MF_MT_MAJOR_TYPE, MF_MT_MPEG2_PROFILE, MF_MT_PIXEL_ASPECT_RATIO, MF_MT_SUBTYPE,
        MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, MF_SINK_WRITER_DISABLE_THROTTLING,
        MF_TRANSCODE_CONTAINERTYPE, MF_VERSION,
    };
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

    const PARTIAL_SUFFIX: &str = ".partial";
    /// Bound queued RGBA frames to about 33 MB at 1080p. When full, drop newest:
    /// at ~1 fps that sheds about one second of video with no reorder machinery.
    const ENCODE_QUEUE_DEPTH: usize = 4;
    const DXGI_ERROR_DEVICE_REMOVED: HRESULT = HRESULT(0x887A0005_u32 as i32);
    const GUID_NULL: GUID = GUID::from_u128(0);

    pub struct MfScreenEncoder {
        tx: mpsc::SyncSender<EncoderCommand>,
        worker: Option<JoinHandle<()>>,
        accounting: Arc<Accounting>,
        cached: Mutex<Option<CachedOpen>>,
    }

    struct CachedOpen {
        width: u32,
        height: u32,
    }

    #[derive(Default)]
    struct Accounting {
        frames_consumed: AtomicU64,
        frames_dropped: AtomicU64,
        samples_written: AtomicU64,
        clamp_events: AtomicU64,
        last_end_100ns: AtomicI64,
        last_error: Mutex<Option<String>>,
    }

    impl Accounting {
        fn clear_error(&self) {
            if let Ok(mut last_error) = self.last_error.lock() {
                *last_error = None;
            }
        }

        fn set_error(&self, detail: impl Into<String>) {
            if let Ok(mut last_error) = self.last_error.lock() {
                *last_error = Some(detail.into());
            }
        }

        fn last_error(&self) -> Option<String> {
            self.last_error.lock().ok().and_then(|error| error.clone())
        }

        fn health(&self) -> EncoderHealth {
            EncoderHealth {
                frames_consumed: self.frames_consumed.load(Ordering::Relaxed),
                frames_dropped: self.frames_dropped.load(Ordering::Relaxed),
                samples_written: self.samples_written.load(Ordering::Relaxed),
                clamp_events: self.clamp_events.load(Ordering::Relaxed),
                last_error: self.last_error(),
            }
        }
    }

    enum EncoderCommand {
        Open {
            dir: String,
            config: EncoderConfig,
            ack: mpsc::Sender<Result<(), EncoderError>>,
        },
        EncodeFrame(ScreenFrame),
        Finalize {
            ack: mpsc::Sender<Result<(), EncoderError>>,
        },
        Shutdown,
    }

    struct SegmentState {
        dir: PathBuf,
        config: EncoderConfig,
        writer: Option<ActiveWriter>,
        timer: Option<SampleTimer>,
        buffers: super::Nv12DoubleBuffer,
        failure: Option<EncoderError>,
    }

    struct ActiveWriter {
        writer: IMFSinkWriter,
        stream_index: u32,
        partial_path: PathBuf,
        final_path: PathBuf,
    }

    struct MfRuntime;

    impl Default for MfScreenEncoder {
        fn default() -> Self {
            Self::new()
        }
    }

    impl MfScreenEncoder {
        pub fn new() -> Self {
            let accounting = Arc::new(Accounting::default());
            let (tx, rx) = mpsc::sync_channel(ENCODE_QUEUE_DEPTH);
            let worker_accounting = Arc::clone(&accounting);
            let worker = thread::spawn(move || worker_loop(rx, worker_accounting));
            Self {
                tx,
                worker: Some(worker),
                accounting,
                cached: Mutex::new(None),
            }
        }

        fn worker_stopped_error() -> EncoderError {
            EncoderError::new(EncoderErrorKind::WorkerStopped, "encoder worker stopped")
        }

        fn send_rpc(
            &self,
            make: impl FnOnce(mpsc::Sender<Result<(), EncoderError>>) -> EncoderCommand,
        ) -> Result<(), EncoderError> {
            let (ack_tx, ack_rx) = mpsc::channel();
            self.tx
                .send(make(ack_tx))
                .map_err(|_| Self::worker_stopped_error())?;
            ack_rx.recv().map_err(|_| Self::worker_stopped_error())?
        }
    }

    impl ScreenEncoder for MfScreenEncoder {
        fn open(&mut self, dir: &str, width: u32, height: u32) -> Result<(), EncoderError> {
            let config = EncoderConfig::for_frame_size(width, height);
            self.send_rpc(|ack| EncoderCommand::Open {
                dir: dir.to_string(),
                config,
                ack,
            })?;
            if let Ok(mut cached) = self.cached.lock() {
                *cached = Some(CachedOpen { width, height });
            }
            self.accounting.clear_error();
            Ok(())
        }

        fn encode_frame(&mut self, frame: &ScreenFrame) -> Result<(), EncoderError> {
            self.accounting
                .frames_consumed
                .fetch_add(1, Ordering::Relaxed);

            let dims = self
                .cached
                .lock()
                .ok()
                .and_then(|cached| cached.as_ref().map(|cached| (cached.width, cached.height)));
            let Some((width, height)) = dims else {
                let error = EncoderError::new(EncoderErrorKind::EncodeFailed, "encoder not open");
                self.accounting.set_error(error.detail.clone());
                return Err(error);
            };
            if frame.width != width || frame.height != height {
                let error = EncoderError::new(
                    EncoderErrorKind::InvalidFrameDimensions,
                    format!(
                        "frame dimensions {}x{} do not match opened {}x{}",
                        frame.width, frame.height, width, height
                    ),
                );
                self.accounting.set_error(error.detail.clone());
                return Err(error);
            }

            match self.tx.try_send(EncoderCommand::EncodeFrame(frame.clone())) {
                Ok(()) => Ok(()),
                Err(mpsc::TrySendError::Full(_)) => {
                    self.accounting
                        .frames_dropped
                        .fetch_add(1, Ordering::Relaxed);
                    Ok(())
                }
                Err(mpsc::TrySendError::Disconnected(_)) => {
                    let error = Self::worker_stopped_error();
                    self.accounting.set_error(error.detail.clone());
                    Err(error)
                }
            }
        }

        fn finalize(&mut self) -> Result<(), EncoderError> {
            let result = self.send_rpc(|ack| EncoderCommand::Finalize { ack });
            if let Ok(mut cached) = self.cached.lock() {
                *cached = None;
            }
            result
        }

        fn frames_consumed(&self) -> u64 {
            self.accounting.frames_consumed.load(Ordering::Relaxed)
        }

        fn samples_written(&self) -> u64 {
            self.accounting.samples_written.load(Ordering::Relaxed)
        }

        fn video_end_secs(&self) -> Option<f64> {
            let end = self.accounting.last_end_100ns.load(Ordering::Relaxed);
            if end > 0 {
                Some(end as f64 / 10_000_000.0)
            } else {
                None
            }
        }

        fn last_error(&self) -> Option<String> {
            self.accounting.last_error()
        }

        fn clear_error(&mut self) {
            self.accounting.clear_error();
        }

        fn health(&self) -> EncoderHealth {
            self.accounting.health()
        }
    }

    impl Drop for MfScreenEncoder {
        fn drop(&mut self) {
            let _ = self.tx.send(EncoderCommand::Shutdown);
            if let Some(worker) = self.worker.take() {
                let _ = worker.join();
            }
        }
    }

    fn worker_loop(rx: mpsc::Receiver<EncoderCommand>, accounting: Arc<Accounting>) {
        let runtime = match MfRuntime::new() {
            Ok(runtime) => Some(runtime),
            Err(error) => {
                accounting.set_error(error.detail.clone());
                None
            }
        };
        let mut segment: Option<SegmentState> = None;

        while let Ok(command) = rx.recv() {
            match command {
                EncoderCommand::Open { dir, config, ack } => {
                    let result = if runtime.is_some() {
                        segment = Some(SegmentState {
                            dir: PathBuf::from(dir),
                            config,
                            writer: None,
                            timer: None,
                            buffers: super::Nv12DoubleBuffer::default(),
                            failure: None,
                        });
                        accounting.clear_error();
                        accounting.last_end_100ns.store(0, Ordering::Relaxed);
                        Ok(())
                    } else {
                        Err(EncoderError::new(
                            EncoderErrorKind::Unavailable,
                            "Media Foundation initialization failed",
                        ))
                    };
                    let _ = ack.send(result);
                }
                EncoderCommand::EncodeFrame(frame) => {
                    if runtime.is_some() {
                        encode_on_worker(&mut segment, frame, &accounting);
                    }
                }
                EncoderCommand::Finalize { ack } => {
                    let result = if runtime.is_some() {
                        finalize_on_worker(&mut segment, &accounting)
                    } else {
                        Err(EncoderError::new(
                            EncoderErrorKind::Unavailable,
                            "Media Foundation initialization failed",
                        ))
                    };
                    if let Err(error) = &result {
                        accounting.set_error(error.detail.clone());
                    }
                    let _ = ack.send(result);
                }
                EncoderCommand::Shutdown => {
                    if runtime.is_some() {
                        let _ = finalize_on_worker(&mut segment, &accounting);
                    }
                    break;
                }
            }
        }

        drop(runtime);
    }

    impl MfRuntime {
        fn new() -> Result<Self, EncoderError> {
            // MS Learn: CoInitializeEx + MFStartup/MFShutdown lifecycle.
            // https://learn.microsoft.com/en-us/windows/win32/api/mfapi/nf-mfapi-mfstartup
            // https://learn.microsoft.com/en-us/windows/win32/api/mfapi/nf-mfapi-mfshutdown
            unsafe {
                CoInitializeEx(None, COINIT_MULTITHREADED)
                    .ok()
                    .map_err(|error| {
                        windows_error(EncoderErrorKind::Unavailable, "CoInitializeEx", error)
                    })?;
                if let Err(error) = MFStartup(MF_VERSION, MFSTARTUP_FULL) {
                    CoUninitialize();
                    return Err(windows_error(
                        EncoderErrorKind::Unavailable,
                        "MFStartup",
                        error,
                    ));
                }
            }
            Ok(Self)
        }
    }

    impl Drop for MfRuntime {
        fn drop(&mut self) {
            unsafe {
                let _ = MFShutdown();
                CoUninitialize();
            }
        }
    }

    fn encode_on_worker(
        segment: &mut Option<SegmentState>,
        frame: ScreenFrame,
        accounting: &Accounting,
    ) {
        let Some(segment) = segment.as_mut() else {
            let error = EncoderError::new(EncoderErrorKind::EncodeFailed, "encoder not open");
            accounting.set_error(error.detail);
            return;
        };
        if segment.failure.is_some() {
            return;
        }
        if segment.writer.is_none() {
            match build_writer(segment) {
                Ok(writer) => segment.writer = Some(writer),
                Err(error) => {
                    accounting.set_error(error.detail.clone());
                    segment.failure = Some(error);
                    return;
                }
            }
        }

        if let Err(error) = write_frame(segment, &frame, accounting) {
            accounting.set_error(error.detail.clone());
            segment.failure = Some(error);
        }
    }

    fn finalize_on_worker(
        segment: &mut Option<SegmentState>,
        accounting: &Accounting,
    ) -> Result<(), EncoderError> {
        let Some(mut segment) = segment.take() else {
            return Ok(());
        };
        if let Some(error) = segment.failure.take() {
            return Err(error);
        }

        let flushed = if let Some(timer) = segment.timer.as_mut() {
            let before = timer.clamp_events();
            let sample = timer.flush(DEFAULT_SEGMENT_SECS as i64 * 10_000_000);
            let timer_last_end = timer.last_end_100ns();
            accounting
                .clamp_events
                .fetch_add(timer.clamp_events() - before, Ordering::Relaxed);
            accounting
                .last_end_100ns
                .store(timer_last_end, Ordering::Relaxed);
            sample
        } else {
            None
        };
        if let Some(sample) = flushed {
            if let Some(active) = segment.writer.as_ref() {
                segment.buffers.flush_pending(|pending| {
                    write_mf_sample(
                        active,
                        pending,
                        sample.sample_time_100ns,
                        sample.sample_duration_100ns,
                        accounting,
                    )
                })?;
            }
        }

        let Some(active) = segment.writer.take() else {
            return Ok(());
        };

        let ActiveWriter {
            writer,
            partial_path,
            final_path,
            ..
        } = active;
        unsafe {
            writer.Finalize().map_err(|error| {
                windows_error(
                    classify_hresult(error.code(), EncoderErrorKind::FinalizeFailed),
                    "IMFSinkWriter::Finalize",
                    error,
                )
            })?;
        }
        drop(writer);
        std::fs::rename(&partial_path, &final_path).map_err(|error| {
            EncoderError::new(
                EncoderErrorKind::FinalizeFailed,
                format!(
                    "rename {} -> {} failed: {error}",
                    partial_path.display(),
                    final_path.display()
                ),
            )
        })
    }

    fn build_writer(segment: &SegmentState) -> Result<ActiveWriter, EncoderError> {
        let final_path = segment.dir.join(SCREEN_FILE_NAME);
        let partial_path = segment
            .dir
            .join(format!("{SCREEN_FILE_NAME}{PARTIAL_SUFFIX}"));
        let partial_wide = wide_z(&partial_path);

        // MS Learn sink-writer path:
        // https://learn.microsoft.com/en-us/windows/win32/api/mfreadwrite/nf-mfreadwrite-mfcreatesinkwriterfromurl
        // https://learn.microsoft.com/en-us/windows/win32/medfound/tutorial--using-the-sink-writer-to-encode-video
        // CPU samples leave MF_SINK_WRITER_D3D_MANAGER unset; hardware MFTs are enabled without use-only fallback.
        let attrs = create_attributes(3)?;
        unsafe {
            // The sink writer infers the container from the URL extension UNLESS
            // MF_TRANSCODE_CONTAINERTYPE is set. Our output URL ends in `.partial`
            // (the seal-only-after-Finalize marker), which MF does not recognize —
            // without this attribute MFCreateSinkWriterFromURL returns
            // MF_E_NOT_FOUND (0xC00D36D5). Pin MPEG-4 explicitly so the `.partial`
            // name stays decoupled from container selection. (MS Learn:
            // mfreadwrite/nf-mfreadwrite-mfcreatesinkwriterfromurl — Remarks.)
            attrs
                .SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)
                .map_err(|error| {
                    windows_error(EncoderErrorKind::OpenFailed, "set container type", error)
                })?;
            attrs
                .SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)
                .map_err(|error| {
                    windows_error(
                        EncoderErrorKind::OpenFailed,
                        "set hardware transforms",
                        error,
                    )
                })?;
            attrs
                .SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)
                .map_err(|error| {
                    windows_error(
                        EncoderErrorKind::OpenFailed,
                        "set disable throttling",
                        error,
                    )
                })?;
        }

        let writer = unsafe {
            MFCreateSinkWriterFromURL(PCWSTR(partial_wide.as_ptr()), None, Some(&attrs)).map_err(
                |error| {
                    windows_error(
                        EncoderErrorKind::OpenFailed,
                        "MFCreateSinkWriterFromURL",
                        error,
                    )
                },
            )?
        };

        let output_type = output_media_type(&segment.config)?;
        let stream_index = unsafe {
            writer.AddStream(&output_type).map_err(|error| {
                windows_error(
                    EncoderErrorKind::OpenFailed,
                    "IMFSinkWriter::AddStream",
                    error,
                )
            })?
        };
        let input_type = input_media_type(&segment.config)?;
        // Pass quality-based VBR and GOP through SetInputMediaType's
        // pEncodingParameters so MFTs that read static properties during
        // initialization (including Microsoft's software H.264 encoder) leave
        // default CBR. Fall back to None if an MFT rejects encoding parameters
        // so stream open never fails.
        let enc_params = encoding_parameters(&segment.config).ok();
        unsafe {
            let set_input = match enc_params.as_ref() {
                Some(params) => writer
                    .SetInputMediaType(stream_index, &input_type, params)
                    .or_else(|_| writer.SetInputMediaType(stream_index, &input_type, None)),
                None => writer.SetInputMediaType(stream_index, &input_type, None),
            };
            set_input.map_err(|error| {
                windows_error(
                    EncoderErrorKind::OpenFailed,
                    "IMFSinkWriter::SetInputMediaType",
                    error,
                )
            })?;
        }

        // Also apply rate-control, quality, and GOP through ICodecAPI for MFTs
        // that accept them after SetInputMediaType. Each property is
        // best-effort and must not fail the stream.
        apply_codec_api_best_effort(&writer, stream_index, &segment.config);

        unsafe {
            writer.BeginWriting().map_err(|error| {
                windows_error(
                    EncoderErrorKind::OpenFailed,
                    "IMFSinkWriter::BeginWriting",
                    error,
                )
            })?;
        }

        Ok(ActiveWriter {
            writer,
            stream_index,
            partial_path,
            final_path,
        })
    }

    fn output_media_type(config: &EncoderConfig) -> Result<IMFMediaType, EncoderError> {
        let media_type = create_media_type()?;
        unsafe {
            media_type
                .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
                .map_err(|error| {
                    windows_error(EncoderErrorKind::OpenFailed, "set output major type", error)
                })?;
            media_type
                .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)
                .map_err(|error| {
                    windows_error(EncoderErrorKind::OpenFailed, "set output subtype", error)
                })?;
            media_type
                .SetUINT32(&MF_MT_AVG_BITRATE, config.bitrate)
                .map_err(|error| {
                    windows_error(EncoderErrorKind::OpenFailed, "set output bitrate", error)
                })?;
            media_type
                .SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
                .map_err(|error| {
                    windows_error(EncoderErrorKind::OpenFailed, "set output interlace", error)
                })?;
            media_type
                .SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)
                .map_err(|error| {
                    windows_error(EncoderErrorKind::OpenFailed, "set H.264 profile", error)
                })?;
            set_size(&media_type, &MF_MT_FRAME_SIZE, config.width, config.height)?;
            set_ratio(
                &media_type,
                &MF_MT_FRAME_RATE,
                config.frame_rate_num,
                config.frame_rate_den,
            )?;
            set_ratio(
                &media_type,
                &MF_MT_PIXEL_ASPECT_RATIO,
                config.pixel_aspect_num,
                config.pixel_aspect_den,
            )?;
        }
        Ok(media_type)
    }

    fn input_media_type(config: &EncoderConfig) -> Result<IMFMediaType, EncoderError> {
        let media_type = create_media_type()?;
        unsafe {
            media_type
                .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
                .map_err(|error| {
                    windows_error(EncoderErrorKind::OpenFailed, "set input major type", error)
                })?;
            media_type
                .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)
                .map_err(|error| {
                    windows_error(EncoderErrorKind::OpenFailed, "set input subtype", error)
                })?;
            media_type
                .SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
                .map_err(|error| {
                    windows_error(EncoderErrorKind::OpenFailed, "set input interlace", error)
                })?;
            set_size(&media_type, &MF_MT_FRAME_SIZE, config.width, config.height)?;
            set_ratio(
                &media_type,
                &MF_MT_FRAME_RATE,
                config.frame_rate_num,
                config.frame_rate_den,
            )?;
            set_ratio(
                &media_type,
                &MF_MT_PIXEL_ASPECT_RATIO,
                config.pixel_aspect_num,
                config.pixel_aspect_den,
            )?;
        }
        Ok(media_type)
    }

    fn write_frame(
        segment: &mut SegmentState,
        frame: &ScreenFrame,
        accounting: &Accounting,
    ) -> Result<(), EncoderError> {
        if segment.timer.is_none() {
            segment.timer = Some(SampleTimer::new(
                frame.arrival_100ns,
                MIN_SAMPLE_DURATION_100NS,
            ));
        }
        let finished = {
            let timer = segment.timer.as_mut().expect("timer just initialized");
            let before = timer.clamp_events();
            let finished = timer.push(frame.arrival_100ns);
            accounting
                .clamp_events
                .fetch_add(timer.clamp_events() - before, Ordering::Relaxed);
            finished
        };
        let active = segment
            .writer
            .as_ref()
            .expect("writer exists before write_frame");
        segment
            .buffers
            .push_frame(frame, finished.is_some(), |prev| {
                let sample = finished.expect("sample present when emit_prev is true");
                write_mf_sample(
                    active,
                    prev,
                    sample.sample_time_100ns,
                    sample.sample_duration_100ns,
                    accounting,
                )
            })
    }

    fn write_mf_sample(
        active: &ActiveWriter,
        nv12_bytes: &[u8],
        sample_time_100ns: i64,
        sample_duration_100ns: i64,
        accounting: &Accounting,
    ) -> Result<(), EncoderError> {
        let len: u32 = nv12_bytes.len().try_into().map_err(|_| {
            EncoderError::new(
                EncoderErrorKind::EncodeFailed,
                format!("NV12 buffer too large: {} bytes", nv12_bytes.len()),
            )
        })?;

        // MS Learn CPU sample path: MFCreateMemoryBuffer/MFCreateSample/WriteSample.
        // https://learn.microsoft.com/en-us/windows/win32/medfound/tutorial--using-the-sink-writer-to-encode-video
        let buffer = unsafe {
            MFCreateMemoryBuffer(len).map_err(|error| {
                windows_error(
                    EncoderErrorKind::EncodeFailed,
                    "MFCreateMemoryBuffer",
                    error,
                )
            })?
        };
        let mut dst = ptr::null_mut();
        unsafe {
            buffer.Lock(&mut dst, None, None).map_err(|error| {
                windows_error(
                    EncoderErrorKind::EncodeFailed,
                    "IMFMediaBuffer::Lock",
                    error,
                )
            })?;
            ptr::copy_nonoverlapping(nv12_bytes.as_ptr(), dst, nv12_bytes.len());
            buffer.Unlock().map_err(|error| {
                windows_error(
                    EncoderErrorKind::EncodeFailed,
                    "IMFMediaBuffer::Unlock",
                    error,
                )
            })?;
            buffer.SetCurrentLength(len).map_err(|error| {
                windows_error(
                    EncoderErrorKind::EncodeFailed,
                    "IMFMediaBuffer::SetCurrentLength",
                    error,
                )
            })?;
        }

        let sample = unsafe {
            MFCreateSample().map_err(|error| {
                windows_error(EncoderErrorKind::EncodeFailed, "MFCreateSample", error)
            })?
        };
        unsafe {
            sample.AddBuffer(&buffer).map_err(|error| {
                windows_error(
                    EncoderErrorKind::EncodeFailed,
                    "IMFSample::AddBuffer",
                    error,
                )
            })?;
            sample.SetSampleTime(sample_time_100ns).map_err(|error| {
                windows_error(
                    EncoderErrorKind::EncodeFailed,
                    "IMFSample::SetSampleTime",
                    error,
                )
            })?;
            sample
                .SetSampleDuration(sample_duration_100ns)
                .map_err(|error| {
                    windows_error(
                        EncoderErrorKind::EncodeFailed,
                        "IMFSample::SetSampleDuration",
                        error,
                    )
                })?;
            active
                .writer
                .WriteSample(active.stream_index, &sample)
                .map_err(|error| {
                    windows_error(
                        classify_hresult(error.code(), EncoderErrorKind::EncodeFailed),
                        "IMFSinkWriter::WriteSample",
                        error,
                    )
                })?;
        }
        accounting.samples_written.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    fn encoding_parameters(config: &EncoderConfig) -> Result<IMFAttributes, EncoderError> {
        let attrs = create_attributes(3)?;
        unsafe {
            if config.quality_vbr {
                attrs
                    .SetUINT32(
                        &CODECAPI_AVEncCommonRateControlMode,
                        eAVEncCommonRateControlMode_Quality.0 as u32,
                    )
                    .map_err(|error| {
                        windows_error(
                            EncoderErrorKind::OpenFailed,
                            "set rate control mode parameter",
                            error,
                        )
                    })?;
                attrs
                    .SetUINT32(&CODECAPI_AVEncCommonQuality, config.quality)
                    .map_err(|error| {
                        windows_error(EncoderErrorKind::OpenFailed, "set quality parameter", error)
                    })?;
            }
            attrs
                .SetUINT32(&CODECAPI_AVEncMPVGOPSize, config.gop_size)
                .map_err(|error| {
                    windows_error(EncoderErrorKind::OpenFailed, "set GOP parameter", error)
                })?;
        }
        Ok(attrs)
    }

    fn apply_codec_api_best_effort(
        writer: &IMFSinkWriter,
        stream_index: u32,
        config: &EncoderConfig,
    ) {
        let mut raw = ptr::null_mut();
        unsafe {
            if writer
                .GetServiceForStream(stream_index, &GUID_NULL, &ICodecAPI::IID, &mut raw)
                .is_err()
                || raw.is_null()
            {
                return;
            }
            let codec = ICodecAPI::from_raw(raw as _);
            if config.quality_vbr {
                let _ = codec.SetValue(
                    &CODECAPI_AVEncCommonRateControlMode,
                    &VARIANT::from(eAVEncCommonRateControlMode_Quality.0 as u32),
                );
                let _ =
                    codec.SetValue(&CODECAPI_AVEncCommonQuality, &VARIANT::from(config.quality));
            }
            let _ = codec.SetValue(&CODECAPI_AVEncMPVGOPSize, &VARIANT::from(config.gop_size));
        }
    }

    fn create_attributes(initial_size: u32) -> Result<IMFAttributes, EncoderError> {
        let mut attrs = None;
        unsafe {
            MFCreateAttributes(&mut attrs, initial_size).map_err(|error| {
                windows_error(EncoderErrorKind::OpenFailed, "MFCreateAttributes", error)
            })?;
        }
        attrs.ok_or_else(|| {
            EncoderError::new(
                EncoderErrorKind::OpenFailed,
                "MFCreateAttributes returned None",
            )
        })
    }

    fn create_media_type() -> Result<IMFMediaType, EncoderError> {
        unsafe {
            MFCreateMediaType().map_err(|error| {
                windows_error(EncoderErrorKind::OpenFailed, "MFCreateMediaType", error)
            })
        }
    }

    fn set_size(
        media_type: &IMFMediaType,
        key: &windows::core::GUID,
        width: u32,
        height: u32,
    ) -> Result<(), EncoderError> {
        set_u64(media_type, key, ((width as u64) << 32) | height as u64)
    }

    fn set_ratio(
        media_type: &IMFMediaType,
        key: &windows::core::GUID,
        numerator: u32,
        denominator: u32,
    ) -> Result<(), EncoderError> {
        set_u64(
            media_type,
            key,
            ((numerator as u64) << 32) | denominator as u64,
        )
    }

    fn set_u64(
        media_type: &IMFMediaType,
        key: &windows::core::GUID,
        value: u64,
    ) -> Result<(), EncoderError> {
        unsafe {
            media_type.SetUINT64(key, value).map_err(|error| {
                windows_error(
                    EncoderErrorKind::OpenFailed,
                    "set UINT64 media attribute",
                    error,
                )
            })
        }
    }

    fn wide_z(path: &std::path::Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain(Some(0)).collect()
    }

    fn classify_hresult(code: HRESULT, fallback: EncoderErrorKind) -> EncoderErrorKind {
        if is_device_lost(code) {
            EncoderErrorKind::DeviceLost
        } else {
            fallback
        }
    }

    fn is_device_lost(code: HRESULT) -> bool {
        matches!(
            code,
            DXGI_ERROR_DEVICE_REMOVED
                | MF_E_DXGI_DEVICE_NOT_INITIALIZED
                | MF_E_DXGI_NEW_VIDEO_DEVICE
                | MF_E_HW_MFT_FAILED_START_STREAMING
                | MF_E_NEW_VIDEO_DEVICE
        )
    }

    fn windows_error(
        kind: EncoderErrorKind,
        context: &str,
        error: windows::core::Error,
    ) -> EncoderError {
        EncoderError::new(
            kind,
            format!("{context} failed: {:?}: {error}", error.code()),
        )
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use observer_model::{ScreenEncoder, ScreenFrame, ScreenPixelFormat};
        use std::sync::{mpsc, Arc, Mutex};

        fn frame() -> ScreenFrame {
            ScreenFrame {
                seq: 0,
                arrival_100ns: 0,
                width: 2,
                height: 2,
                pixel_format: ScreenPixelFormat::Rgba8,
                pixels: Arc::from(vec![0_u8; 16]),
            }
        }

        #[test]
        fn full_encode_queue_drops_newest_and_counts_it() {
            let accounting = Arc::new(Accounting::default());
            let (tx, rx) = mpsc::sync_channel(ENCODE_QUEUE_DEPTH);
            for _ in 0..ENCODE_QUEUE_DEPTH {
                tx.send(EncoderCommand::Shutdown).unwrap();
            }
            let mut encoder = MfScreenEncoder {
                tx,
                worker: None,
                accounting,
                cached: Mutex::new(Some(CachedOpen {
                    width: 2,
                    height: 2,
                })),
            };

            encoder.encode_frame(&frame()).unwrap();

            let health = encoder.health();
            assert_eq!(health.frames_consumed, 1);
            assert_eq!(health.frames_dropped, 1);
            drop(rx);
        }

        #[test]
        fn encoding_parameters_carry_quality_vbr_and_gop() {
            let _runtime = MfRuntime::new().expect("MF runtime");
            let config = EncoderConfig::for_frame_size(1920, 1080);
            let attrs = encoding_parameters(&config).expect("encoding parameters");
            unsafe {
                assert_eq!(
                    attrs
                        .GetUINT32(&CODECAPI_AVEncCommonRateControlMode)
                        .expect("rate control mode"),
                    eAVEncCommonRateControlMode_Quality.0 as u32
                );
                assert_eq!(
                    attrs
                        .GetUINT32(&CODECAPI_AVEncCommonQuality)
                        .expect("quality"),
                    config.quality
                );
                assert_eq!(
                    attrs.GetUINT32(&CODECAPI_AVEncMPVGOPSize).expect("gop"),
                    config.gop_size
                );
            }
        }

        #[test]
        fn quality_vbr_encodes_and_finalizes_valid_mp4() {
            struct TempDirGuard(PathBuf);
            impl Drop for TempDirGuard {
                fn drop(&mut self) {
                    let _ = std::fs::remove_dir_all(&self.0);
                }
            }

            let unique = format!(
                "solstone-encode-test-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            );
            let dir = std::env::temp_dir().join(unique);
            std::fs::create_dir_all(&dir).unwrap();
            let _guard = TempDirGuard(dir.clone());

            let (width, height) = (640_u32, 360_u32);
            let mut pixels = Vec::with_capacity((width * height * 4) as usize);
            for y in 0..height {
                for x in 0..width {
                    let stripe = if ((x / 8) + (y / 8)) % 2 == 0 {
                        235_u8
                    } else {
                        24_u8
                    };
                    pixels.extend_from_slice(&[stripe, stripe, stripe, 255]);
                }
            }
            let static_pixels: Arc<[u8]> = Arc::from(pixels);

            let mut encoder = MfScreenEncoder::new();
            encoder
                .open(dir.to_str().unwrap(), width, height)
                .expect("open encoder");
            for seq in 0..3_u64 {
                let frame = ScreenFrame {
                    seq,
                    arrival_100ns: (seq as i64) * 10_000_000,
                    width,
                    height,
                    pixel_format: ScreenPixelFormat::Rgba8,
                    pixels: Arc::clone(&static_pixels),
                };
                encoder.encode_frame(&frame).expect("encode frame");
            }
            encoder.finalize().expect("finalize segment");

            let final_path = dir.join(SCREEN_FILE_NAME);
            let partial_path = dir.join(format!("{SCREEN_FILE_NAME}{PARTIAL_SUFFIX}"));
            assert!(final_path.exists(), "final MP4 should exist");
            assert!(!partial_path.exists(), "partial marker should be renamed");
            let bytes = std::fs::read(&final_path).unwrap();
            assert!(
                bytes.len() > 1024 && bytes.windows(4).any(|w| w == b"ftyp"),
                "encoded file should be a non-empty MP4 (len={})",
                bytes.len()
            );
            // Under 1 Mbps CBR at 1 fps, 3 frames of 640x360 would inflate to ~375 KB.
            // Under quality-based VBR, 3 static frames stay well under 150 KB.
            assert!(
                bytes.len() < 150_000,
                "static quality-VBR segment should not inflate like 1 Mbps CBR (len={})",
                bytes.len()
            );
            assert_eq!(encoder.samples_written(), 3);
            assert_eq!(encoder.last_error(), None);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use observer_model::{EncoderError, EncoderHealth, ScreenEncoder, ScreenFrame};

    /// Inert non-Windows stub: records no file and produces no samples.
    #[derive(Debug, Default)]
    pub struct MfScreenEncoder;

    impl MfScreenEncoder {
        pub fn new() -> Self {
            Self
        }
    }

    impl ScreenEncoder for MfScreenEncoder {
        fn open(&mut self, _dir: &str, _width: u32, _height: u32) -> Result<(), EncoderError> {
            Ok(())
        }

        fn encode_frame(&mut self, _frame: &ScreenFrame) -> Result<(), EncoderError> {
            Ok(())
        }

        fn finalize(&mut self) -> Result<(), EncoderError> {
            Ok(())
        }

        fn frames_consumed(&self) -> u64 {
            0
        }

        fn samples_written(&self) -> u64 {
            0
        }

        fn video_end_secs(&self) -> Option<f64> {
            None
        }

        fn last_error(&self) -> Option<String> {
            None
        }

        fn health(&self) -> EncoderHealth {
            EncoderHealth::default()
        }
    }
}

pub use imp::MfScreenEncoder;

#[cfg(test)]
mod double_buffer_tests {
    use super::Nv12DoubleBuffer;
    use observer_model::{EncoderError, EncoderErrorKind, ScreenFrame, ScreenPixelFormat};
    use std::sync::Arc;

    fn solid_frame(seq: u64, r: u8, g: u8, b: u8) -> ScreenFrame {
        let width = 8u32;
        let height = 6u32;
        let pixels = [r, g, b, 255].repeat((width * height) as usize);
        ScreenFrame {
            seq,
            arrival_100ns: (seq as i64) * 10_000_000,
            width,
            height,
            pixel_format: ScreenPixelFormat::Rgba8,
            pixels: Arc::from(pixels),
        }
    }

    #[test]
    fn double_buffer_preserves_order_stabilizes_allocations_and_keeps_pending_on_error() {
        let frames = [
            solid_frame(0, 10, 20, 30),
            solid_frame(1, 60, 120, 180),
            solid_frame(2, 200, 50, 90),
            solid_frame(3, 250, 240, 10),
        ];
        let expected: Vec<Vec<u8>> = frames
            .iter()
            .map(|f| observer_nv12::rgba_or_bgra_to_nv12(f).unwrap().bytes)
            .collect();

        let mut db = Nv12DoubleBuffer::default();
        let mut emitted: Vec<Vec<u8>> = Vec::new();

        // Frame 0: fills pending, emits nothing.
        db.push_frame(&frames[0], false, |_| panic!("frame 0 must not emit"))
            .unwrap();
        assert!(emitted.is_empty());

        // Frame 1: emits frame 0, swaps buffers so both slots are allocated.
        db.push_frame(&frames[1], true, |bytes| {
            emitted.push(bytes.to_vec());
            Ok(())
        })
        .unwrap();
        assert_eq!(emitted, vec![expected[0].clone()]);

        // Record the two stable buffer allocations after frame 1.
        let mut stable_slots = [
            (
                db.pending.as_ref().unwrap().as_ptr(),
                db.pending.as_ref().unwrap().capacity(),
            ),
            (db.spare.as_ptr(), db.spare.capacity()),
        ];
        stable_slots.sort_by_key(|(ptr, _)| *ptr as usize);

        // Frames 2 and 3 reuse the exact two backing allocations with zero reallocs.
        for idx in 2..4 {
            db.push_frame(&frames[idx], true, |bytes| {
                emitted.push(bytes.to_vec());
                Ok(())
            })
            .unwrap();
            let mut cur_slots = [
                (
                    db.pending.as_ref().unwrap().as_ptr(),
                    db.pending.as_ref().unwrap().capacity(),
                ),
                (db.spare.as_ptr(), db.spare.capacity()),
            ];
            cur_slots.sort_by_key(|(ptr, _)| *ptr as usize);
            assert_eq!(
                cur_slots, stable_slots,
                "frame {idx} must reuse existing NV12 buffers without reallocating"
            );
        }
        assert_eq!(
            emitted,
            vec![
                expected[0].clone(),
                expected[1].clone(),
                expected[2].clone()
            ]
        );

        // Submit error during push preserves pending_nv12 (frame 3) untouched.
        let extra = solid_frame(4, 1, 2, 3);
        let err = db.push_frame(&extra, true, |_| {
            Err(EncoderError::new(
                EncoderErrorKind::EncodeFailed,
                "injected failure",
            ))
        });
        assert!(err.is_err());
        assert_eq!(db.pending.as_deref(), Some(expected[3].as_slice()));

        // Submit error during flush also leaves pending_nv12 intact.
        let flush_err = db.flush_pending(|_| {
            Err(EncoderError::new(
                EncoderErrorKind::EncodeFailed,
                "flush failure",
            ))
        });
        assert!(flush_err.is_err());
        assert_eq!(db.pending.as_deref(), Some(expected[3].as_slice()));

        // Final flush emits frame 3 cleanly.
        db.flush_pending(|bytes| {
            emitted.push(bytes.to_vec());
            Ok(())
        })
        .unwrap();
        assert_eq!(emitted, expected);
        assert!(db.pending.is_none());
    }
}
