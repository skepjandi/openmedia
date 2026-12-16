//! Global Privacy Control: a one-bit signal that the reader does not want their data sold or
//! shared. When it is on, pages can read `navigator.globalPrivacyControl`; nothing leaves the
//! device and no request is changed (the `Sec-GPC` header is not sent). It is off until the reader
//! turns it on, globally or for one site.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

const PAGE_SCRIPT: &str = include_str!("page.js");

/// Whether pages are told the reader opts out of the sale or sharing of their data.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GpcMode {
    /// Pages are left as they are.
    #[default]
    Off,
    /// `navigator.globalPrivacyControl` reads `true`.
    On,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PageConfig<'a> {
    mode: GpcMode,
    sites: &'a BTreeMap<String, GpcMode>,
}

/// The script for every page. It runs whatever the mode is, so that a page already open loses the
/// signal an earlier run gave it.
pub fn page_script(mode: GpcMode, sites: &BTreeMap<String, GpcMode>) -> String {
    let config = serde_json::to_string(&PageConfig { mode, sites }).unwrap_or_else(|_| "{}".into());
    format!("({PAGE_SCRIPT})({config});")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_config_carries_the_global_mode_and_the_site_choices() {
        let sites = BTreeMap::from([("example.com".to_string(), GpcMode::Off)]);
        let script = page_script(GpcMode::On, &sites);
        assert!(script.contains(r#""mode":"on""#));
        assert!(script.contains(r#""sites":{"example.com":"off"}"#));
        crate::js_syntax::assert_parses("gpc-page", &script);
    }

    #[test]
    fn modes_are_saved_by_name_and_off_is_the_default() {
        assert_eq!(serde_json::to_string(&GpcMode::On).unwrap(), r#""on""#);
        assert_eq!(GpcMode::default(), GpcMode::Off);
    }
}
