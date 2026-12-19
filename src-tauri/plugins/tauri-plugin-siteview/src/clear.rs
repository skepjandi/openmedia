//! What a clear of website data may erase, checked before any system web view sees it. The shell
//! reads [`ClearCapabilities`] to offer only what this system can honour, and every request is
//! checked against the same capabilities here.

use serde::{Deserialize, Serialize};

use crate::{Error, Result, validate::check_site};

/// A kind of website data a clear may erase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DataKind {
    /// Downloaded resources the browser keeps to load pages faster. Cookies and sign-ins stay.
    Cache,
    /// Cookies, which hold sign-ins.
    Cookies,
    /// Local and session storage, IndexedDB, service workers and similar site data.
    Storage,
}

/// Every kind, in the order `ClearPlan` keeps them.
pub const ALL_DATA_KINDS: [DataKind; 3] = [DataKind::Cache, DataKind::Cookies, DataKind::Storage];

/// A request to clear website data. `site` is one registrable domain or, when absent, every site
/// in the profile and its favorite stores. `since` is a Unix time in seconds: only data changed at
/// or after it is erased.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearBrowsingRequest {
    #[serde(default)]
    pub site: Option<String>,
    pub kinds: Vec<DataKind>,
    #[serde(default)]
    pub since: Option<u64>,
    #[serde(default)]
    pub stores: Vec<String>,
}

/// What this system can clear. The shell hides every option that is `false`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearCapabilities {
    /// Every site of the profile at once.
    pub all_sites: bool,
    /// One site.
    pub one_site: bool,
    /// One site, limited to a time range.
    pub one_site_with_since: bool,
    /// Some kinds of data without the others.
    pub choose_kinds: bool,
    /// A time range across all sites.
    pub time_range: bool,
}

impl ClearCapabilities {
    /// What the system this build runs on can clear.
    pub const fn current() -> Self {
        if cfg!(target_os = "android") {
            // Android clears one site's data through the platform's web storage; it has no
            // kinds or ranges.
            Self {
                all_sites: false,
                one_site: true,
                one_site_with_since: false,
                choose_kinds: false,
                time_range: false,
            }
        } else if cfg!(windows) {
            // WebView2 has no per-site clear: its profile-wide calls take kinds and a range.
            Self {
                all_sites: true,
                one_site: false,
                one_site_with_since: false,
                choose_kinds: true,
                time_range: true,
            }
        } else if cfg!(any(
            target_os = "macos",
            target_os = "ios",
            target_os = "linux"
        )) {
            // The per-site clear takes no time range: it removes every record of the site.
            Self {
                all_sites: true,
                one_site: true,
                one_site_with_since: false,
                choose_kinds: true,
                time_range: true,
            }
        } else {
            Self {
                all_sites: false,
                one_site: false,
                one_site_with_since: false,
                choose_kinds: false,
                time_range: false,
            }
        }
    }
}

/// A request that passed [`validate`]: kinds sorted and without repeats, the site checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClearPlan {
    pub site: Option<String>,
    pub kinds: Vec<DataKind>,
    pub since: Option<u64>,
}

/// Checks `request` against what the system can clear.
pub fn validate(request: &ClearBrowsingRequest, caps: ClearCapabilities) -> Result<ClearPlan> {
    let mut kinds = request.kinds.clone();
    kinds.sort_unstable();
    kinds.dedup();
    if kinds.is_empty() {
        return Err(Error::NoDataKinds);
    }
    if kinds != ALL_DATA_KINDS && !caps.choose_kinds {
        return Err(Error::ClearUnsupported("choosing kinds of data"));
    }
    let site = request
        .site
        .as_deref()
        .map(check_site)
        .transpose()?
        .map(str::to_owned);
    match (&site, request.since) {
        (Some(_), since) => {
            if !caps.one_site {
                return Err(Error::ClearUnsupported("clearing one site"));
            }
            if since.is_some() && !caps.one_site_with_since {
                return Err(Error::ClearUnsupported("a time range for one site"));
            }
        }
        (None, since) => {
            if !caps.all_sites {
                return Err(Error::ClearUnsupported("clearing all sites"));
            }
            if since.is_some() && !caps.time_range {
                return Err(Error::ClearUnsupported("a time range"));
            }
        }
    }
    Ok(ClearPlan {
        site,
        kinds,
        since: request.since,
    })
}

