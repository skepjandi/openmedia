//! Profile-local, bounded reading snapshots. Captures contain inert article markup only; they
//! never include cookies, page scripts, or a second fetch of the page's resources.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use url::Url;
use uuid::Uuid;

use crate::{
    error::{Error, Result},
    incognito::Incognito,
    library::write_atomically,
    profiles::Profiles,
    reader_mode::{Article, MAX_TEXT_CHARS},
};

const DIR: &str = "offline-reading";
const MAX_ARCHIVES: usize = 20;
const MAX_URL_BYTES: usize = 2048;
const MAX_TITLE_CHARS: usize = 300;
const MAX_HTML_CHARS: usize = 100_000;

pub(crate) fn clear_profile(app: &AppHandle, profile: Uuid) -> Result<()> {
    clear_profile_at(
        &app.path().app_data_dir().map_err(std::io::Error::other)?,
        profile,
    )
}

pub(crate) fn clear_profile_at(root: &Path, profile: Uuid) -> Result<()> {
    match fs::remove_dir_all(
        profile_path(root, profile)
            .parent()
            .ok_or(Error::InvalidOfflinePage)?,
    ) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

fn valid_page_url(url: &str) -> bool {
    Url::parse(url).is_ok_and(|parsed| {
        matches!(parsed.scheme(), "http" | "https")
            && parsed.host_str().is_some()
            && parsed.username().is_empty()
            && parsed.password().is_none()
    })
}

fn valid_archive(url: &str, article: &Article) -> bool {
    valid_page_url(url)
        && url.len() <= MAX_URL_BYTES
        && article.title.chars().count() <= MAX_TITLE_CHARS
        && article.html.chars().count() <= MAX_HTML_CHARS
        && article.text.chars().count() <= MAX_TEXT_CHARS
        && !article.title.trim().is_empty()
        && !article.html.trim().is_empty()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPage {
    pub id: Uuid,
    pub url: String,
    pub saved_at: u64,
    pub article: Article,
}

#[derive(Serialize, Deserialize, Default)]
struct SavedPages {
    #[serde(default)]
    pages: Vec<SavedPage>,
}

fn path(app: &AppHandle, profile: Uuid) -> Result<PathBuf> {
    Ok(profile_path(
        &app.path().app_data_dir().map_err(std::io::Error::other)?,
        profile,
    ))
}

fn profile_path(root: &Path, profile: Uuid) -> PathBuf {
    root.join(DIR).join(profile.to_string()).join("pages.json")
}

fn load(path: &Path) -> Result<SavedPages> {
    match fs::read(path) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(SavedPages::default()),
        Err(error) => Err(error.into()),
    }
}

fn save(path: &Path, pages: &SavedPages) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    write_atomically(path, &serde_json::to_vec(pages)?)?;
    Ok(())
}

#[tauri::command]
pub fn offline_pages_list(
    app: AppHandle,
    profiles: State<'_, Profiles>,
    incognito: State<'_, Incognito>,
) -> Result<Vec<SavedPage>> {
    if incognito.is_active() {
        return Err(Error::OfflineUnavailableInIncognito);
    }
    Ok(load(&path(&app, profiles.active()?)?)?.pages)
}

fn insert(pages: &mut SavedPages, saved: SavedPage) {
    pages.pages.retain(|page| page.url != saved.url);
    pages.pages.insert(0, saved);
    pages.pages.truncate(MAX_ARCHIVES);
}

#[tauri::command]
pub fn offline_page_save(
    app: AppHandle,
    profiles: State<'_, Profiles>,
    incognito: State<'_, Incognito>,
    url: String,
    article: Article,
) -> Result<SavedPage> {
    if incognito.is_active() {
        return Err(Error::OfflineUnavailableInIncognito);
    }
    if !valid_archive(&url, &article) {
        return Err(Error::InvalidOfflinePage);
    }
    let path = path(&app, profiles.active()?)?;
    let mut pages = load(&path)?;
    let saved = SavedPage {
        id: Uuid::new_v4(),
        url,
        saved_at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        article,
    };
    insert(&mut pages, saved.clone());
    save(&path, &pages)?;
    Ok(saved)
}

#[tauri::command]
pub fn offline_page_remove(
    app: AppHandle,
    profiles: State<'_, Profiles>,
    incognito: State<'_, Incognito>,
    id: Uuid,
) -> Result<()> {
    if incognito.is_active() {
        return Err(Error::OfflineUnavailableInIncognito);
    }
    let path = path(&app, profiles.active()?)?;
    let mut pages = load(&path)?;
    pages.pages.retain(|page| page.id != id);
    save(&path, &pages)
}

