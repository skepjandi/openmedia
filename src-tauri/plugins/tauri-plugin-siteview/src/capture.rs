//! Saving the page in front as an image: which captures a platform can make, the file name a
//! capture is saved under, and the check that keeps a viewport-only picture from passing as a
//! full page. Pure, so the native code only has to produce pixels.

use std::io::Cursor;

use image::ImageFormat;
use serde::{Deserialize, Serialize};

use crate::{Error, Result};
/// Bounds a full-page capture before allocating the stitched image.
const MAX_CAPTURE_HEIGHT: u32 = 16_000;
const MAX_CAPTURE_PIXELS: u64 = 64_000_000;

/// Validates page metrics and predicted physical size before scrolling or allocating.
pub fn validate_metrics(
    document_height: f64,
    viewport_height: f64,
    viewport_width: f64,
    device_pixel_ratio: f64,
) -> Result<()> {
    if !document_height.is_finite()
        || !viewport_height.is_finite()
        || !viewport_width.is_finite()
        || !device_pixel_ratio.is_finite()
        || document_height <= 0.0
        || viewport_height <= 0.0
        || viewport_width <= 0.0
        || device_pixel_ratio <= 0.0
    {
        return Err(Error::ImageCodec("the page has invalid dimensions".into()));
    }
    let height = (document_height * device_pixel_ratio).ceil();
    let width = (viewport_width * device_pixel_ratio).ceil();
    if document_height.ceil() > f64::from(MAX_CAPTURE_HEIGHT)
        || height > f64::from(MAX_CAPTURE_HEIGHT * 4)
        || width * height > MAX_CAPTURE_PIXELS as f64
    {
        return Err(Error::CaptureTooLarge);
    }
    Ok(())
}

/// Visible-area scroll positions in CSS pixels. A final position aligned to the document bottom
/// prevents a partial or missing last strip when the document is not a viewport multiple.
pub fn strip_offsets(document_height: f64, viewport_height: f64) -> Result<Vec<f64>> {
    if !document_height.is_finite()
        || !viewport_height.is_finite()
        || document_height <= 0.0
        || viewport_height <= 0.0
    {
        return Err(Error::ImageCodec("the page has invalid dimensions".into()));
    }
    if document_height.ceil() > f64::from(MAX_CAPTURE_HEIGHT) {
        return Err(Error::CaptureTooLarge);
    }
    let max_scroll = (document_height - viewport_height).max(0.0);
    let mut offsets = Vec::new();
    let mut offset = 0.0;
    while offset < max_scroll {
        offsets.push(offset);
        offset += viewport_height;
    }
    if offsets.last().copied() != Some(max_scroll) {
        offsets.push(max_scroll);
    }
    Ok(offsets)
}
/// Stitches viewport pictures captured at `offsets` into a PNG. Later strips overwrite overlap,
/// avoiding duplicated rows at the document bottom.
pub fn stitch_strips(
    strips: &[Vec<u8>],
    offsets: &[f64],
    document_height: f64,
    viewport_height: f64,
) -> Result<Vec<u8>> {
    if strips.is_empty()
        || strips.len() != offsets.len()
        || !document_height.is_finite()
        || !viewport_height.is_finite()
        || viewport_height <= 0.0
    {
        return Err(Error::ImageCodec("the page strips are incomplete".into()));
    }
    let images = strips
        .iter()
        .map(|bytes| image::load_from_memory(bytes).map(|image| image.into_rgba8()))
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|error| Error::ImageCodec(error.to_string()))?;
    let width = images[0].width();
    let first_height = images[0].height();
    if width == 0 || first_height == 0 || images.iter().any(|image| image.width() != width) {
        return Err(Error::ImageCodec(
            "the page strips have inconsistent sizes".into(),
        ));
    }
    let scale = f64::from(first_height) / viewport_height;
    let height = (document_height * scale).ceil() as u32;
    if height == 0
        || height > MAX_CAPTURE_HEIGHT.saturating_mul(4)
        || u64::from(width) * u64::from(height) > MAX_CAPTURE_PIXELS
    {
        return Err(Error::CaptureTooLarge);
    }
    let mut stitched = image::RgbaImage::new(width, height);
    for (image, offset) in images.iter().zip(offsets) {
        let y = (*offset * scale).round() as u32;
        if y >= height {
            continue;
        }
        image::imageops::replace(&mut stitched, image, 0, i64::from(y));
    }
    let mut png = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(stitched)
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|error| Error::ImageCodec(error.to_string()))?;
    Ok(png.into_inner())
}

