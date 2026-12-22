//! The hover preview: pointing at a picture or a video a page shows small enlarges it next to the
//! pointer. It is off until the reader switches it on, for every site or for one, and it can be
//! tied to a held key so it only shows when asked for. The preview ignores the pointer, so the
//! page keeps every click, scroll and key; only the top frame acts.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

const PAGE_SCRIPT: &str = include_str!("page.js");

/// When the preview shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HoverPreviewMode {
    /// Pages are left as the site made them.
    #[default]
    Off,
    /// The preview shows as soon as the pointer rests on a picture or video.
    Hover,
    /// The preview shows only while the reader holds Shift over a picture or video.
    Key,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PageConfig<'a> {
    mode: HoverPreviewMode,
    sites: &'a BTreeMap<String, HoverPreviewMode>,
}

/// The script for every page. It runs whatever the mode is, so that a page already open loses a
/// preview an earlier run put on it.
pub fn page_script(mode: HoverPreviewMode, sites: &BTreeMap<String, HoverPreviewMode>) -> String {
    let config = serde_json::to_string(&PageConfig { mode, sites }).unwrap_or_else(|_| "{}".into());
    format!("({PAGE_SCRIPT})({config});")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_config_carries_the_global_mode_and_the_site_choices() {
        let sites = BTreeMap::from([("example.com".to_string(), HoverPreviewMode::Key)]);
        let script = page_script(HoverPreviewMode::Hover, &sites);
        assert!(script.contains(r#""mode":"hover""#));
        assert!(script.contains(r#""sites":{"example.com":"key"}"#));
        assert!(script.contains("(function (cfg)"));
    }

    #[test]
    fn modes_are_saved_by_name_and_default_to_off() {
        assert_eq!(
            serde_json::to_string(&HoverPreviewMode::Key).unwrap(),
            r#""key""#
        );
        assert_eq!(HoverPreviewMode::default(), HoverPreviewMode::Off);
    }

    #[test]
    fn the_script_for_each_mode_parses() {
        for mode in [
            HoverPreviewMode::Off,
            HoverPreviewMode::Hover,
            HoverPreviewMode::Key,
        ] {
            let script = page_script(mode, &BTreeMap::new());
            crate::js_syntax::assert_parses("hover-preview-page", &script);
        }
    }
}
