//! Whether a video or sound may start on its own. "Ask to play" pauses media that starts without
//! a tap or key press of the reader's, in every frame of the page, so a player that starts itself
//! waits for the reader. Allow leaves the page and the browser as they are. The choice is global,
//! or per site when the user chose one for it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

const PAGE_SCRIPT: &str = include_str!("page.js");

/// What happens to media that starts without the reader's tap or key press.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AutoplayMode {
    /// The page starts its media as the browser allows.
    #[default]
    Allow,
    /// Media that starts without the reader's tap is paused.
    Ask,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PageConfig<'a> {
    mode: AutoplayMode,
    sites: &'a BTreeMap<String, AutoplayMode>,
}

/// The script for every page. It runs whatever the mode is, so that a page already open loses a
/// guard an earlier run put on it.
pub fn page_script(mode: AutoplayMode, sites: &BTreeMap<String, AutoplayMode>) -> String {
    let config = serde_json::to_string(&PageConfig { mode, sites }).unwrap_or_else(|_| "{}".into());
    format!("({PAGE_SCRIPT})({config});")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_config_carries_the_global_mode_and_the_site_choices() {
        let sites = BTreeMap::from([("example.com".to_string(), AutoplayMode::Allow)]);
        let script = page_script(AutoplayMode::Ask, &sites);
        assert!(script.contains(r#""mode":"ask""#));
        assert!(script.contains(r#""sites":{"example.com":"allow"}"#));
        assert!(script.contains("(function (cfg)"));
    }

    #[test]
    fn modes_are_saved_by_name() {
        assert_eq!(
            serde_json::to_string(&AutoplayMode::Ask).unwrap(),
            r#""ask""#
        );
        assert_eq!(AutoplayMode::default(), AutoplayMode::Allow);
    }
}