#[tauri::command]
pub fn offline_page_for_url(
    app: AppHandle,
    profiles: State<'_, Profiles>,
    incognito: State<'_, Incognito>,
    url: String,
) -> Result<Option<SavedPage>> {
    if incognito.is_active() {
        return Err(Error::OfflineUnavailableInIncognito);
    }
    if !valid_page_url(&url) || url.len() > MAX_URL_BYTES {
        return Err(Error::InvalidOfflinePage);
    }
    Ok(load(&path(&app, profiles.active()?)?)?
        .pages
        .into_iter()
        .find(|page| page.url == url))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved_page(url: &str) -> SavedPage {
        SavedPage {
            id: Uuid::new_v4(),
            url: url.into(),
            saved_at: 1_797_321_600,
            article: Article {
                title: "Story".into(),
                html: "<p>Text</p>".into(),
                text: "Text".into(),
            },
        }
    }

    #[test]
    fn saving_again_replaces_same_url_and_keeps_archive_count_bounded() {
        let mut pages = SavedPages::default();
        for index in 0..MAX_ARCHIVES {
            insert(
                &mut pages,
                saved_page(&format!("https://example.test/{index}")),
            );
        }
        let replacement = saved_page("https://example.test/10");
        let replacement_id = replacement.id;
        insert(&mut pages, replacement);

        assert_eq!(pages.pages.len(), MAX_ARCHIVES);
        assert_eq!(pages.pages[0].id, replacement_id);
        assert_eq!(
            pages
                .pages
                .iter()
                .filter(|page| page.url == "https://example.test/10")
                .count(),
            1
        );
        insert(&mut pages, saved_page("https://example.test/20"));
        assert_eq!(pages.pages.len(), MAX_ARCHIVES);
        assert!(
            !pages
                .pages
                .iter()
                .any(|page| page.url == "https://example.test/0")
        );
    }

    #[test]
    fn profile_files_are_isolated_and_survive_reload() {
        let directory = tempfile::tempdir().unwrap();
        let first_path = profile_path(directory.path(), Uuid::new_v4());
        let second_path = profile_path(directory.path(), Uuid::new_v4());
        save(
            &first_path,
            &SavedPages {
                pages: vec![saved_page("https://example.test/story")],
            },
        )
        .unwrap();

        assert_eq!(load(&first_path).unwrap().pages.len(), 1);
        assert!(load(&second_path).unwrap().pages.is_empty());
    }

    #[test]
    fn clearing_one_profile_deletes_only_its_archives() {
        let directory = tempfile::tempdir().unwrap();
        let first = Uuid::new_v4();
        let second = Uuid::new_v4();
        let first_path = profile_path(directory.path(), first);
        let second_path = profile_path(directory.path(), second);
        save(
            &first_path,
            &SavedPages {
                pages: vec![saved_page("https://example.test/first")],
            },
        )
        .unwrap();
        save(
            &second_path,
            &SavedPages {
                pages: vec![saved_page("https://example.test/second")],
            },
        )
        .unwrap();

        clear_profile_at(directory.path(), first).unwrap();

        assert!(load(&first_path).unwrap().pages.is_empty());
        assert_eq!(
            load(&second_path).unwrap().pages[0].url,
            "https://example.test/second"
        );
    }

    #[test]
    fn rejects_non_web_and_credentialed_addresses() {
        assert!(valid_page_url("https://example.test/story"));
        assert!(!valid_page_url("file:///etc/passwd"));
        assert!(!valid_page_url("https://user:secret@example.test/story"));
        assert!(!valid_page_url("https://"));
    }

    #[test]
    fn rejects_oversized_or_empty_saved_content() {
        let article = Article {
            title: "Story".into(),
            html: "<p>Text</p>".into(),
            text: "Text".into(),
        };
        assert!(valid_archive("https://example.test/story", &article));
        assert!(!valid_archive(
            &format!("https://example.test/{}", "x".repeat(MAX_URL_BYTES)),
            &article,
        ));
        assert!(!valid_archive(
            "https://example.test/story",
            &Article {
                title: "Story".into(),
                html: "x".repeat(MAX_HTML_CHARS + 1),
                text: String::new(),
            },
        ));
        assert!(!valid_archive(
            "https://example.test/story",
            &Article {
                title: " ".into(),
                html: "<p>Text</p>".into(),
                text: "Text".into(),
            },
        ));
        assert!(!valid_archive(
            "https://example.test/story",
            &Article {
                title: "Story".into(),
                html: "<p>Text</p>".into(),
                text: "x".repeat(MAX_TEXT_CHARS + 1),
            },
        ));
    }
}