/// What part of the page a capture covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CaptureMode {
    Visible,
    FullPage,
}

/// The capture modes the current platform can make. The UI offers only these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureCapabilities {
    pub visible: bool,
    pub full_page: bool,
}

impl CaptureCapabilities {
    /// Every platform offers a native viewport draw; Rust assembles full-page captures.
    pub fn for_os(os: &str) -> Self {
        match os {
            "ios" | "macos" | "windows" | "linux" | "android" => Self {
                visible: true,
                full_page: true,
            },
            _ => Self {
                visible: false,
                full_page: false,
            },
        }
    }

    pub fn current() -> Self {
        Self::for_os(std::env::consts::OS)
    }
}

/// The mode to capture, or a refusal before any native call when the platform cannot make it.
pub fn plan(mode: CaptureMode, capabilities: CaptureCapabilities) -> Result<CaptureMode> {
    let supported = match mode {
        CaptureMode::Visible => capabilities.visible,
        CaptureMode::FullPage => capabilities.full_page,
    };
    if supported {
        Ok(mode)
    } else {
        Err(Error::CaptureUnsupported(mode))
    }
}

/// The picture the native side reports, with the page height it was asked to capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapturedPage {
    pub width: u32,
    pub height: u32,
    pub expected_height: u32,
}

/// Rejects a full-page capture whose height is not the page's height. A viewport-sized picture
/// of a long page is the failure this guards against. The tolerance absorbs rounding only.
pub fn check_full_page(captured: CapturedPage, mode: CaptureMode) -> Result<()> {
    if mode == CaptureMode::Visible {
        return Ok(());
    }
    let tolerance = captured.expected_height / 50 + 1;
    if captured.height.abs_diff(captured.expected_height) <= tolerance {
        Ok(())
    } else {
        Err(Error::CaptureIncomplete {
            captured: captured.height,
            expected: captured.expected_height,
        })
    }
}

/// `openmedia-<site>-<YYYYMMDD-HHMMSS>.png` in UTC. The site is the sanitized host, so the name
/// is safe on every file system; a missing or empty host gives `page`.
pub fn capture_file_name(host: Option<&str>, unix_seconds: i64) -> String {
    format!(
        "openmedia-{}-{}.png",
        sanitize_host(host),
        timestamp(unix_seconds)
    )
}

fn sanitize_host(host: Option<&str>) -> String {
    let mut site = String::new();
    for character in host.unwrap_or_default().chars() {
        let kept = if character.is_ascii_alphanumeric() || character == '.' {
            character.to_ascii_lowercase()
        } else {
            '-'
        };
        if !(kept == '-' && site.ends_with('-')) {
            site.push(kept);
        }
    }
    let trimmed = site.trim_matches(|c| c == '-' || c == '.');
    let limited: String = trimmed.chars().take(63).collect();
    if limited.is_empty() {
        "page".to_owned()
    } else {
        limited
    }
}

fn timestamp(unix_seconds: i64) -> String {
    let days = unix_seconds.div_euclid(86_400);
    let seconds = unix_seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        seconds / 3_600,
        seconds % 3_600 / 60,
        seconds % 60
    )
}

