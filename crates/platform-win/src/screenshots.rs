// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The computer, for the screenshots source: Windows' own Screenshots folder,
//! a listing that never opens a file (so a OneDrive file that is only in the
//! cloud is never downloaded to count it), and WIC conversion to PNG for an
//! image type the journal doesn't take.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use solstone_folder_sync::files as folder_sync;

use observer_model::LocalOffset;
use screenshots_source::{ConvertError, ListError, Listed, Platform};

const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;

/// The screenshots source's view of this computer.
#[derive(Debug, Default)]
pub struct WindowsScreenshots;

use screenshots_source::privacy::{History, Moment};

pub fn private_intervals() -> &'static History {
    static HISTORY: std::sync::OnceLock<History> = std::sync::OnceLock::new();
    HISTORY.get_or_init(|| {
        let ms = WindowsScreenshots.now_ms();
        let offset_s = WindowsScreenshots
            .offset_at(ms.div_euclid(1000))
            .unwrap_or_default();
        History::open(&crate::local_data_root(), Moment { ms, offset_s })
    })
}

impl Platform for WindowsScreenshots {
    fn private_intervals(&self) -> Option<&History> {
        Some(private_intervals())
    }

    fn now_ms(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
            .unwrap_or(0)
    }

    fn offset_at(&self, secs: i64) -> Option<i32> {
        let secs = u64::try_from(secs).ok()?;
        let zone = crate::WindowsLocalOffset.local_zone(secs).ok()?;
        i32::try_from(zone.utc_offset_seconds).ok()
    }

    fn own_folder(&self) -> Option<PathBuf> {
        own_folder()
    }

    fn home(&self) -> Option<PathBuf> {
        std::env::var_os("USERPROFILE").map(PathBuf::from)
    }

    fn list(&self, dir: &Path) -> Result<Vec<Listed>, ListError> {
        list_folder(dir)
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        use std::io::Read;
        // A queued cloud placeholder may have been replaced during hydration.
        let mut file = std::fs::File::open(path)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        private_intervals().check(path, &file.metadata()?)?;
        Ok(bytes)
    }

    fn read_for_scan(&self, path: &Path) -> io::Result<Vec<u8>> {
        folder_sync::read_local(path)
    }

    fn to_png(&self, bytes: &[u8]) -> Result<Vec<u8>, ConvertError> {
        to_png(bytes)
    }
}

/// The top level of a folder. Each entry's facts come from the directory
/// listing itself, so no file is opened.
pub fn list_folder(dir: &Path) -> Result<Vec<Listed>, ListError> {
    let mut listed = Vec::new();
    folder_sync::visit_directory(dir, |entry| {
        let Some(name) = entry.file_name().into_string().ok() else {
            return Ok(());
        };
        // On Windows this is the enumeration's own record, not an open.
        let meta = entry.metadata()?;
        let attributes = attributes(&meta);
        listed.push(Listed {
            path: entry.path(),
            name,
            size: meta.len(),
            modified_ms: meta.modified().map(millis).unwrap_or(0),
            created_ms: meta.created().ok().map(millis),
            regular: meta.file_type().is_file(),
            hidden: attributes & FILE_ATTRIBUTE_HIDDEN != 0,
            system: attributes & FILE_ATTRIBUTE_SYSTEM != 0,
            cloud_only: folder_sync::is_placeholder(&meta),
        });
        Ok(())
    })
    .map_err(|error| match error {
        folder_sync::ListingError::Missing => ListError::Missing,
        folder_sync::ListingError::Incomplete(_) => ListError::Unreadable,
    })?;
    Ok(listed)
}

fn millis(at: SystemTime) -> i64 {
    at.duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

#[cfg(windows)]
fn attributes(meta: &std::fs::Metadata) -> u32 {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes()
}

#[cfg(not(windows))]
fn attributes(_meta: &std::fs::Metadata) -> u32 {
    0
}

/// Windows' own Screenshots folder, resolved without checking it exists: a
/// PC that has never saved a screenshot has the path and no folder yet.
#[cfg(windows)]
pub fn own_folder() -> Option<PathBuf> {
    known_folder(&windows::Win32::UI::Shell::FOLDERID_Screenshots)
}
#[cfg(windows)]
pub fn downloads_folder() -> Option<PathBuf> {
    known_folder(&windows::Win32::UI::Shell::FOLDERID_Downloads)
}
#[cfg(windows)]
fn known_folder(id: &windows::core::GUID) -> Option<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{SHGetKnownFolderPath, KF_FLAG_DONT_VERIFY};

    // SAFETY: the GUID is a static constant; the returned string is a
    // CoTaskMem allocation owned by this call, copied out and then freed.
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, HANDLE::default()).ok()?;
        let resolved = PathBuf::from(OsString::from_wide(path.as_wide()));
        CoTaskMemFree(Some(path.0 as *const std::ffi::c_void));
        (!resolved.as_os_str().is_empty()).then_some(resolved)
    }
}

#[cfg(not(windows))]
pub fn own_folder() -> Option<PathBuf> {
    None
}

/// Convert one image to PNG through WIC: the first frame, at its own size and
/// resolution, with its ICC colour profile, the XMP the system's PNG encoder
/// takes, and the source's EXIF in an `eXIf` chunk. A type with no decoder here is undecodable.
pub fn to_png(bytes: &[u8]) -> Result<Vec<u8>, ConvertError> {
    to_png_with_limits(bytes, u64::MAX, u64::MAX)
}

