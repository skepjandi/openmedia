//! A navigation gate the app sets. Before a site view loads an address, the gate decides whether
//! that address may load now. The plugin knows nothing about why: the app decides, and the
//! plugin enforces the answer on every navigation it starts or observes.

use std::sync::{Arc, PoisonError, RwLock};

use url::Url;

/// Answers whether a site view may load `url` right now. `true` lets the navigation through.
pub type NavigationGate = Arc<dyn Fn(&Url) -> bool + Send + Sync>;

/// The gate a plugin instance holds. Unset until the app sets one, so nothing is refused before
/// that.
pub type SharedGate = Arc<RwLock<Option<NavigationGate>>>;

/// Whether the gate lets `url` load. A poisoned lock still holds the last gate the app set, so
/// the answer is read through it rather than assumed.
pub fn permits(gate: &SharedGate, url: &Url) -> bool {
    let gate = gate.read().unwrap_or_else(PoisonError::into_inner);
    gate.as_ref().is_none_or(|gate| gate(url))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    #[test]
    fn nothing_is_refused_before_the_app_sets_a_gate() {
        let shared: SharedGate = Arc::new(RwLock::new(None));
        assert!(permits(&shared, &url("https://example.com/")));
    }

    #[test]
    fn the_gate_decides_each_address() {
        let shared: SharedGate = Arc::new(RwLock::new(None));
        let only_example: NavigationGate =
            Arc::new(|url: &Url| url.host_str() == Some("example.com"));
        *shared.write().unwrap() = Some(only_example);
        assert!(permits(&shared, &url("https://example.com/a")));
        assert!(!permits(&shared, &url("https://other.org/")));
    }
}
