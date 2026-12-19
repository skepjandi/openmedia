use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_siteview::{EvaluateRequest, SiteviewExt};
use uuid::Uuid;

use super::manager::Manager;
use super::model::{AddRequest, Download};
use super::pattern::{MAX_EXPANSION, expand};
use super::settings::Settings;
use super::sniff::{self, Sniffed};
use crate::entitlement::Entitlement;
use crate::error::{Error, Result};
use crate::incognito::Incognito;

const MAX_PREVIEW_IMAGE_BYTES: u64 = 8 << 20;
const MAX_PREVIEW_TEXT_BYTES: usize = 16 << 10;
const MAX_PREVIEW_PDF_BYTES: u64 = 32 << 20;
const MAX_PASTE_CHARS: usize = 100_000;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadsState {
    pub settings: Settings,
    pub downloads: Vec<Download>,
    pub default_folder: String,
}

/// What a finished file looks like inside the app.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Preview {
    Image {
        data_uri: String,
    },
    Text {
        text: String,
    },
    Pdf {
        data: String,
    },
    /// Audio, video, archives and the rest open in the system's own app.
    None,
}

#[tauri::command]
pub fn downloads_state(manager: State<'_, Manager>) -> DownloadsState {
    DownloadsState {
        settings: manager.settings(),
        downloads: manager.list(),
        default_folder: manager.default_root().to_string_lossy().into_owned(),
    }
}

/// Whether saving `new` adds or changes sorting rules. Rules are a Pro feature; clearing them,
/// or saving other settings while keeping the ones already there, stays free.
fn changes_rules(current: &Settings, new: &Settings) -> bool {
    !new.rules.is_empty() && new.rules != current.rules
}

#[tauri::command]
pub fn downloads_set_settings(
    manager: State<'_, Manager>,
    entitlement: State<'_, Entitlement>,
    settings: Settings,
) -> Result<Settings> {
    if changes_rules(&manager.settings(), &settings) {
        entitlement.require_pro()?;
    }
    manager.set_settings(settings)
}

#[tauri::command]
pub fn downloads_add(
    manager: State<'_, Manager>,
    incognito: State<'_, Incognito>,
    requests: Vec<AddRequest>,
) -> Result<Vec<Download>> {
    manager.add(requests, incognito.is_active())
}

/// Adds what the user typed or pasted: one address per line, each of which may be a batch
/// descriptor such as `https://example.com/img[001-020].jpg`. A descriptor that stands for more
/// than one address is a Pro feature.
#[tauri::command]
pub fn downloads_add_text(
    manager: State<'_, Manager>,
    incognito: State<'_, Incognito>,
    entitlement: State<'_, Entitlement>,
    text: String,
    page_url: Option<String>,
    page_title: Option<String>,
) -> Result<Vec<Download>> {
    if text.chars().count() > MAX_PASTE_CHARS {
        return Err(Error::Download(
            "that is too much text to add at once".to_owned(),
        ));
    }
    let mut requests = Vec::new();
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let urls = expand(line)?;
        if urls.len() > 1 {
            entitlement.require_pro()?;
        }
        for url in urls {
            requests.push(AddRequest {
                url,
                label: None,
                kind: None,
                page_url: page_url.clone(),
                page_title: page_title.clone(),
            });
        }
        if requests.len() > MAX_EXPANSION {
            return Err(Error::Download(format!(
                "at most {MAX_EXPANSION} addresses can be added at once"
            )));
        }
    }
    if requests.is_empty() {
        return Err(Error::Download(
            "there is no address to download".to_owned(),
        ));
    }
    manager.add(requests, incognito.is_active())
}

#[tauri::command]
pub fn downloads_pause(manager: State<'_, Manager>, id: Uuid) {
    manager.pause(id);
}

#[tauri::command]
pub fn downloads_resume(manager: State<'_, Manager>, id: Uuid) -> Result<()> {
    manager.resume(id)
}

#[tauri::command]
pub fn downloads_cancel(manager: State<'_, Manager>, id: Uuid) -> Result<()> {
    manager.cancel(id)
}

