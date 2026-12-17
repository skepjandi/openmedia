//! The reference image overlay: a picture laid over the page in front, so the reader can trace or compare against it.
//!
//! The image is chosen and read by Rust, never by the page or the webview, and it reaches the page
//! only through the plugin's Rust-only `evaluate`, inside a script built from validated numbers and
//! base64 text. The page draws it on one canvas that never takes pointer input, so every click and
//! key still reaches the site. Hostile page answers are read as a status word and nothing else.

use std::sync::Mutex;

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};

/// The largest picture the overlay will load, so a huge file cannot fill the page's memory.
pub const MAX_IMAGE_BYTES: u64 = 8 * 1024 * 1024;

const SCRIPT: &str = include_str!("reference_overlay.js");

/// How the picture combines with the page under it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Blend {
    #[default]
    Normal,
    Difference,
}

/// The reader's choices for the picture on one site, kept per registrable domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Percent of the picture that shows.
    pub opacity: u8,
    pub blend: Blend,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            opacity: 50,
            blend: Blend::Normal,
        }
    }
}

impl Settings {
    /// The settings when they are within the ranges the controls offer; anything else is refused.
    pub fn checked(self) -> Result<Self> {
        if self.opacity <= 100 {
            Ok(self)
        } else {
            Err(Error::InvalidReference)
        }
    }
}

/// The overlay's state as the page reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// No overlay on the page: none started, removed, or the page moved on.
    Idle,
    /// The picture is still decoding.
    Loading,
    /// The picture is on the page.
    Shown,
    /// The picture could not be decoded.
    Failed,
}

/// The image type the bytes hold, by their signature. SVG is refused: it can run script.
pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else {
        None
    }
}

/// The script that puts the picture on the page with the given settings.
pub fn start_script(mime: &str, bytes: &[u8], settings: Settings) -> Result<String> {
    let settings = settings.checked()?;
    let config = serde_json::json!({
        "mime": mime,
        "base64": base64::engine::general_purpose::STANDARD.encode(bytes),
        "settings": settings,
    });
    Ok(format!("(\n{SCRIPT}\n)(\"start\",{config})"))
}

/// The script that restyles the picture already on the page.
pub fn update_script(settings: Settings) -> Result<String> {
    let settings = settings.checked()?;
    Ok(format!(
        "(\n{SCRIPT}\n)(\"update\",{})",
        serde_json::to_string(&settings)?
    ))
}

/// Asks the page for the overlay's status; it removes the overlay itself when the page has moved on.
pub fn read_script() -> String {
    format!("(\n{SCRIPT}\n)(\"read\")")
}

/// Removes the picture from the page.
pub fn stop_script() -> String {
    format!("(\n{SCRIPT}\n)(\"stop\")")
}

/// Reads the status the page answered with. Anything else is no overlay.
pub fn parse_status(json: &str) -> Status {
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(json) else {
        return Status::Idle;
    };
    match map.get("status").and_then(Value::as_str) {
        Some("loading") => Status::Loading,
        Some("shown") => Status::Shown,
        Some("failed") => Status::Failed,
        _ => Status::Idle,
    }
}

/// The session whose page holds the overlay, so later calls reach that page and no other.
#[derive(Default)]
pub struct Layer {
    session: Mutex<Option<String>>,
}

impl Layer {
    pub fn begin(&self, session: String) -> Result<Option<String>> {
        Ok(self
            .session
            .lock()
            .map_err(|_| Error::Poisoned)?
            .replace(session))
    }

    pub fn current(&self) -> Result<Option<String>> {
        Ok(self.session.lock().map_err(|_| Error::Poisoned)?.clone())
    }

    pub fn end(&self) -> Result<Option<String>> {
        Ok(self.session.lock().map_err(|_| Error::Poisoned)?.take())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_four_raster_formats_are_sniffed() {
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\nrest"), Some("image/png"));
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
        assert_eq!(sniff(b"RIFF\x00\x00\x00\x00WEBPVP8 "), Some("image/webp"));
        assert_eq!(sniff(b"GIF89a...."), Some("image/gif"));
        assert_eq!(sniff(b"<svg onload=\"alert(1)\"></svg>"), None);
        assert_eq!(sniff(b"RIFF\x00\x00\x00\x00WAVE"), None);
        assert_eq!(sniff(b""), None);
    }

    #[test]
    fn settings_outside_the_controls_range_are_refused() {
        assert!(Settings::default().checked().is_ok());
        assert!(
            Settings {
                opacity: 101,
                ..Settings::default()
            }
            .checked()
            .is_err()
        );
    }

    #[test]
    fn the_image_travels_as_base64_text_never_as_code() {
        let script = start_script("image/png", b"</script>'\"", Settings::default()).unwrap();
        assert!(script.contains("\"base64\":\"PC9zY3JpcHQ+JyI=\""));
        assert!(!script.contains("</script>"));
    }

    #[test]
    fn a_bad_setting_never_reaches_the_page() {
        let bad = Settings {
            opacity: 200,
            ..Settings::default()
        };
        assert!(update_script(bad).is_err());
        assert!(start_script("image/png", b"x", bad).is_err());
    }

    #[test]
    fn a_hostile_or_malformed_status_is_no_overlay() {
        assert_eq!(parse_status(r#"{"status":"shown"}"#), Status::Shown);
        assert_eq!(parse_status(r#"{"status":"loading"}"#), Status::Loading);
        assert_eq!(parse_status(r#"{"status":"failed"}"#), Status::Failed);
        assert_eq!(parse_status(r#"{"status":"<b>"}"#), Status::Idle);
        assert_eq!(parse_status("null"), Status::Idle);
        assert_eq!(parse_status("not json"), Status::Idle);
    }

    #[test]
    fn the_layer_remembers_one_session() {
        let layer = Layer::default();
        assert_eq!(layer.begin("a".into()).unwrap(), None);
        assert_eq!(layer.begin("b".into()).unwrap(), Some("a".into()));
        assert_eq!(layer.end().unwrap(), Some("b".into()));
        assert_eq!(layer.current().unwrap(), None);
    }
}
