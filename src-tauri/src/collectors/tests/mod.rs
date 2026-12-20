//! Tests for the collectors module: the format, the crawl, the store, the dashboards, the widgets
//! and the bundled collectors, against fixtures and a fake runtime that never touches the network.

mod ask;
mod background;
mod dashboards;
mod discovery;
mod engine;
mod facade;
mod live;
mod nanotek;
mod preview;
mod read;
mod reelfren;
mod schema;
mod store;
mod tecroot;
mod usgs;
mod values;
mod vectors;
mod widget_state;
mod window;

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use url::Url;

use super::{Fetched, Runtime};
use crate::error::{Error, Result};

pub(crate) fn minimal_json(id: &str) -> String {
    format!(
        r#"{{
  "schema": 2, "id": "{id}", "name": "Price board", "version": "1.0.0",
  "meta": {{ "summary": "Prices from an example shop.", "homepage": "https://shop.example.com/" }},
  "source": {{ "hosts": ["shop.example.com"], "maxRequests": 3, "steps": [
    {{ "id": "items", "from": "seed", "urls": ["https://shop.example.com/list"], "format": "html",
       "records": {{ "css": "li.item", "extract": {{
         "id": {{ "attr": "data-id" }},
         "name": {{ "css": "h2" }},
         "price": {{ "css": ".price" }} }} }} }} ] }},
  "record": {{ "key": "id", "title": "name", "fields": [
    {{ "name": "id", "type": "text" }},
    {{ "name": "name", "type": "text", "label": "Name" }},
    {{ "name": "price", "type": "number", "label": "Price", "unit": "LKR", "format": "money", "track": true, "goodWhen": "down" }} ] }},
  "schedule": {{ "everyMinutes": 60 }},
  "metrics": [ {{ "id": "items", "label": "Items", "agg": "count" }} ],
  "dashboard": {{ "pages": [ {{ "id": "overview", "title": "Overview", "panels": [
    {{ "id": "items", "type": "stat", "title": "Items", "metric": "items" }} ] }} ] }}
}}"#
    )
}

/// A runtime that answers from a table of pages and counts what was asked.
#[derive(Default)]
pub(crate) struct Fake {
    pub pages: Mutex<HashMap<String, String>>,
    pub redirects: Mutex<HashMap<String, String>>,
    pub fetched: Mutex<Vec<String>>,
    pub down: Mutex<HashSet<String>>,
    pub turned_away: Mutex<HashMap<String, super::block::Block>>,
    pub clock: AtomicI64,
    /// The `waitFor` of each rendered read, in order.
    pub waits: Mutex<Vec<Option<String>>>,
}

impl Fake {
    pub fn at(now: i64) -> Self {
        let fake = Self::default();
        fake.clock.store(now, Ordering::SeqCst);
        fake
    }

    pub fn set(&self, url: &str, body: &str) {
        self.pages
            .lock()
            .unwrap()
            .insert(url.to_owned(), body.to_owned());
    }

    pub fn tick(&self, seconds: i64) {
        self.clock.fetch_add(seconds, Ordering::SeqCst);
    }

    pub fn requests(&self) -> usize {
        self.fetched.lock().unwrap().len()
    }

    fn answer(&self, url: &Url) -> Result<Fetched> {
        self.fetched.lock().unwrap().push(url.to_string());
        if self.down.lock().unwrap().contains(url.as_str()) {
            return Err(Error::Unreachable("the site did not answer in time"));
        }
        if let Some(block) = self.turned_away.lock().unwrap().get(url.as_str()) {
            return Err(Error::Blocked(*block));
        }
        let landed = self
            .redirects
            .lock()
            .unwrap()
            .get(url.as_str())
            .map_or_else(|| url.clone(), |to| Url::parse(to).unwrap());
        let body = self
            .pages
            .lock()
            .unwrap()
            .get(url.as_str())
            .cloned()
            .ok_or_else(|| Error::Collector("the server answered 404".into()))?;
        Ok(Fetched { url: landed, body })
    }
}

impl Runtime for Fake {
    fn get(&self, url: &Url) -> impl Future<Output = Result<Fetched>> + Send {
        let result = self.answer(url);
        async move { result }
    }

    fn render(
        &self,
        url: &Url,
        wait_for: Option<&str>,
        _timeout_ms: u32,
    ) -> impl Future<Output = Result<Fetched>> + Send {
        self.waits.lock().unwrap().push(wait_for.map(str::to_owned));
        let result = self.answer(url);
        async move { result }
    }

    async fn pause(&self, _delay: Duration) {}

    fn now(&self) -> i64 {
        self.clock.load(Ordering::SeqCst)
    }
}

/// `<li class="item" data-id="..."><h2>name</h2><span class="price">price</span></li>` for each item.
pub(crate) fn listing(items: &[(&str, &str, &str)], next: Option<&str>) -> String {
    let mut html = String::from("<html><body><ul>");
    for (id, name, price) in items {
        html.push_str(&format!(
            r#"<li class="item" data-id="{id}"><h2>{name}</h2><span class="price">{price}</span></li>"#
        ));
    }
    html.push_str("</ul>");
    if let Some(next) = next {
        html.push_str(&format!(r#"<a rel="next" href="{next}">Next</a>"#));
    }
    html.push_str("</body></html>");
    html
}

pub(crate) fn json_with(edit: impl FnOnce(&mut serde_json::Value)) -> String {
    let mut value: serde_json::Value =
        serde_json::from_str(&minimal_json("local.price-board")).unwrap();
    edit(&mut value);
    value.to_string()
}

pub(crate) fn block_on<T>(future: impl Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}