#[tauri::command]
pub fn downloads_remove(manager: State<'_, Manager>, id: Uuid) -> Result<()> {
    manager.remove(id)
}

#[tauri::command]
pub fn downloads_clear_finished(manager: State<'_, Manager>) -> Result<()> {
    manager.clear_finished()
}

fn finished_file(manager: &Manager, id: Uuid) -> Result<String> {
    manager
        .finished_path(id)
        .filter(|path| path.exists())
        .map(|path| path.to_string_lossy().into_owned())
        .ok_or_else(|| Error::Download("this file is no longer in the download folder".to_owned()))
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
#[tauri::command]
pub fn downloads_open(app: AppHandle, manager: State<'_, Manager>, id: Uuid) -> Result<()> {
    let path = finished_file(&manager, id)?;
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|_| Error::Download("this device has no app to open that file".to_owned()))
}

/// The opener plugin hands Android a bare path, which no app accepts; the app's file provider
/// gives the viewer a URI it may read. The call returns once the viewer is started.
#[cfg(target_os = "android")]
#[tauri::command]
pub async fn downloads_open(app: AppHandle, manager: State<'_, Manager>, id: Uuid) -> Result<()> {
    let path = std::path::PathBuf::from(finished_file(&manager, id)?);
    tokio::task::spawn_blocking(move || app.siteview().open_file(&path))
        .await
        .map_err(|error| Error::Download(error.to_string()))?
        .map_err(|_| Error::Download("this device has no app to open that file".to_owned()))
}

/// iOS has no way to open a path in another app; the system share sheet offers "Open in", Save to
/// Files and Quick Look. The call returns when the sheet is dismissed.
#[cfg(target_os = "ios")]
#[tauri::command]
pub async fn downloads_open(app: AppHandle, manager: State<'_, Manager>, id: Uuid) -> Result<()> {
    let path = std::path::PathBuf::from(finished_file(&manager, id)?);
    tokio::task::spawn_blocking(move || app.siteview().share_file(&path))
        .await
        .map_err(|error| Error::Download(error.to_string()))??;
    Ok(())
}

#[tauri::command]
pub fn downloads_reveal(app: AppHandle, manager: State<'_, Manager>, id: Uuid) -> Result<()> {
    let path = finished_file(&manager, id)?;
    app.opener()
        .reveal_item_in_dir(path)
        .map_err(|_| Error::Download("this device cannot show a file in its folder".to_owned()))
}

fn image_mime(extension: &str) -> Option<&'static str> {
    match extension.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "bmp" => Some("image/bmp"),
        "svg" => Some("image/svg+xml"),
        "avif" => Some("image/avif"),
        _ => None,
    }
}