#[cfg(windows)]
pub(crate) fn to_png_with_limits(
    bytes: &[u8],
    max_pixels: u64,
    max_bytes: u64,
) -> Result<Vec<u8>, ConvertError> {
    use windows::core::{Interface, GUID, PROPVARIANT};
    use windows::Win32::Foundation::WINCODEC_ERR_COMPONENTNOTFOUND;
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat1bppIndexed,
        GUID_WICPixelFormat2bppIndexed, GUID_WICPixelFormat32bppBGRA,
        GUID_WICPixelFormat4bppIndexed, GUID_WICPixelFormat8bppIndexed, IWICBitmapFrameEncode,
        IWICBitmapSource, IWICColorContext, IWICImagingFactory, WICBitmapDitherTypeNone,
        WICBitmapEncoderNoCache, WICBitmapPaletteTypeCustom, WICColorContextProfile,
        WICDecodeMetadataCacheOnDemand,
    };
    use windows::Win32::System::Com::StructuredStorage::{CreateStreamOnHGlobal, IPropertyBag2};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_MULTITHREADED, STREAM_SEEK_END, STREAM_SEEK_SET,
    };

    let unavailable = |_| ConvertError::Unavailable;
    // SAFETY: COM is initialised on this thread for the conversion and released
    // when `Guard` drops. Every interface is owned here; buffers passed to WIC
    // outlive the calls that read them.
    unsafe {
        let init = CoInitializeEx(None, COINIT_MULTITHREADED);
        struct Guard(bool);
        impl Drop for Guard {
            fn drop(&mut self) {
                if self.0 {
                    unsafe { CoUninitialize() };
                }
            }
        }
        let _guard = Guard(init.is_ok());

        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                .map_err(unavailable)?;
        let input = factory.CreateStream().map_err(unavailable)?;
        input.InitializeFromMemory(bytes).map_err(unavailable)?;
        let decoder = factory
            .CreateDecoderFromStream(&input, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
            .map_err(|_| ConvertError::Undecodable)?;
        let frame = decoder.GetFrame(0).map_err(|_| ConvertError::Undecodable)?;

        let output = CreateStreamOnHGlobal(None, true).map_err(unavailable)?;
        let encoder = factory
            .CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())
            .map_err(unavailable)?;
        encoder
            .Initialize(&output, WICBitmapEncoderNoCache)
            .map_err(unavailable)?;
        let mut target: Option<IWICBitmapFrameEncode> = None;
        let mut options: Option<IPropertyBag2> = None;
        encoder
            .CreateNewFrame(&mut target, &mut options)
            .map_err(unavailable)?;
        let target = target.ok_or(ConvertError::Unavailable)?;
        target.Initialize(options.as_ref()).map_err(unavailable)?;

        let (mut width, mut height) = (0u32, 0u32);
        frame
            .GetSize(&mut width, &mut height)
            .map_err(|_| ConvertError::Undecodable)?;
        if u64::from(width) * u64::from(height) > max_pixels {
            return Err(ConvertError::Undecodable);
        }
        target.SetSize(width, height).map_err(unavailable)?;
        let (mut dpi_x, mut dpi_y) = (96.0f64, 96.0f64);
        if frame.GetResolution(&mut dpi_x, &mut dpi_y).is_ok() {
            let _ = target.SetResolution(dpi_x, dpi_y);
        }

        // The colour profile, so the picture looks as it did.
        let mut count = 0u32;
        if frame.GetColorContexts(&mut [], &mut count).is_ok() && count > 0 {
            let mut contexts: Vec<Option<IWICColorContext>> = (0..count)
                .map(|_| factory.CreateColorContext().ok())
                .collect();
            if contexts.iter().all(Option::is_some)
                && frame.GetColorContexts(&mut contexts, &mut count).is_ok()
            {
                let profiles: Vec<Option<IWICColorContext>> = contexts
                    .into_iter()
                    .flatten()
                    .filter(|c| c.GetType().is_ok_and(|t| t == WICColorContextProfile))
                    .take(1)
                    .map(Some)
                    .collect();
                if !profiles.is_empty() {
                    let _ = target.SetColorContexts(&profiles);
                }
            }
        }

        // EXIF and XMP, block by block, where the PNG encoder takes them.
        if let (Ok(reader), Ok(writer)) = (
            frame.GetMetadataQueryReader(),
            target.GetMetadataQueryWriter(),
        ) {
            for (from, to) in [
                ("/xmp", "/xmp"),
                ("/ifd/xmp", "/xmp"),
                ("/ifd", "/ifd"),
                ("/ifd/exif", "/ifd/exif"),
            ] {
                let mut value = PROPVARIANT::default();
                if reader
                    .GetMetadataByName(&windows::core::HSTRING::from(from), &mut value)
                    .is_err()
                {
                    continue;
                }
                let Ok(unknown) = windows::core::IUnknown::try_from(&value) else {
                    continue;
                };
                let Ok(block) =
                    unknown.cast::<windows::Win32::Graphics::Imaging::IWICMetadataQueryReader>()
                else {
                    continue;
                };
                let Ok(copy) = factory.CreateQueryWriterFromReader(&block, std::ptr::null()) else {
                    continue;
                };
                let Ok(copy) = copy.cast::<windows::core::IUnknown>() else {
                    continue;
                };
                let value = PROPVARIANT::from(copy);
                let _ = writer.SetMetadataByName(&windows::core::HSTRING::from(to), &value);
            }
        }

        let source_format: GUID = frame
            .GetPixelFormat()
            .map_err(|_| ConvertError::Undecodable)?;
        let indexed = [
            GUID_WICPixelFormat1bppIndexed,
            GUID_WICPixelFormat2bppIndexed,
            GUID_WICPixelFormat4bppIndexed,
            GUID_WICPixelFormat8bppIndexed,
        ]
        .contains(&source_format);
        let mut format = if indexed {
            GUID_WICPixelFormat32bppBGRA
        } else {
            source_format
        };
        target.SetPixelFormat(&mut format).map_err(unavailable)?;
        let source: IWICBitmapSource = if format == source_format {
            frame.cast().map_err(unavailable)?
        } else {
            let converter = factory.CreateFormatConverter().map_err(unavailable)?;
            converter
                .Initialize(
                    &frame,
                    &format,
                    WICBitmapDitherTypeNone,
                    None,
                    0.0,
                    WICBitmapPaletteTypeCustom,
                )
                .map_err(|_| ConvertError::Undecodable)?;
            converter.cast().map_err(unavailable)?
        };
        target
            .WriteSource(&source, std::ptr::null())
            .map_err(|error| {
                if error.code() == WINCODEC_ERR_COMPONENTNOTFOUND {
                    ConvertError::Undecodable
                } else {
                    ConvertError::Unavailable
                }
            })?;
        target.Commit().map_err(unavailable)?;
        encoder.Commit().map_err(unavailable)?;

        let mut size = 0u64;
        output
            .Seek(0, STREAM_SEEK_END, Some(&mut size))
            .map_err(unavailable)?;
        output.Seek(0, STREAM_SEEK_SET, None).map_err(unavailable)?;
        if size > max_bytes {
            return Err(ConvertError::Undecodable);
        }
        let size = usize::try_from(size).map_err(|_| ConvertError::Unavailable)?;
        let mut png = vec![0u8; size];
        let mut filled = 0usize;
        while filled < size {
            let mut read = 0u32;
            let chunk = u32::try_from(size - filled).unwrap_or(u32::MAX);
            output
                .Read(png[filled..].as_mut_ptr().cast(), chunk, Some(&mut read))
                .ok()
                .map_err(unavailable)?;
            if read == 0 {
                return Err(ConvertError::Unavailable);
            }
            filled += read as usize;
        }
        // WIC's PNG encoder writes no eXIf, so the source's EXIF goes in here.
        Ok(screenshots_source::exif::carry_exif(bytes, png))
    }
}

