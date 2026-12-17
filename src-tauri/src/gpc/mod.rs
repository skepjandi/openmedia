//! Global Privacy Control: a one-bit signal that the reader does not want their data sold or
//! shared. When it is on, pages can read `navigator.globalPrivacyControl`, and the `Sec-GPC: 1`
//! header is added to their requests where the platform allows it (see [`request_header`]). It is
//! off until the reader turns it on, globally or for one site.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use url::Url;

const PAGE_SCRIPT: &str = include_str!("page.js");

/// The header name and value added to a request when the signal is on.
pub const HEADER: (&str, &str) = ("Sec-GPC", "1");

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

/// The mode a page on `host` resolves to: the choice of the longest site whose domain `host` is
/// in, else the global mode. Mirrors the resolver in `page.js`, which must agree with it.
pub fn mode_for_host(global: GpcMode, sites: &BTreeMap<String, GpcMode>, host: &str) -> GpcMode {
    sites
        .iter()
        .filter(|(site, _)| is_within(host, site))
        .max_by_key(|(site, _)| site.len())
        .map_or(global, |(_, mode)| *mode)
}

fn is_within(host: &str, site: &str) -> bool {
    host.strip_suffix(site)
        .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

/// The header a site view adds to `request` while `page` is shown, or `None` for no header.
///
/// Sent only on `https` requests whose page and request sites both resolve to On. Checking the
/// request's own site keeps a navigation into a site the reader turned Off quiet, because the
/// platform still reports the previous page as the one a request belongs to. Checking the page
/// keeps the frames and resources of an Off page quiet too.
pub fn request_header(
    global: GpcMode,
    sites: &BTreeMap<String, GpcMode>,
    page: &Url,
    request: &Url,
) -> Option<(&'static str, &'static str)> {
    if request.scheme() != "https" {
        return None;
    }
    let on = |host: Option<&str>| {
        host.is_some_and(|host| mode_for_host(global, sites, host) == GpcMode::On)
    };
    (on(page.host_str()) && on(request.host_str())).then_some(HEADER)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    #[test]
    fn the_header_follows_the_global_mode_when_no_site_chooses() {
        let none = BTreeMap::new();
        let page = url("https://news.example/");
        let request = url("https://cdn.example/a.js");
        assert_eq!(request_header(GpcMode::Off, &none, &page, &request), None);
        assert_eq!(
            request_header(GpcMode::On, &none, &page, &request),
            Some(("Sec-GPC", "1"))
        );
    }

    #[test]
    fn a_site_choice_wins_over_the_global_mode_for_its_domain_and_subdomains() {
        let sites = BTreeMap::from([("example.com".to_string(), GpcMode::Off)]);
        let page = url("https://shop.example.com/");
        let request = url("https://shop.example.com/a.js");
        assert_eq!(request_header(GpcMode::On, &sites, &page, &request), None);
        let on_elsewhere = url("https://other.org/");
        assert_eq!(
            request_header(GpcMode::On, &sites, &on_elsewhere, &on_elsewhere),
            Some(("Sec-GPC", "1"))
        );
    }

    #[test]
    fn the_longest_matching_site_decides() {
        let sites = BTreeMap::from([
            ("example.com".to_string(), GpcMode::Off),
            ("news.example.com".to_string(), GpcMode::On),
        ]);
        assert_eq!(
            mode_for_host(GpcMode::Off, &sites, "a.news.example.com"),
            GpcMode::On
        );
        assert_eq!(
            mode_for_host(GpcMode::On, &sites, "example.com"),
            GpcMode::Off
        );
        assert_eq!(
            mode_for_host(GpcMode::On, &sites, "notexample.com"),
            GpcMode::On
        );
    }

    #[test]
    fn only_https_requests_get_the_header() {
        let sites = BTreeMap::new();
        let page = url("https://news.example/");
        assert_eq!(
            request_header(GpcMode::On, &sites, &page, &url("http://news.example/a")),
            None
        );
    }

    #[test]
    fn a_request_to_an_off_site_gets_no_header_from_an_on_page() {
        let sites = BTreeMap::from([("tracker.example".to_string(), GpcMode::Off)]);
        let page = url("https://news.example/");
        assert_eq!(
            request_header(
                GpcMode::On,
                &sites,
                &page,
                &url("https://tracker.example/p")
            ),
            None
        );
    }

    #[test]
    fn a_page_that_is_off_sends_nothing_to_an_on_site() {
        let sites = BTreeMap::from([("quiet.example".to_string(), GpcMode::Off)]);
        let page = url("https://quiet.example/");
        assert_eq!(
            request_header(GpcMode::On, &sites, &page, &url("https://news.example/a")),
            None
        );
    }

    #[test]
    fn a_page_without_a_host_gets_no_header() {
        let page = url("about:blank");
        assert_eq!(
            request_header(
                GpcMode::On,
                &BTreeMap::new(),
                &page,
                &url("https://a.example/")
            ),
            None
        );
    }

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
