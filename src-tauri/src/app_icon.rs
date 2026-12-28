//! The home-screen icon: the default one, or an alternative a Pro user picked.
//!
//! The alternatives are listed in `assets/app-icons.json` and rendered by `scripts/app-icons.mjs`
//! into the iOS asset catalog (`AppIcon-<id>.appiconset`) and the Android launcher aliases
//! (`icon.<id>` in `AndroidManifest.xml`). [`ICONS`] must name the same set; the tests check it.
//!
//! Choosing an alternative needs Pro. Going back to the default never does, so a lapsed
//! subscription cannot trap anyone on a Pro icon. The commands are async because the plugin waits
//! for native code that runs on the main thread.

use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_app_icon::{AppIconExt, IconState};

use crate::entitlement::Entitlement;
use crate::error::{Error, Result};

const ICONS: &[&str] = &[
    "midnight", "neon", "gold", "sunset", "forest", "grape", "rose", "graphite",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppIconView {
    pub supported: bool,
    pub current: Option<String>,
}

impl From<IconState> for AppIconView {
    fn from(state: IconState) -> Self {
        Self {
            supported: state.supported,
            current: state.name,
        }
    }
}

/// The icon to switch to, once it is known and allowed: `None` is the default icon.
fn choose(name: Option<&str>, pro: bool) -> Result<Option<&str>> {
    let Some(name) = name else {
        return Ok(None);
    };
    if !ICONS.contains(&name) {
        return Err(Error::UnknownAppIcon);
    }
    if !pro {
        return Err(Error::ProRequired);
    }
    Ok(Some(name))
}

#[tauri::command]
pub async fn get_app_icon(app: AppHandle) -> Result<AppIconView> {
    Ok(app.app_icon().current(ICONS)?.into())
}

#[tauri::command]
pub async fn set_app_icon(
    app: AppHandle,
    entitlement: State<'_, Entitlement>,
    name: Option<String>,
) -> Result<AppIconView> {
    let chosen = choose(name.as_deref(), entitlement.require_pro().is_ok())?;
    Ok(app.app_icon().set(chosen, ICONS)?.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Deserialize)]
    struct Catalog {
        id: String,
    }

    #[test]
    fn the_catalog_the_artwork_is_rendered_from_names_the_same_icons() {
        let catalog: Vec<Catalog> =
            serde_json::from_str(include_str!("../../assets/app-icons.json")).unwrap();
        let ids: Vec<&str> = catalog.iter().map(|icon| icon.id.as_str()).collect();
        assert_eq!(ids, ICONS);
    }

    #[test]
    fn ios_builds_every_icon_into_the_app() {
        let project = include_str!("../gen/apple/project.yml");
        for id in ICONS {
            assert!(project.contains(&format!("AppIcon-{id}")), "{id}");
        }
    }

    #[test]
    fn android_has_a_launcher_alias_per_icon_and_one_for_the_default() {
        let manifest = include_str!("../gen/android/app/src/main/AndroidManifest.xml");
        for id in ICONS.iter().chain(&["default"]) {
            assert!(
                manifest.contains(&format!("android:name=\".icon.{id}\"")),
                "{id}"
            );
        }
    }

    #[test]
    fn the_default_icon_is_always_allowed() {
        assert_eq!(choose(None, false).unwrap(), None);
    }

    #[test]
    fn an_alternative_needs_pro() {
        assert_eq!(choose(Some("neon"), true).unwrap(), Some("neon"));
        assert!(matches!(
            choose(Some("neon"), false),
            Err(Error::ProRequired)
        ));
    }

    #[test]
    fn a_name_outside_the_catalog_is_refused_even_for_pro() {
        assert!(matches!(
            choose(Some("../neon"), true),
            Err(Error::UnknownAppIcon)
        ));
        assert!(matches!(
            choose(Some("default"), true),
            Err(Error::UnknownAppIcon)
        ));
    }
}