#[cfg(not(windows))]
pub(crate) fn to_png_with_limits(
    _bytes: &[u8],
    _max_pixels: u64,
    _max_bytes: u64,
) -> Result<Vec<u8>, ConvertError> {
    Err(ConvertError::Unavailable)
}

/// Convert one photo (such as HEIC/HEIF) to JPEG through WIC: the first frame,
/// converted to a JPEG-compatible pixel format, encoded at quality 0.92 with
/// its ICC colour profile, and the source's EXIF written into an `APP1`
/// segment. Returns `ConvertError::Undecodable` when no codec on this PC can
/// decode the input (for example when Windows HEIF Image Extensions are not
/// installed or the file is damaged).
pub fn to_jpeg(bytes: &[u8]) -> Result<Vec<u8>, ConvertError> {
    to_jpeg_with_limits(bytes, u64::MAX, u64::MAX)
}

#[cfg(windows)]
pub(crate) fn to_jpeg_with_limits(
    bytes: &[u8],
    max_pixels: u64,
    max_bytes: u64,
) -> Result<Vec<u8>, ConvertError> {
    use windows::core::{Interface, GUID, HSTRING, PWSTR, VARIANT};
    use windows::Win32::Foundation::WINCODEC_ERR_COMPONENTNOTFOUND;
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_ContainerFormatJpeg, GUID_WICPixelFormat24bppBGR,
        GUID_WICPixelFormat8bppGray, IWICBitmapFrameEncode, IWICBitmapSource, IWICColorContext,
        IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapEncoderNoCache,
        WICBitmapPaletteTypeCustom, WICColorContextProfile, WICDecodeMetadataCacheOnDemand,
    };
    use windows::Win32::System::Com::StructuredStorage::{
        CreateStreamOnHGlobal, IPropertyBag2, PROPBAG2,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_MULTITHREADED, STREAM_SEEK_END, STREAM_SEEK_SET,
    };

    let unavailable = |_| ConvertError::Unavailable;
    // SAFETY: COM is initialised on this thread for the conversion and released
    // when `Guard` drops. Every interface is owned here; buffers passed to WIC
    // outlive the calls that read them.
    unsafe {
        let init = CoInitializeEx(None, COINIT_MULTITHREADED);
        struct Guard(bool);
        impl Drop for Guard {
            fn drop(&mut self) {
                if self.0 {
                    unsafe { CoUninitialize() };
                }
            }
        }
        let _guard = Guard(init.is_ok());

        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                .map_err(unavailable)?;
        let input = factory.CreateStream().map_err(unavailable)?;
        input.InitializeFromMemory(bytes).map_err(unavailable)?;
        let decoder = factory
            .CreateDecoderFromStream(&input, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
            .map_err(|_| ConvertError::Undecodable)?;
        let frame = decoder.GetFrame(0).map_err(|_| ConvertError::Undecodable)?;

        let output = CreateStreamOnHGlobal(None, true).map_err(unavailable)?;
        let encoder = factory
            .CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())
            .map_err(unavailable)?;
        encoder
            .Initialize(&output, WICBitmapEncoderNoCache)
            .map_err(unavailable)?;
        let mut target: Option<IWICBitmapFrameEncode> = None;
        let mut options: Option<IPropertyBag2> = None;
        encoder
            .CreateNewFrame(&mut target, &mut options)
            .map_err(unavailable)?;
        let target = target.ok_or(ConvertError::Unavailable)?;
        if let Some(bag) = options.as_ref() {
            let mut prop_name: Vec<u16> = HSTRING::from("ImageQuality")
                .as_wide()
                .iter()
                .copied()
                .chain(std::iter::once(0))
                .collect();
            let prop = PROPBAG2 {
                pstrName: PWSTR(prop_name.as_mut_ptr()),
                ..Default::default()
            };
            let quality = VARIANT::from(0.92f32);
            let _ = bag.Write(1, &prop, &quality);
        }
        target.Initialize(options.as_ref()).map_err(unavailable)?;

        let (mut width, mut height) = (0u32, 0u32);
        frame
            .GetSize(&mut width, &mut height)
            .map_err(|_| ConvertError::Undecodable)?;
        if u64::from(width) * u64::from(height) > max_pixels {
            return Err(ConvertError::Undecodable);
        }
        target.SetSize(width, height).map_err(unavailable)?;
        let (mut dpi_x, mut dpi_y) = (96.0f64, 96.0f64);
        if frame.GetResolution(&mut dpi_x, &mut dpi_y).is_ok() {
            let _ = target.SetResolution(dpi_x, dpi_y);
        }

        // Preserve the colour profile when present.
        let mut count = 0u32;
        if frame.GetColorContexts(&mut [], &mut count).is_ok() && count > 0 {
            let mut contexts: Vec<Option<IWICColorContext>> = (0..count)
                .map(|_| factory.CreateColorContext().ok())
                .collect();
            if contexts.iter().all(Option::is_some)
                && frame.GetColorContexts(&mut contexts, &mut count).is_ok()
            {
                let profiles: Vec<Option<IWICColorContext>> = contexts
                    .into_iter()
                    .flatten()
                    .filter(|c| c.GetType().is_ok_and(|t| t == WICColorContextProfile))
                    .take(1)
                    .map(Some)
                    .collect();
                if !profiles.is_empty() {
                    let _ = target.SetColorContexts(&profiles);
                }
            }
        }

        let source_format: GUID = frame
            .GetPixelFormat()
            .map_err(|_| ConvertError::Undecodable)?;
        let mut format = if source_format == GUID_WICPixelFormat8bppGray {
            GUID_WICPixelFormat8bppGray
        } else {
            GUID_WICPixelFormat24bppBGR
        };
        target.SetPixelFormat(&mut format).map_err(unavailable)?;
        let source: IWICBitmapSource = if format == source_format {
            frame.cast().map_err(unavailable)?
        } else {
            let converter = factory.CreateFormatConverter().map_err(unavailable)?;
            converter
                .Initialize(
                    &frame,
                    &format,
                    WICBitmapDitherTypeNone,
                    None,
                    0.0,
                    WICBitmapPaletteTypeCustom,
                )
                .map_err(|_| ConvertError::Undecodable)?;
            converter.cast().map_err(unavailable)?
        };
        target
            .WriteSource(&source, std::ptr::null())
            .map_err(|error| {
                if error.code() == WINCODEC_ERR_COMPONENTNOTFOUND {
                    ConvertError::Undecodable
                } else {
                    ConvertError::Unavailable
                }
            })?;
        target.Commit().map_err(unavailable)?;
        encoder.Commit().map_err(unavailable)?;

        let mut size = 0u64;
        output
            .Seek(0, STREAM_SEEK_END, Some(&mut size))
            .map_err(unavailable)?;
        output.Seek(0, STREAM_SEEK_SET, None).map_err(unavailable)?;
        if size > max_bytes {
            return Err(ConvertError::Undecodable);
        }
        let size = usize::try_from(size).map_err(|_| ConvertError::Unavailable)?;
        let mut jpeg = vec![0u8; size];
        let mut filled = 0usize;
        while filled < size {
            let mut read = 0u32;
            let chunk = u32::try_from(size - filled).unwrap_or(u32::MAX);
            output
                .Read(jpeg[filled..].as_mut_ptr().cast(), chunk, Some(&mut read))
                .ok()
                .map_err(unavailable)?;
            if read == 0 {
                return Err(ConvertError::Unavailable);
            }
            filled += read as usize;
        }
        // WIC's HEIF decoder applies the container's rotation transform during
        // GetFrame(0), so strip IFD0 Orientation to avoid double-rotating upright pixels.
        Ok(screenshots_source::exif::carry_exif_to_jpeg(
            bytes, jpeg, true,
        ))
    }
}