/// The preview of a file: images up to 8 MiB as a data address (an image tag never runs the
/// scripts an SVG may carry), and the start of plain text. Anything else has none.
pub(super) fn preview_of(path: &Path) -> Result<Preview> {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    let size = std::fs::metadata(path)?.len();
    if extension.eq_ignore_ascii_case("pdf") && size <= MAX_PREVIEW_PDF_BYTES {
        use std::io::Read;
        let mut bytes = Vec::with_capacity(size as usize);
        std::fs::File::open(path)?
            .take(MAX_PREVIEW_PDF_BYTES + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_PREVIEW_PDF_BYTES || !bytes.starts_with(b"%PDF-") {
            return Ok(Preview::None);
        }
        return Ok(Preview::Pdf {
            data: STANDARD.encode(bytes),
        });
    }
    if let Some(mime) = image_mime(extension)
        && size <= MAX_PREVIEW_IMAGE_BYTES
    {
        let bytes = std::fs::read(path)?;
        return Ok(Preview::Image {
            data_uri: format!("data:{mime};base64,{}", STANDARD.encode(bytes)),
        });
    }
    if matches!(
        extension.to_ascii_lowercase().as_str(),
        "txt" | "csv" | "md" | "log"
    ) {
        use std::io::Read;
        let mut bytes = Vec::new();
        std::fs::File::open(path)?
            .take(MAX_PREVIEW_TEXT_BYTES as u64)
            .read_to_end(&mut bytes)?;
        return Ok(Preview::Text {
            text: String::from_utf8_lossy(&bytes).into_owned(),
        });
    }
    Ok(Preview::None)
}

#[tauri::command]
pub async fn downloads_preview(manager: State<'_, Manager>, id: Uuid) -> Result<Preview> {
    let path = manager.finished_path(id).ok_or_else(|| {
        Error::Download("this file is no longer in the download folder".to_owned())
    })?;
    tokio::task::spawn_blocking(move || preview_of(&path))
        .await
        .map_err(|_| Error::Download("the preview could not be made".to_owned()))?
}

/// Lists the media on the page in front. Async, like every command that evaluates in the page: the
/// iOS plugin answers from the main thread, so a synchronous command would wait for itself.
#[tauri::command]
pub async fn downloads_sniff(app: AppHandle) -> Result<Sniffed> {
    let json = app.siteview().evaluate(EvaluateRequest {
        script: sniff::SCRIPT.to_owned(),
        page_world: false,
    })?;
    Ok(sniff::parse(&json))
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaCandidate {
    pub url: String,
    pub host: String,
    pub kind: String,
    pub size: Option<u64>,
    pub label: String,
}
pub fn validate_media_candidate(raw: &str, kind: &str, label: &str) -> Result<MediaCandidate> {
    let url = url::Url::parse(raw)
        .map_err(|_| Error::Download("the media address is invalid".to_owned()))?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none_or(str::is_empty)
        || raw.chars().count() > 2048
    {
        return Err(Error::Download(
            "only direct HTTP or HTTPS media addresses can be saved; blob and data media cannot be fetched".to_owned(),
        ));
    }
    let host = url.host_str().unwrap_or_default().to_owned();
    Ok(MediaCandidate {
        url: url.into(),
        host,
        kind: match kind {
            "video" | "audio" | "image" => kind.to_owned(),
            _ => "media".to_owned(),
        },
        size: None,
        label: label
            .chars()
            .filter(|c| !c.is_control())
            .take(200)
            .collect(),
    })
}

#[tauri::command]
pub async fn save_media_candidate(app: AppHandle) -> Result<Option<MediaCandidate>> {
    #[derive(Deserialize)]
    struct Raw {
        url: String,
        kind: String,
        #[serde(default)]
        label: String,
    }
    let json = app.siteview().evaluate(EvaluateRequest {
        script: super::media_candidate::SCRIPT.to_owned(),
        page_world: false,
    })?;
    let Ok(raw) = serde_json::from_str::<Raw>(&json) else {
        return Ok(None);
    };
    validate_media_candidate(&raw.url, &raw.kind, &raw.label).map(Some)
}

#[tauri::command]
pub fn save_media_confirm(
    manager: State<'_, Manager>,
    incognito: State<'_, Incognito>,
    candidate: MediaCandidate,
    page_url: String,
    page_title: String,
) -> Result<Vec<Download>> {
    let valid = validate_media_candidate(&candidate.url, &candidate.kind, &candidate.label)?;
    manager.add(
        vec![AddRequest {
            url: valid.url,
            label: Some(valid.label),
            kind: Some(match valid.kind.as_str() {
                "image" => super::kind::Kind::Image,
                "audio" => super::kind::Kind::Audio,
                "video" => super::kind::Kind::Video,
                _ => super::kind::Kind::Other,
            }),
            page_url: Some(page_url),
            page_title: Some(page_title),
        }],
        incognito.is_active(),
    )
}
/// A small picture of an image the sniffer listed, as a data address, or `None` when the address
/// is not an image the shell may show. The shell's CSP allows no remote images, so Rust fetches it.
#[tauri::command]
pub async fn downloads_thumbnail(
    manager: State<'_, Manager>,
    url: String,
    page_url: Option<String>,
) -> Result<Option<String>> {
    super::thumbnail::fetch(manager.client(), &url, page_url.as_deref()).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::downloads::settings::Rule;

    fn sorting_rule() -> Rule {
        Rule {
            id: Uuid::new_v4(),
            name: "Music".to_owned(),
            enabled: true,
            host: None,
            kinds: Vec::new(),
            regex: None,
            mask: None,
            folder: Some("Music".to_owned()),
        }
    }

    #[test]
    fn only_adding_or_changing_sorting_rules_needs_pro() {
        let mut current = Settings::default();
        let mut next = current.clone();
        assert!(!changes_rules(&current, &next));
        next.rules.push(sorting_rule());
        assert!(changes_rules(&current, &next));
        current.rules = next.rules.clone();
        assert!(
            !changes_rules(&current, &next),
            "saving other settings while keeping the rules is free"
        );
        next.rules.clear();
        assert!(!changes_rules(&current, &next), "removing rules is free");
        next.rules.push(Rule {
            name: "Other".to_owned(),
            ..sorting_rule()
        });
        assert!(changes_rules(&current, &next));
    }

    #[test]
    fn a_batch_descriptor_stands_for_many_and_a_plain_address_for_one() {
        assert_eq!(expand("https://a/b.jpg").unwrap().len(), 1);
        assert!(expand("https://a/b[01-03].jpg").unwrap().len() > 1);
    }

    #[test]
    fn images_become_data_addresses_text_is_cut_and_the_rest_has_no_preview() {
        let dir = tempfile::tempdir().unwrap();
        let image = dir.path().join("a.PNG");
        std::fs::write(&image, [1, 2, 3]).unwrap();
        assert_eq!(
            preview_of(&image).unwrap(),
            Preview::Image {
                data_uri: "data:image/png;base64,AQID".to_owned()
            }
        );
        let text = dir.path().join("a.txt");
        std::fs::write(&text, "x".repeat(MAX_PREVIEW_TEXT_BYTES + 10)).unwrap();
        let Preview::Text { text } = preview_of(&text).unwrap() else {
            panic!("expected text");
        };
        assert_eq!(text.len(), MAX_PREVIEW_TEXT_BYTES);
        let pdf = dir.path().join("chosen.pdf");
        std::fs::write(&pdf, b"%PDF-1.7\n% fixture").unwrap();
        let Preview::Pdf { data } = preview_of(&pdf).unwrap() else {
            panic!("expected PDF");
        };
        assert_eq!(STANDARD.decode(data).unwrap(), b"%PDF-1.7\n% fixture");
        let bad_pdf = dir.path().join("bad.pdf");
        std::fs::write(&bad_pdf, b"not a pdf").unwrap();
        assert_eq!(preview_of(&bad_pdf).unwrap(), Preview::None);
        let large_pdf = dir.path().join("large.pdf");
        std::fs::write(&large_pdf, vec![0; MAX_PREVIEW_PDF_BYTES as usize + 1]).unwrap();
        assert_eq!(preview_of(&large_pdf).unwrap(), Preview::None);
        let movie = dir.path().join("a.mp4");
        std::fs::write(&movie, [0]).unwrap();
        assert_eq!(preview_of(&movie).unwrap(), Preview::None);
    }
    #[test]
    fn media_candidate_accepts_direct_web_addresses_and_rejects_local_or_blob_sources() {
        let candidate =
            validate_media_candidate("https://cdn.example/video.mp4", "video", "clip").unwrap();
        assert_eq!(candidate.host, "cdn.example");
        assert_eq!(candidate.kind, "video");
        assert!(candidate.size.is_none());
        for address in [
            "blob:https://site.example/id",
            "data:image/png;base64,AA",
            "file:///tmp/video.mp4",
            "javascript:alert(1)",
        ] {
            assert!(validate_media_candidate(address, "video", "").is_err());
        }
        assert!(
            validate_media_candidate(&format!("https://a/{}", "x".repeat(2048)), "video", "")
                .is_err()
        );
    }
}
