//! Reading a `page` collector: load its page in an off-screen view in the collector's profile and
//! return one raw string per `extract` entry.

use tauri::AppHandle;

use super::schema::Collector;
use crate::error::{Error, Result};

pub async fn read(_app: &AppHandle, _collector: &Collector) -> Result<Vec<Option<String>>> {
    Err(Error::Collector(
        "page collectors are not available yet".into(),
    ))
}