/// Whether a data record's name (a host, sometimes with a leading dot) belongs to `site`.
pub fn record_belongs_to(name: &str, site: &str) -> bool {
    let name = name.trim_start_matches('.').to_ascii_lowercase();
    name == site || name.ends_with(&format!(".{site}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: ClearCapabilities = ClearCapabilities {
        all_sites: true,
        one_site: true,
        one_site_with_since: true,
        choose_kinds: true,
        time_range: true,
    };
    const ANDROID: ClearCapabilities = ClearCapabilities {
        all_sites: false,
        one_site: true,
        one_site_with_since: false,
        choose_kinds: false,
        time_range: false,
    };
    const WINDOWS: ClearCapabilities = ClearCapabilities {
        all_sites: true,
        one_site: false,
        one_site_with_since: false,
        choose_kinds: true,
        time_range: true,
    };
    const APPLE_LINUX: ClearCapabilities = ClearCapabilities {
        all_sites: true,
        one_site: true,
        one_site_with_since: false,
        choose_kinds: true,
        time_range: true,
    };

    fn request(site: Option<&str>, kinds: &[DataKind], since: Option<u64>) -> ClearBrowsingRequest {
        ClearBrowsingRequest {
            site: site.map(str::to_owned),
            kinds: kinds.to_vec(),
            since,
            stores: Vec::new(),
        }
    }

    #[test]
    fn kinds_are_sorted_and_deduplicated() {
        let plan = validate(
            &request(
                None,
                &[DataKind::Storage, DataKind::Cache, DataKind::Storage],
                None,
            ),
            ALL,
        )
        .expect("valid request");
        assert_eq!(plan.kinds, vec![DataKind::Cache, DataKind::Storage]);
    }

    #[test]
    fn an_empty_selection_clears_nothing() {
        assert!(matches!(
            validate(&request(None, &[], None), ALL),
            Err(Error::NoDataKinds)
        ));
    }

    #[test]
    fn a_subset_of_kinds_needs_the_capability() {
        let cache = request(None, &[DataKind::Cache], None);
        assert!(matches!(
            validate(&cache, ANDROID),
            Err(Error::ClearUnsupported(_))
        ));
        assert!(validate(&cache, APPLE_LINUX).is_ok());
    }

    #[test]
    fn the_full_set_of_kinds_is_accepted_for_one_site_on_android() {
        let every = request(Some("example.com"), &ALL_DATA_KINDS, None);
        assert!(validate(&every, ANDROID).is_ok());
    }

    #[test]
    fn one_site_needs_the_capability() {
        let one = request(Some("example.com"), &ALL_DATA_KINDS, None);
        assert!(validate(&one, WINDOWS).is_err());
        assert!(validate(&one, ANDROID).is_ok());
    }

    #[test]
    fn all_sites_needs_the_capability() {
        let everything = request(None, &ALL_DATA_KINDS, None);
        assert!(validate(&everything, ANDROID).is_err());
        assert!(validate(&everything, WINDOWS).is_ok());
    }

    #[test]
    fn a_time_range_for_all_sites_needs_the_capability() {
        let since = Some(1_700_000_000);
        let everything = request(None, &ALL_DATA_KINDS, since);
        let caps = ClearCapabilities {
            time_range: false,
            ..APPLE_LINUX
        };
        assert!(validate(&everything, caps).is_err());
        assert!(validate(&everything, APPLE_LINUX).is_ok());
    }

    #[test]
    fn a_time_range_for_one_site_is_refused_where_the_site_clear_takes_none() {
        let one = request(Some("example.com"), &ALL_DATA_KINDS, Some(1_700_000_000));
        assert!(matches!(
            validate(&one, APPLE_LINUX),
            Err(Error::ClearUnsupported(_))
        ));
        assert!(validate(&one, ALL).is_ok());
    }

    #[test]
    fn a_site_must_be_a_registrable_domain() {
        let bad = request(Some("localhost"), &ALL_DATA_KINDS, None);
        assert!(matches!(validate(&bad, ALL), Err(Error::InvalidSite)));
    }

    #[test]
    fn a_site_belongs_to_its_subdomains_and_not_to_look_alikes() {
        assert!(record_belongs_to("example.com", "example.com"));
        assert!(record_belongs_to(".www.example.com", "example.com"));
        assert!(record_belongs_to("Example.COM", "example.com"));
        assert!(!record_belongs_to("notexample.com", "example.com"));
        assert!(!record_belongs_to("example.com.evil.net", "example.com"));
    }

    #[test]
    fn the_current_capabilities_offer_a_cache_only_clear_on_desktop_apple_and_linux() {
        let caps = ClearCapabilities::current();
        if cfg!(any(target_os = "macos", target_os = "linux")) {
            assert!(caps.choose_kinds && caps.all_sites && caps.one_site);
        }
    }
}