#[cfg(not(windows))]
pub(crate) fn to_jpeg_with_limits(
    _bytes: &[u8],
    _max_pixels: u64,
    _max_bytes: u64,
) -> Result<Vec<u8>, ConvertError> {
    Err(ConvertError::Unavailable)
}

/// Maximum source pixel count decoded on device when preparing a `512px` preview.
#[cfg(windows)]
pub(crate) const MAX_PREVIEW_SOURCE_PIXELS: u64 = 67_108_864;

/// WIC transform matching EXIF IFD0 `Orientation` (`1..=8`).
///
/// `IWICBitmapFlipRotator` applies flip BEFORE clockwise rotation:
/// - Orientation 5 (Transpose `(x,y) -> (y,x)`): FlipHorizontal then Rotate270 CW
/// - Orientation 7 (Transverse `(x,y) -> (H-1-y,W-1-x)`): FlipHorizontal then Rotate90 CW
#[cfg(any(windows, test))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ExifOrientationTransform {
    Identity,
    FlipHorizontal,
    Rotate180,
    FlipVertical,
    Rotate270FlipHorizontal,
    Rotate90,
    Rotate90FlipHorizontal,
    Rotate270,
}

#[cfg(any(windows, test))]
#[must_use]
pub(crate) fn exif_orientation_transform(orientation: Option<u16>) -> ExifOrientationTransform {
    match orientation {
        Some(2) => ExifOrientationTransform::FlipHorizontal,
        Some(3) => ExifOrientationTransform::Rotate180,
        Some(4) => ExifOrientationTransform::FlipVertical,
        Some(5) => ExifOrientationTransform::Rotate270FlipHorizontal,
        Some(6) => ExifOrientationTransform::Rotate90,
        Some(7) => ExifOrientationTransform::Rotate90FlipHorizontal,
        Some(8) => ExifOrientationTransform::Rotate270,
        _ => ExifOrientationTransform::Identity,
    }
}

/// Compute aspect-preserving target dimensions bounded by `max_edge`, never upscaling.
#[cfg(any(windows, test))]
#[must_use]
pub(crate) fn preview_target_dims(width: u32, height: u32, max_edge: u32) -> Option<(u32, u32)> {
    if width == 0 || height == 0 || max_edge == 0 {
        return None;
    }
    let long = width.max(height);
    if long <= max_edge {
        return Some((width, height));
    }
    let (tw, th) = if width >= height {
        let h = ((u64::from(height) * u64::from(max_edge) + u64::from(width) / 2)
            / u64::from(width))
        .clamp(1, u64::from(max_edge)) as u32;
        (max_edge, h)
    } else {
        let w = ((u64::from(width) * u64::from(max_edge) + u64::from(height) / 2)
            / u64::from(height))
        .clamp(1, u64::from(max_edge)) as u32;
        (w, max_edge)
    };
    Some((tw, th))
}

