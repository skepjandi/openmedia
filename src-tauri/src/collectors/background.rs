//! The runtime for a collector run that no window started: a background refresh the OS grants a
//! short slice of time to. It reads through the same `fetch::get` as a foreground run, so hosts,
//! headers, size limits, delays and budgets are identical; it adds no destination.
//!
//! What it cannot do, it refuses instead of faking:
//! - `render` needs the app's hidden page view, so a rendered read is `Error::ForegroundOnly`
//!   (the scheduler skips such a collector without counting a failure);
//! - sink credentials are never read here, and a sink is never called: rows stay in the outbox and
//!   leave on the next foreground run (the OS may not release Keychain/Keystore items while the
//!   device is locked, and only the foreground shell may read secrets).

use std::future::Future;
use std::time::Duration;

use url::Url;

use super::{Fetched, Runtime, fetch};
use crate::error::{Error, Result};

pub struct BackgroundRuntime;

impl Runtime for BackgroundRuntime {
    fn get(&self, url: &Url) -> impl Future<Output = Result<Fetched>> + Send {
        let url = url.clone();
        async move { fetch::get(&url).await }
    }

    async fn render(
        &self,
        _url: &Url,
        _wait_for: Option<&str>,
        _timeout_ms: u32,
    ) -> Result<Fetched> {
        Err(Error::ForegroundOnly)
    }

    fn pause(&self, delay: Duration) -> impl Future<Output = ()> + Send {
        tokio::time::sleep(delay)
    }
}
