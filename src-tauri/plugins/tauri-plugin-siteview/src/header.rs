//! A request header policy the app sets. Before a site view sends a request, the policy may name
//! one header to add to it. The plugin knows nothing about what the header means: the app decides,
//! and the platform adapters add the answer to the requests each site view makes.

use std::sync::{Arc, PoisonError, RwLock};

use url::Url;

/// A header name and value to add to a request.
pub type Header = (&'static str, &'static str);

/// Answers which header, if any, a request gets while the page at the first address is shown.
pub type HeaderPolicy = Arc<dyn Fn(&Url, &Url) -> Option<Header> + Send + Sync>;

/// The policy a plugin instance holds. Unset until the app sets one, so no header is added before
/// that.
pub type SharedHeaderPolicy = Arc<RwLock<Option<HeaderPolicy>>>;

/// The header for `request` made while `page` is shown. A poisoned lock still holds the last
/// policy the app set, so the answer is read through it rather than assumed.
/// Only the Windows and Linux adapters call this; macOS adds no header.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
pub fn header_for(policy: &SharedHeaderPolicy, page: &Url, request: &Url) -> Option<Header> {
    let policy = policy.read().unwrap_or_else(PoisonError::into_inner);
    policy.as_ref().and_then(|policy| policy(page, request))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    #[test]
    fn no_header_is_added_before_the_app_sets_a_policy() {
        let shared: SharedHeaderPolicy = Arc::new(RwLock::new(None));
        let page = url("https://example.com/");
        assert_eq!(header_for(&shared, &page, &page), None);
    }

    #[test]
    fn the_policy_decides_for_each_request() {
        let shared: SharedHeaderPolicy = Arc::new(RwLock::new(None));
        let policy: HeaderPolicy = Arc::new(|_page: &Url, request: &Url| {
            (request.host_str() == Some("example.com")).then_some(("Sec-GPC", "1"))
        });
        *shared.write().unwrap() = Some(policy);
        let page = url("https://example.com/");
        assert_eq!(
            header_for(&shared, &page, &url("https://example.com/a")),
            Some(("Sec-GPC", "1"))
        );
        assert_eq!(header_for(&shared, &page, &url("https://other.org/")), None);
    }
}