/// Decode a selected photo through WIC, apply EXIF orientation (skipping double
/// rotation on HEIF where WIC already rotates pixels), downscale to `<= max_edge`
/// without upscaling, strip all metadata segments, and JPEG-encode within `max_bytes`.
#[cfg(windows)]
pub(crate) fn prepare_photo_preview_512(
    bytes: &[u8],
    max_edge: u32,
    max_bytes: u64,
) -> Result<Vec<u8>, solstone_folder_sync::photo_sync::PhotoPrepareFailure> {
    use solstone_folder_sync::photo_metadata::{
        inspect_still_header, jpeg_has_metadata_segments, strip_jpeg_metadata,
    };
    use solstone_folder_sync::photo_sync::PhotoPrepareFailure;
    use windows::core::{Interface, GUID, HSTRING, PWSTR, VARIANT};
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_ContainerFormatHeif, GUID_ContainerFormatJpeg,
        GUID_WICPixelFormat24bppBGR, GUID_WICPixelFormat8bppGray, IWICBitmapFrameEncode,
        IWICBitmapSource, IWICImagingFactory, WICBitmapCacheOnDemand, WICBitmapDitherTypeNone,
        WICBitmapEncoderNoCache, WICBitmapInterpolationModeHighQualityCubic,
        WICBitmapPaletteTypeCustom, WICBitmapTransformFlipHorizontal,
        WICBitmapTransformFlipVertical, WICBitmapTransformOptions, WICBitmapTransformRotate0,
        WICBitmapTransformRotate180, WICBitmapTransformRotate270, WICBitmapTransformRotate90,
        WICDecodeMetadataCacheOnDemand,
    };
    use windows::Win32::System::Com::StructuredStorage::{
        CreateStreamOnHGlobal, IPropertyBag2, PROPBAG2,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_MULTITHREADED, STREAM_SEEK_END, STREAM_SEEK_SET,
    };

    if bytes.is_empty() || bytes.len() as u64 > folders_source::MAX_PREVIEW_SOURCE_BYTES {
        return Err(PhotoPrepareFailure::ExceedsMaxBytes);
    }
    if max_edge == 0 || max_bytes == 0 {
        return Err(PhotoPrepareFailure::DecodeFailed(
            "invalid preview limits".to_owned(),
        ));
    }

    let header_orientation = inspect_still_header(&mut std::io::Cursor::new(bytes))
        .ok()
        .flatten()
        .and_then(|meta| meta.orientation);

    let decode_err = |msg: &str| PhotoPrepareFailure::DecodeFailed(msg.to_owned());
    let unavail = |msg: &str| PhotoPrepareFailure::Unavailable(msg.to_owned());

    // SAFETY: COM is initialized on this thread for the duration of the call
    // and uninitialized on drop. Every WIC/COM interface is owned locally and
    // `bytes` outlives `InitializeFromMemory`.
    unsafe {
        let init = CoInitializeEx(None, COINIT_MULTITHREADED);
        struct Guard(bool);
        impl Drop for Guard {
            fn drop(&mut self) {
                if self.0 {
                    unsafe { CoUninitialize() };
                }
            }
        }
        let _guard = Guard(init.is_ok());

        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                .map_err(|_| unavail("WIC imaging factory unavailable"))?;
        let input = factory
            .CreateStream()
            .map_err(|_| unavail("WIC input stream unavailable"))?;
        input
            .InitializeFromMemory(bytes)
            .map_err(|_| decode_err("WIC stream initialization failed"))?;
        let decoder = factory
            .CreateDecoderFromStream(&input, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
            .map_err(|_| decode_err("WIC could not decode photo"))?;
        let container_format = decoder.GetContainerFormat().unwrap_or_default();
        let frame = decoder
            .GetFrame(0)
            .map_err(|_| decode_err("WIC frame 0 unavailable"))?;

        let (mut raw_w, mut raw_h) = (0u32, 0u32);
        frame
            .GetSize(&mut raw_w, &mut raw_h)
            .map_err(|_| decode_err("WIC frame dimensions unavailable"))?;
        if raw_w == 0
            || raw_h == 0
            || u64::from(raw_w).saturating_mul(u64::from(raw_h)) > MAX_PREVIEW_SOURCE_PIXELS
        {
            return Err(decode_err("photo dimensions exceed preview decode limit"));
        }

        // WIC's HEIF decoder applies the container's rotation during GetFrame(0),
        // so skip EXIF rotation for HEIF to avoid double-rotating upright pixels.
        let transform = if container_format == GUID_ContainerFormatHeif {
            ExifOrientationTransform::Identity
        } else {
            exif_orientation_transform(header_orientation)
        };

        let oriented: IWICBitmapSource = match transform {
            ExifOrientationTransform::Identity => {
                frame.cast().map_err(|_| unavail("WIC frame cast failed"))?
            }
            other => {
                let wic_opts = match other {
                    ExifOrientationTransform::Identity => WICBitmapTransformRotate0,
                    ExifOrientationTransform::FlipHorizontal => WICBitmapTransformFlipHorizontal,
                    ExifOrientationTransform::Rotate180 => WICBitmapTransformRotate180,
                    ExifOrientationTransform::FlipVertical => WICBitmapTransformFlipVertical,
                    ExifOrientationTransform::Rotate270FlipHorizontal => WICBitmapTransformOptions(
                        WICBitmapTransformRotate270.0 | WICBitmapTransformFlipHorizontal.0,
                    ),
                    ExifOrientationTransform::Rotate90 => WICBitmapTransformRotate90,
                    ExifOrientationTransform::Rotate90FlipHorizontal => WICBitmapTransformOptions(
                        WICBitmapTransformRotate90.0 | WICBitmapTransformFlipHorizontal.0,
                    ),
                    ExifOrientationTransform::Rotate270 => WICBitmapTransformRotate270,
                };
                let rotator = factory
                    .CreateBitmapFlipRotator()
                    .map_err(|_| unavail("WIC flip rotator unavailable"))?;
                rotator
                    .Initialize(&frame, wic_opts)
                    .map_err(|_| decode_err("WIC orientation transform failed"))?;
                rotator
                    .cast()
                    .map_err(|_| unavail("WIC rotator cast failed"))?
            }
        };

        let (mut oriented_w, mut oriented_h) = (0u32, 0u32);
        oriented
            .GetSize(&mut oriented_w, &mut oriented_h)
            .map_err(|_| decode_err("WIC oriented dimensions unavailable"))?;
        let (target_w, target_h) = preview_target_dims(oriented_w, oriented_h, max_edge)
            .ok_or_else(|| decode_err("invalid oriented dimensions"))?;

        let scaled: IWICBitmapSource = if (target_w, target_h) == (oriented_w, oriented_h) {
            oriented
        } else {
            let scaler = factory
                .CreateBitmapScaler()
                .map_err(|_| unavail("WIC bitmap scaler unavailable"))?;
            scaler
                .Initialize(
                    &oriented,
                    target_w,
                    target_h,
                    WICBitmapInterpolationModeHighQualityCubic,
                )
                .map_err(|_| decode_err("WIC bitmap scaling failed"))?;
            scaler
                .cast()
                .map_err(|_| unavail("WIC scaler cast failed"))?
        };

        let source_format: GUID = scaled
            .GetPixelFormat()
            .map_err(|_| decode_err("WIC pixel format unavailable"))?;
        let target_format = if source_format == GUID_WICPixelFormat8bppGray {
            GUID_WICPixelFormat8bppGray
        } else {
            GUID_WICPixelFormat24bppBGR
        };
        let converted: IWICBitmapSource = if target_format == source_format {
            scaled
        } else {
            let converter = factory
                .CreateFormatConverter()
                .map_err(|_| unavail("WIC format converter unavailable"))?;
            converter
                .Initialize(
                    &scaled,
                    &target_format,
                    WICBitmapDitherTypeNone,
                    None,
                    0.0,
                    WICBitmapPaletteTypeCustom,
                )
                .map_err(|_| decode_err("WIC format conversion failed"))?;
            converter
                .cast()
                .map_err(|_| unavail("WIC converter cast failed"))?
        };

        // Cache decoded/rotated/scaled pixels once so quality retries never re-decode.
        let cached: IWICBitmapSource = factory
            .CreateBitmapFromSource(&converted, WICBitmapCacheOnDemand)
            .map_err(|_| decode_err("WIC bitmap caching failed"))?
            .cast()
            .map_err(|_| unavail("WIC cached bitmap cast failed"))?;

        for quality_step in [0.85f32, 0.75f32, 0.60f32, 0.45f32] {
            let output = CreateStreamOnHGlobal(None, true)
                .map_err(|_| unavail("WIC output stream unavailable"))?;
            let encoder = factory
                .CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())
                .map_err(|_| unavail("WIC JPEG encoder unavailable"))?;
            encoder
                .Initialize(&output, WICBitmapEncoderNoCache)
                .map_err(|_| unavail("WIC JPEG encoder init failed"))?;
            let mut target: Option<IWICBitmapFrameEncode> = None;
            let mut options: Option<IPropertyBag2> = None;
            encoder
                .CreateNewFrame(&mut target, &mut options)
                .map_err(|_| unavail("WIC JPEG frame creation failed"))?;
            let target = target.ok_or_else(|| unavail("WIC JPEG frame missing"))?;
            if let Some(bag) = options.as_ref() {
                let mut prop_name: Vec<u16> = HSTRING::from("ImageQuality")
                    .as_wide()
                    .iter()
                    .copied()
                    .chain(std::iter::once(0))
                    .collect();
                let prop = PROPBAG2 {
                    pstrName: PWSTR(prop_name.as_mut_ptr()),
                    ..Default::default()
                };
                let quality = VARIANT::from(quality_step);
                let _ = bag.Write(1, &prop, &quality);
            }
            target
                .Initialize(options.as_ref())
                .map_err(|_| unavail("WIC JPEG frame init failed"))?;
            target
                .SetSize(target_w, target_h)
                .map_err(|_| unavail("WIC JPEG SetSize failed"))?;
            let mut frame_format = target_format;
            target
                .SetPixelFormat(&mut frame_format)
                .map_err(|_| unavail("WIC JPEG SetPixelFormat failed"))?;
            target
                .WriteSource(&cached, std::ptr::null())
                .map_err(|_| decode_err("WIC JPEG WriteSource failed"))?;
            target
                .Commit()
                .map_err(|_| unavail("WIC JPEG frame commit failed"))?;
            encoder
                .Commit()
                .map_err(|_| unavail("WIC JPEG encoder commit failed"))?;

            let mut size = 0u64;
            output
                .Seek(0, STREAM_SEEK_END, Some(&mut size))
                .map_err(|_| unavail("WIC output seek end failed"))?;
            output
                .Seek(0, STREAM_SEEK_SET, None)
                .map_err(|_| unavail("WIC output seek start failed"))?;
            let size_usize =
                usize::try_from(size).map_err(|_| unavail("WIC output size overflow"))?;
            let mut raw_jpeg = vec![0u8; size_usize];
            let mut filled = 0usize;
            while filled < size_usize {
                let mut read = 0u32;
                let chunk = u32::try_from(size_usize - filled).unwrap_or(u32::MAX);
                output
                    .Read(
                        raw_jpeg[filled..].as_mut_ptr().cast(),
                        chunk,
                        Some(&mut read),
                    )
                    .ok()
                    .map_err(|_| unavail("WIC output stream read failed"))?;
                if read == 0 {
                    return Err(unavail("WIC output stream truncated"));
                }
                filled += read as usize;
            }

            let Some(stripped) = strip_jpeg_metadata(&raw_jpeg) else {
                return Err(decode_err("failed to strip metadata from encoded preview"));
            };
            if jpeg_has_metadata_segments(&stripped) {
                return Err(decode_err(
                    "encoded preview retained metadata segments after strip",
                ));
            }
            if stripped.len() as u64 <= max_bytes {
                return Ok(stripped);
            }
        }

        Err(PhotoPrepareFailure::ExceedsMaxBytes)
    }
}