/// Howard Hinnant's `civil_from_days`: the proleptic Gregorian date of a day count since 1970-01-01.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Re-encodes a JPEG as PNG. The desktop snapshots are JPEG; the saved image is PNG.
pub fn png_from_jpeg(jpeg: &[u8]) -> Result<Vec<u8>> {
    let image = image::load_from_memory_with_format(jpeg, ImageFormat::Jpeg)
        .map_err(|error| Error::ImageCodec(error.to_string()))?;
    let mut png = Cursor::new(Vec::new());
    image
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|error| Error::ImageCodec(error.to_string()))?;
    Ok(png.into_inner())
}

/// Writes `png` to `path` and reads its size back, so the page's size is known before it is shared.
pub fn store(png: &[u8], path: &std::path::Path) -> Result<CapturedPage> {
    let (width, height) = image::ImageReader::with_format(Cursor::new(png), ImageFormat::Png)
        .into_dimensions()
        .map_err(|error| Error::ImageCodec(error.to_string()))?;
    std::fs::write(path, png).map_err(|error| Error::ImageWrite(error.to_string()))?;
    Ok(CapturedPage {
        width,
        height,
        expected_height: height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const IOS: CaptureCapabilities = CaptureCapabilities {
        visible: true,
        full_page: true,
    };
    const VISIBLE_ONLY: CaptureCapabilities = CaptureCapabilities {
        visible: true,
        full_page: false,
    };

    #[test]
    fn every_platform_advertises_end_to_end_capture_modes() {
        for os in ["ios", "macos", "windows", "linux", "android"] {
            let caps = CaptureCapabilities::for_os(os);
            assert!(caps.visible, "{os}");
            assert!(caps.full_page, "{os}");
        }
        assert_eq!(
            CaptureCapabilities::for_os("plan9"),
            CaptureCapabilities {
                visible: false,
                full_page: false
            }
        );
    }

    #[test]
    fn validates_device_scale_and_total_pixel_caps_before_capture() {
        assert!(validate_metrics(8_000.0, 900.0, 2_000.0, 2.0).is_ok());
        assert!(matches!(
            validate_metrics(8_001.0, 900.0, 2_000.0, 2.0),
            Err(Error::CaptureTooLarge)
        ));
        assert!(matches!(
            validate_metrics(16_001.0, 900.0, 500.0, 1.0),
            Err(Error::CaptureTooLarge)
        ));
    }

    #[test]
    fn strip_offsets_cover_the_bottom_without_gaps_or_repeated_rows() {
        assert_eq!(
            strip_offsets(250.0, 100.0).expect("plan"),
            [0.0, 100.0, 150.0]
        );
        assert_eq!(strip_offsets(80.0, 100.0).expect("short page"), [0.0]);
        assert!(strip_offsets(16_001.0, 100.0).is_err());
    }

    #[test]
    fn stitching_overwrites_overlaps_and_keeps_the_last_row() {
        let strip = |color| {
            let image = image::RgbaImage::from_pixel(2, 2, image::Rgba(color));
            let mut bytes = Cursor::new(Vec::new());
            image::DynamicImage::ImageRgba8(image)
                .write_to(&mut bytes, ImageFormat::Png)
                .expect("encode strip");
            bytes.into_inner()
        };
        let png = stitch_strips(
            &[strip([255, 0, 0, 255]), strip([0, 0, 255, 255])],
            &[0.0, 1.0],
            3.0,
            2.0,
        )
        .expect("stitch");
        let image = image::load_from_memory(&png)
            .expect("decode stitched page")
            .to_rgba8();
        assert_eq!((image.width(), image.height()), (2, 3));
        assert_eq!(image.get_pixel(0, 0).0, [255, 0, 0, 255]);
        assert_eq!(image.get_pixel(0, 1).0, [0, 0, 255, 255]);
        assert_eq!(image.get_pixel(0, 2).0, [0, 0, 255, 255]);
    }

    #[test]
    fn plan_refuses_a_mode_the_platform_cannot_make_before_any_native_call() {
        assert_eq!(
            plan(CaptureMode::FullPage, VISIBLE_ONLY).ok(),
            None,
            "full page must be refused"
        );
        assert_eq!(
            plan(CaptureMode::FullPage, IOS).ok(),
            Some(CaptureMode::FullPage)
        );
        assert_eq!(
            plan(CaptureMode::Visible, VISIBLE_ONLY).ok(),
            Some(CaptureMode::Visible)
        );
    }

    #[test]
    fn file_name_uses_the_sanitized_host_and_a_utc_timestamp() {
        assert_eq!(
            capture_file_name(Some("www.Example.com"), 1_700_000_000),
            "openmedia-www.example.com-20231114-221320.png"
        );
        assert_eq!(
            capture_file_name(Some("a/b:c..d--e"), 0),
            "openmedia-a-b-c..d-e-19700101-000000.png"
        );
    }

    #[test]
    fn file_name_falls_back_when_there_is_no_usable_host() {
        assert_eq!(
            capture_file_name(None, 0),
            "openmedia-page-19700101-000000.png"
        );
        assert_eq!(
            capture_file_name(Some("///"), 0),
            "openmedia-page-19700101-000000.png"
        );
    }

    #[test]
    fn file_name_host_is_capped_so_the_name_stays_a_valid_file_name() {
        let long_host = "a".repeat(200);
        let name = capture_file_name(Some(&long_host), 0);
        assert_eq!(
            name.len(),
            "openmedia-".len() + 63 + "-19700101-000000.png".len()
        );
    }

    #[test]
    fn timestamp_handles_leap_day_and_the_last_second_of_a_year() {
        assert_eq!(timestamp(951_782_400), "20000229-000000");
        assert_eq!(timestamp(946_684_799), "19991231-235959");
    }

    #[test]
    fn full_page_accepts_the_expected_height_and_rounding_only() {
        let page = |height| CapturedPage {
            width: 390,
            height,
            expected_height: 3_000,
        };
        assert!(check_full_page(page(3_000), CaptureMode::FullPage).is_ok());
        assert!(check_full_page(page(3_061), CaptureMode::FullPage).is_ok());
        assert!(matches!(
            check_full_page(page(852), CaptureMode::FullPage),
            Err(Error::CaptureIncomplete {
                captured: 852,
                expected: 3_000
            })
        ));
    }

    #[test]
    fn visible_capture_skips_the_height_check() {
        let page = CapturedPage {
            width: 390,
            height: 852,
            expected_height: 3_000,
        };
        assert!(check_full_page(page, CaptureMode::Visible).is_ok());
    }

    #[test]
    fn jpeg_is_re_encoded_as_png() {
        let mut jpeg = Cursor::new(Vec::new());
        image::RgbImage::from_pixel(4, 3, image::Rgb([200, 30, 30]))
            .write_to(&mut jpeg, ImageFormat::Jpeg)
            .expect("encode test jpeg");
        let png = png_from_jpeg(&jpeg.into_inner()).expect("convert");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let decoded = image::load_from_memory_with_format(&png, ImageFormat::Png).expect("decode");
        assert_eq!((decoded.width(), decoded.height()), (4, 3));
    }

    #[test]
    fn store_writes_the_png_and_reports_its_size() {
        let mut png = Cursor::new(Vec::new());
        image::RgbaImage::new(3, 2)
            .write_to(&mut png, ImageFormat::Png)
            .expect("encode the test picture");
        let bytes = png.into_inner();
        let path =
            std::env::temp_dir().join(format!("openmedia-store-test-{}.png", std::process::id()));
        let captured = store(&bytes, &path).expect("store the picture");
        let written = std::fs::read(&path).expect("read the stored picture");
        std::fs::remove_file(&path).expect("remove the test file");
        assert_eq!(
            captured,
            CapturedPage {
                width: 3,
                height: 2,
                expected_height: 2,
            }
        );
        assert_eq!(written, bytes);
    }
}
