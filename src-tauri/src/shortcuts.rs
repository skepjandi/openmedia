//! The phone's shortcut list (Siri and Shortcuts, Spotlight, the Android launcher). The shell hands
//! over the ids and short names of the saved favorites and focus modes; the platform code lists them
//! and, when one is chosen, either opens the favorite through a plain link or leaves a note that
//! only the app and its own intents can write. Nothing here reaches the network, and the incognito
//! favorites are never handed over (the shell passes only the normal set).

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::error::Result;

#[cfg(any(mobile, test))]
const MAX_ITEMS: usize = 200;
#[cfg(any(mobile, test))]
const MAX_NAME_CHARS: usize = 80;
#[cfg(any(mobile, test))]
const MAX_ID_CHARS: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortcutItem {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PendingKind {
    Favorite,
    Focus,
}

/// What a system shortcut asked for, as the shell reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingShortcut {
    pub kind: PendingKind,
    pub id: String,
}

#[cfg(any(mobile, test))]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Published<'a> {
    favorites: &'a [ShortcutItem],
    focus_modes: &'a [ShortcutItem],
}

#[cfg(any(mobile, test))]
fn safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_CHARS
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'~' | b'-'))
}

/// Keeps entries with a safe id and a non-empty name, trims and bounds the name, and caps the count.
#[cfg(any(mobile, test))]
fn clean(items: Vec<ShortcutItem>) -> Vec<ShortcutItem> {
    items
        .into_iter()
        .filter_map(|item| {
            let name: String = item.name.trim().chars().take(MAX_NAME_CHARS).collect();
            (safe_id(&item.id) && !name.is_empty()).then_some(ShortcutItem { id: item.id, name })
        })
        .take(MAX_ITEMS)
        .collect()
}

#[cfg(any(mobile, test))]
fn published_json(favorites: Vec<ShortcutItem>, focus_modes: Vec<ShortcutItem>) -> Result<String> {
    let favorites = clean(favorites);
    let focus_modes = clean(focus_modes);
    Ok(serde_json::to_string(&Published {
        favorites: &favorites,
        focus_modes: &focus_modes,
    })?)
}

/// The note a system intent left, if it is well formed. Anything else is dropped.
#[cfg(any(mobile, test))]
fn pending_from_json(raw: &str) -> Option<PendingShortcut> {
    let pending: PendingShortcut = serde_json::from_str(raw).ok()?;
    safe_id(&pending.id).then_some(pending)
}

/// Replaces the list the system shows. Only phones have one.
#[tauri::command]
pub fn shortcuts_publish(
    app: AppHandle,
    favorites: Vec<ShortcutItem>,
    focus_modes: Vec<ShortcutItem>,
) -> Result<()> {
    #[cfg(mobile)]
    {
        use tauri_plugin_siteview::SiteviewExt;
        app.siteview()
            .publish_shortcuts(published_json(favorites, focus_modes)?)?;
    }
    #[cfg(not(mobile))]
    let _ = (app, favorites, focus_modes);
    Ok(())
}

/// What the last system shortcut asked for, once.
#[tauri::command]
pub fn shortcuts_take_pending(app: AppHandle) -> Result<Option<PendingShortcut>> {
    #[cfg(mobile)]
    {
        use tauri_plugin_siteview::SiteviewExt;
        Ok(pending_from_json(&app.siteview().take_pending_shortcut()?))
    }
    #[cfg(not(mobile))]
    {
        let _ = app;
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, name: &str) -> ShortcutItem {
        ShortcutItem {
            id: id.into(),
            name: name.into(),
        }
    }

    #[test]
    fn clean_drops_unsafe_ids_and_empty_names_and_bounds_the_rest() {
        let long = "x".repeat(200);
        let cleaned = clean(vec![
            item("a-1", "  Mail  "),
            item("../etc", "Bad id"),
            item("b", "   "),
            item("", "No id"),
            item("c", &long),
        ]);
        assert_eq!(cleaned.len(), 2);
        assert_eq!(cleaned[0], item("a-1", "Mail"));
        assert_eq!(cleaned[1].name.chars().count(), MAX_NAME_CHARS);
    }

    #[test]
    fn clean_caps_the_count() {
        let many: Vec<_> = (0..MAX_ITEMS + 50)
            .map(|index| item(&format!("id{index}"), "Name"))
            .collect();
        assert_eq!(clean(many).len(), MAX_ITEMS);
    }

    #[test]
    fn published_json_has_only_ids_and_names() {
        let json = published_json(vec![item("f1", "News")], vec![item("m1", "Work")]).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "favorites": [{ "id": "f1", "name": "News" }],
                "focusModes": [{ "id": "m1", "name": "Work" }],
            })
        );
    }

    #[test]
    fn pending_accepts_the_two_kinds_and_refuses_the_rest() {
        assert_eq!(
            pending_from_json(r#"{"kind":"focus","id":"m1"}"#),
            Some(PendingShortcut {
                kind: PendingKind::Focus,
                id: "m1".into()
            })
        );
        assert!(pending_from_json(r#"{"kind":"favorite","id":"f1"}"#).is_some());
        for bad in [
            "",
            "{}",
            r#"{"kind":"delete","id":"m1"}"#,
            r#"{"kind":"focus","id":"../x"}"#,
            r#"{"kind":"focus","id":""}"#,
            r#"{"kind":"focus","id":"m1","extra":1}"#,
        ] {
            assert!(pending_from_json(bad).is_none(), "{bad}");
        }
    }
}