#[cfg(not(windows))]
pub(crate) fn prepare_photo_preview_512(
    _bytes: &[u8],
    _max_edge: u32,
    _max_bytes: u64,
) -> Result<Vec<u8>, solstone_folder_sync::photo_sync::PhotoPrepareFailure> {
    Err(
        solstone_folder_sync::photo_sync::PhotoPrepareFailure::Unavailable(
            "WIC preview encoder requires Windows".to_owned(),
        ),
    )
}

#[cfg(test)]
mod preview_math_tests {
    use super::*;

    #[test]
    fn preview_target_dims_scales_proportionally_and_never_upscales() {
        assert_eq!(preview_target_dims(0, 100, 512), None);
        assert_eq!(preview_target_dims(100, 0, 512), None);
        assert_eq!(preview_target_dims(100, 100, 0), None);
        assert_eq!(preview_target_dims(300, 200, 512), Some((300, 200)));
        assert_eq!(preview_target_dims(512, 512, 512), Some((512, 512)));
        assert_eq!(preview_target_dims(4000, 3000, 512), Some((512, 384)));
        assert_eq!(preview_target_dims(3000, 4000, 512), Some((384, 512)));
        // Extreme panorama clamps short edge to at least 1 pixel.
        assert_eq!(preview_target_dims(10_000, 1, 512), Some((512, 1)));
    }

    #[test]
    fn exif_orientation_transform_maps_all_eight_exif_values_with_wic_flip_before_rotate() {
        assert_eq!(
            exif_orientation_transform(None),
            ExifOrientationTransform::Identity
        );
        assert_eq!(
            exif_orientation_transform(Some(1)),
            ExifOrientationTransform::Identity
        );
        assert_eq!(
            exif_orientation_transform(Some(2)),
            ExifOrientationTransform::FlipHorizontal
        );
        assert_eq!(
            exif_orientation_transform(Some(3)),
            ExifOrientationTransform::Rotate180
        );
        assert_eq!(
            exif_orientation_transform(Some(4)),
            ExifOrientationTransform::FlipVertical
        );
        assert_eq!(
            exif_orientation_transform(Some(5)),
            ExifOrientationTransform::Rotate270FlipHorizontal
        );
        assert_eq!(
            exif_orientation_transform(Some(6)),
            ExifOrientationTransform::Rotate90
        );
        assert_eq!(
            exif_orientation_transform(Some(7)),
            ExifOrientationTransform::Rotate90FlipHorizontal
        );
        assert_eq!(
            exif_orientation_transform(Some(8)),
            ExifOrientationTransform::Rotate270
        );
        assert_eq!(
            exif_orientation_transform(Some(99)),
            ExifOrientationTransform::Identity
        );
    }
}

#[cfg(all(test, windows))]
mod preview_wic_tests {
    use super::*;
    use solstone_folder_sync::photo_metadata::{inspect_still_header, jpeg_has_metadata_segments};
    use solstone_folder_sync::photo_sync::PhotoPrepareFailure;

    /// Encode a raw 24-bit BGR buffer (`width x height`, stride = `width * 3`) to JPEG via WIC,
    /// optionally injecting an APP1 EXIF Orientation tag + dummy GPS/IPTC/comment metadata.
    fn encode_test_jpeg_bgr(
        width: u32,
        height: u32,
        bgr: &[u8],
        orientation: Option<u16>,
    ) -> Vec<u8> {
        use windows::core::{HSTRING, PWSTR, VARIANT};
        use windows::Win32::Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_ContainerFormatJpeg, GUID_WICPixelFormat24bppBGR,
            IWICBitmapFrameEncode, IWICImagingFactory, WICBitmapEncoderNoCache,
        };
        use windows::Win32::System::Com::StructuredStorage::{
            CreateStreamOnHGlobal, IPropertyBag2, PROPBAG2,
        };
        use windows::Win32::System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
            COINIT_MULTITHREADED, STREAM_SEEK_END, STREAM_SEEK_SET,
        };

        let raw_jpeg = unsafe {
            let init = CoInitializeEx(None, COINIT_MULTITHREADED);
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            let output = CreateStreamOnHGlobal(None, true).unwrap();
            let encoder = factory
                .CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())
                .unwrap();
            encoder
                .Initialize(&output, WICBitmapEncoderNoCache)
                .unwrap();
            let mut target: Option<IWICBitmapFrameEncode> = None;
            let mut options: Option<IPropertyBag2> = None;
            encoder.CreateNewFrame(&mut target, &mut options).unwrap();
            let target = target.unwrap();
            if let Some(bag) = options.as_ref() {
                let mut prop_name: Vec<u16> = HSTRING::from("ImageQuality")
                    .as_wide()
                    .iter()
                    .copied()
                    .chain(std::iter::once(0))
                    .collect();
                let prop = PROPBAG2 {
                    pstrName: PWSTR(prop_name.as_mut_ptr()),
                    ..Default::default()
                };
                let _ = bag.Write(1, &prop, &VARIANT::from(0.98f32));
            }
            target.Initialize(options.as_ref()).unwrap();
            target.SetSize(width, height).unwrap();
            let mut fmt = GUID_WICPixelFormat24bppBGR;
            target.SetPixelFormat(&mut fmt).unwrap();
            target.WritePixels(height, width * 3, bgr).unwrap();
            target.Commit().unwrap();
            encoder.Commit().unwrap();

            let mut size = 0u64;
            output.Seek(0, STREAM_SEEK_END, Some(&mut size)).unwrap();
            output.Seek(0, STREAM_SEEK_SET, None).unwrap();
            let mut buf = vec![0u8; size as usize];
            let mut read = 0u32;
            output
                .Read(buf.as_mut_ptr().cast(), size as u32, Some(&mut read))
                .ok()
                .unwrap();
            buf.truncate(read as usize);
            if init.is_ok() {
                CoUninitialize();
            }
            buf
        };

        let Some(ori) = orientation else {
            return raw_jpeg;
        };
        // Inject APP1 EXIF with IFD0 Orientation + COM segment right after SOI.
        let mut tiff = Vec::new();
        tiff.extend_from_slice(b"II");
        tiff.extend_from_slice(&42u16.to_le_bytes());
        tiff.extend_from_slice(&8u32.to_le_bytes());
        tiff.extend_from_slice(&1u16.to_le_bytes()); // 1 IFD0 entry
        tiff.extend_from_slice(&0x0112u16.to_le_bytes()); // Orientation
        tiff.extend_from_slice(&3u16.to_le_bytes()); // SHORT
        tiff.extend_from_slice(&1u32.to_le_bytes());
        tiff.extend_from_slice(&ori.to_le_bytes());
        tiff.extend_from_slice(&0u16.to_le_bytes());
        tiff.extend_from_slice(&0u32.to_le_bytes());

        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend_from_slice(&tiff);
        let app1_len = (app1.len() + 2) as u16;
        let com = b"secret comment";
        let com_len = (com.len() + 2) as u16;

        let mut out = vec![0xFF, 0xD8, 0xFF, 0xE1];
        out.extend_from_slice(&app1_len.to_be_bytes());
        out.extend_from_slice(&app1);
        out.extend_from_slice(&[0xFF, 0xFE]);
        out.extend_from_slice(&com_len.to_be_bytes());
        out.extend_from_slice(com);
        out.extend_from_slice(&raw_jpeg[2..]);
        out
    }

    fn decode_wic_bgr(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
        use windows::Win32::Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_WICPixelFormat24bppBGR, IWICImagingFactory,
            WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
        };
        use windows::Win32::System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
            COINIT_MULTITHREADED,
        };
        unsafe {
            let init = CoInitializeEx(None, COINIT_MULTITHREADED);
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            let stream = factory.CreateStream().unwrap();
            stream.InitializeFromMemory(bytes).unwrap();
            let decoder = factory
                .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
                .unwrap();
            let frame = decoder.GetFrame(0).unwrap();
            let (mut w, mut h) = (0u32, 0u32);
            frame.GetSize(&mut w, &mut h).unwrap();
            let conv = factory.CreateFormatConverter().unwrap();
            conv.Initialize(
                &frame,
                &GUID_WICPixelFormat24bppBGR,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .unwrap();
            let stride = w * 3;
            let mut bgr = vec![0u8; (stride * h) as usize];
            conv.CopyPixels(std::ptr::null(), stride, &mut bgr).unwrap();
            if init.is_ok() {
                CoUninitialize();
            }
            (w, h, bgr)
        }
    }

    /// Build a source image whose pixels, AFTER applying EXIF orientation `ori`,
    /// form an upright 800x400 image with 4 distinct quadrant colors:
    /// TL = Red (0,0,255 BGR), TR = Green (0,255,0), BL = Blue (255,0,0), BR = White (255,255,255).
    fn make_oriented_quadrant_source(ori: u16) -> (u32, u32, Vec<u8>) {
        let (up_w, up_h) = (800u32, 400u32);
        let (src_w, src_h) = if matches!(ori, 5..=8) {
            (up_h, up_w)
        } else {
            (up_w, up_h)
        };
        let mut bgr = vec![0u8; (src_w * src_h * 3) as usize];
        for sy in 0..src_h {
            for sx in 0..src_w {
                let (ux, uy) = match ori {
                    1 => (sx, sy),
                    2 => (src_w - 1 - sx, sy),
                    3 => (src_w - 1 - sx, src_h - 1 - sy),
                    4 => (sx, src_h - 1 - sy),
                    5 => (sy, sx),
                    6 => (src_h - 1 - sy, sx),
                    7 => (src_h - 1 - sy, src_w - 1 - sx),
                    8 => (sy, src_w - 1 - sx),
                    _ => (sx, sy),
                };
                let color: [u8; 3] = match (ux < up_w / 2, uy < up_h / 2) {
                    (true, true) => [0, 0, 255],       // TL: Red (BGR)
                    (false, true) => [0, 255, 0],      // TR: Green
                    (true, false) => [255, 0, 0],      // BL: Blue
                    (false, false) => [255, 255, 255], // BR: White
                };
                let idx = ((sy * src_w + sx) * 3) as usize;
                bgr[idx..idx + 3].copy_from_slice(&color);
            }
        }
        (src_w, src_h, bgr)
    }

    #[test]
    fn wic_prepare_photo_preview_512_orients_all_eight_exif_cases_and_strips_metadata() {
        for ori in 1u16..=8 {
            let (sw, sh, bgr) = make_oriented_quadrant_source(ori);
            let input = encode_test_jpeg_bgr(sw, sh, &bgr, Some(ori));
            assert!(jpeg_has_metadata_segments(&input));

            let out = prepare_photo_preview_512(&input, 512, 2 * 1024 * 1024)
                .unwrap_or_else(|e| panic!("orientation {ori} preview failed: {e:?}"));
            assert!(
                !jpeg_has_metadata_segments(&out),
                "orientation {ori} preview retained metadata"
            );
            let header = inspect_still_header(&mut std::io::Cursor::new(&out))
                .unwrap()
                .expect("stripped JPEG parses");
            assert_eq!(header.orientation, None);

            let (dw, dh, decoded) = decode_wic_bgr(&out);
            assert_eq!((dw, dh), (512, 256), "orientation {ori} dims");

            let sample = |x: u32, y: u32| -> [u8; 3] {
                let idx = ((y * dw + x) * 3) as usize;
                [decoded[idx], decoded[idx + 1], decoded[idx + 2]]
            };
            let tl = sample(dw / 4, dh / 4);
            let tr = sample(3 * dw / 4, dh / 4);
            let bl = sample(dw / 4, 3 * dh / 4);
            let br = sample(3 * dw / 4, 3 * dh / 4);
            assert!(
                tl[2] > 200 && tl[1] < 50 && tl[0] < 50,
                "ori {ori} TL not red: {tl:?}"
            );
            assert!(
                tr[1] > 200 && tr[2] < 50 && tr[0] < 50,
                "ori {ori} TR not green: {tr:?}"
            );
            assert!(
                bl[0] > 200 && bl[1] < 50 && bl[2] < 50,
                "ori {ori} BL not blue: {bl:?}"
            );
            assert!(
                br[0] > 200 && br[1] > 200 && br[2] > 200,
                "ori {ori} BR not white: {br:?}"
            );
        }
    }

    #[test]
    fn wic_prepare_photo_preview_512_never_upscales_handles_rgba_png_and_enforces_max_bytes() {
        // Small 200x100 JPEG is not upscaled.
        let small_bgr = vec![128u8; 200 * 100 * 3];
        let small = encode_test_jpeg_bgr(200, 100, &small_bgr, None);
        let small_out = prepare_photo_preview_512(&small, 512, 2 * 1024 * 1024).unwrap();
        let (dw, dh, _) = decode_wic_bgr(&small_out);
        assert_eq!((dw, dh), (200, 100));

        // Tiny max_bytes fails closed with ExceedsMaxBytes.
        let err = prepare_photo_preview_512(&small, 512, 64).unwrap_err();
        assert_eq!(err, PhotoPrepareFailure::ExceedsMaxBytes);

        // Corrupt bytes fail closed with DecodeFailed.
        assert!(matches!(
            prepare_photo_preview_512(b"not an image", 512, 2 * 1024 * 1024),
            Err(PhotoPrepareFailure::DecodeFailed(_))
        ));

        // Transparent 32bppBGRA PNG converts cleanly to stripped JPEG.
        let png_bytes = unsafe {
            use windows::Win32::Graphics::Imaging::{
                CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA,
                IWICBitmapFrameEncode, IWICImagingFactory, WICBitmapEncoderNoCache,
            };
            use windows::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal;
            use windows::Win32::System::Com::{
                CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
                COINIT_MULTITHREADED, STREAM_SEEK_END, STREAM_SEEK_SET,
            };
            let init = CoInitializeEx(None, COINIT_MULTITHREADED);
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            let output = CreateStreamOnHGlobal(None, true).unwrap();
            let encoder = factory
                .CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())
                .unwrap();
            encoder
                .Initialize(&output, WICBitmapEncoderNoCache)
                .unwrap();
            let mut target: Option<IWICBitmapFrameEncode> = None;
            encoder
                .CreateNewFrame(&mut target, std::ptr::null_mut())
                .unwrap();
            let target = target.unwrap();
            target.Initialize(None).unwrap();
            target.SetSize(640, 320).unwrap();
            let mut fmt = GUID_WICPixelFormat32bppBGRA;
            target.SetPixelFormat(&mut fmt).unwrap();
            let bgra = vec![0x80u8; 640 * 320 * 4];
            target.WritePixels(320, 640 * 4, &bgra).unwrap();
            target.Commit().unwrap();
            encoder.Commit().unwrap();
            let mut size = 0u64;
            output.Seek(0, STREAM_SEEK_END, Some(&mut size)).unwrap();
            output.Seek(0, STREAM_SEEK_SET, None).unwrap();
            let mut buf = vec![0u8; size as usize];
            let mut read = 0u32;
            output
                .Read(buf.as_mut_ptr().cast(), size as u32, Some(&mut read))
                .ok()
                .unwrap();
            buf.truncate(read as usize);
            if init.is_ok() {
                CoUninitialize();
            }
            buf
        };
        let png_out = prepare_photo_preview_512(&png_bytes, 512, 2 * 1024 * 1024).unwrap();
        assert!(!jpeg_has_metadata_segments(&png_out));
        let (pw, ph, _) = decode_wic_bgr(&png_out);
        assert_eq!((pw, ph), (512, 256));
    }
}
