//! Collectors: values read from a public address or a page on a schedule, kept on the device and
//! fed to widgets and exports. Design: `docs/wiki/collectors.md`.
//!
//! A run happens only while the app is open: a timer ticks once a minute, the shell asks for a tick
//! when it comes to the foreground, and each tick runs the collectors that are due, once, with no
//! back-fill. The floors (minimum interval, active cap, pause after repeated failures) live here
//! and in the schema, not in a collector.

pub mod bundled;
pub mod commands;
pub mod dashboard;
mod extract;
mod fetch;
mod outputs;
mod page;
pub mod schema;
mod sinks;
mod store;
mod widget;
pub mod widget_export;

use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::sync::{PoisonError, RwLock, RwLockReadGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::recipes::matcher::Matcher;
pub use extract::Reading;
use schema::{Collector, Locate, Source, Trust};
use serde::Serialize;
pub use store::{Latest, OutboxRow, Row, Sample, SinkConfig, SinkState, State};

use crate::error::{Error, Result};
use bundled::Channel;
use store::Store;
pub(crate) fn extract_body(collector: &schema::Collector, body: &str) -> Result<Vec<Reading>> {
    extract::from_body(collector, body)
}

pub(crate) fn extract_page(
    collector: &schema::Collector,
    raws: &[Option<String>],
) -> Result<Vec<Reading>> {
    extract::from_page(collector, raws)
}

/// Collectors a free profile may have switched on at once, and a Pro one.
pub const FREE_ACTIVE_CAP: u32 = 3;
pub const PRO_ACTIVE_CAP: u32 = 25;
/// Two collectors for the same host never run closer together than this within one tick.
const SAME_HOST_GAP: Duration = Duration::from_secs(2);

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
        })
}

/// What a collector run needs from the outside world.
pub trait Runtime: Sync {
    fn http(&self, url: &str) -> impl Future<Output = Result<String>> + Send;
    /// Loads the page of a `page` collector and returns one raw string per extraction entry.
    fn page(
        &self,
        collector: &Collector,
    ) -> impl Future<Output = Result<Vec<Option<String>>>> + Send;
    async fn sink_secret(&self, _id: uuid::Uuid) -> Result<zeroize::Zeroizing<String>> {
        Err(Error::Collector("sink credentials are unavailable".into()))
    }
    async fn sink_send(&self, _sink: &SinkState, _rows: &[OutboxRow], _secret: &str) -> Result<()> {
        Err(Error::Collector("sink delivery is unavailable".into()))
    }
    async fn sink_test(&self, _sink: &SinkConfig, _secret: &str) -> Result<()> {
        Err(Error::Collector(
            "sink connection test is unavailable".into(),
        ))
    }
}

impl<T: Runtime> sinks::Transport for T {
    async fn secret(&self, id: uuid::Uuid) -> Result<zeroize::Zeroizing<String>> {
        self.sink_secret(id).await
    }
    async fn send(
        &self,
        sink: &store::SinkState,
        rows: &[store::OutboxRow],
        secret: &str,
    ) -> Result<()> {
        self.sink_send(sink, rows, secret).await
    }
    async fn test(&self, sink: &store::SinkConfig, secret: &str) -> Result<()> {
        self.sink_test(sink, secret).await
    }
}

/// Where a collector came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Bundled(Channel),
    Local,
}

impl Origin {
    fn label(self) -> &'static str {
        match self {
            Self::Bundled(channel) => channel.label(),
            Self::Local => "local",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    pub name: String,
    pub label: String,
    pub unit: Option<String>,
    pub sensitive: bool,
}

/// One collector as the library shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub homepage: Option<String>,
    pub version: String,
    pub origin: &'static str,
    pub source: &'static str,
    /// The hosts it contacts, shown before the user switches it on.
    pub hosts: Vec<String>,
    pub every_minutes: u32,
    pub has_script: bool,
    pub widget: Option<schema::Widget>,
    pub fields: Vec<Field>,
    pub enabled: bool,
    pub last_run: Option<i64>,
    pub failures: u32,
    pub paused: bool,
    pub last_error: Option<String>,
    pub show_on_page: bool,
    pub cross_host_ack: Vec<String>,
    pub latest: Vec<Latest>,
    /// False for a local collector while the profile is not Pro.
    pub available: bool,
}

pub struct Collectors {
    store: RwLock<Store>,
    /// Held for a whole tick so a timer tick and a foreground tick never run a collector twice.
    ticking: tokio::sync::Mutex<()>,
}

impl Collectors {
    pub fn load(path: PathBuf) -> Result<Self> {
        Ok(Self::with(Store::open(&path)?))
    }

    fn with(store: Store) -> Self {
        Self {
            store: RwLock::new(store),
            ticking: tokio::sync::Mutex::new(()),
        }
    }

    /// Takes over `other`'s data, as a switch of profile does.
    pub fn adopt(&self, other: Collectors) {
        let Collectors { store, .. } = other;
        *self.store.write().unwrap_or_else(PoisonError::into_inner) =
            store.into_inner().unwrap_or_else(PoisonError::into_inner);
    }

    fn store(&self) -> RwLockReadGuard<'_, Store> {
        self.store.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// A collector by id: a bundled one, else one the user's assistant wrote.
    pub fn collector(&self, id: &str) -> Result<Option<(Collector, Origin)>> {
        if let Some(bundled) = bundled::find(id) {
            return Ok(Some((
                bundled.collector.clone(),
                Origin::Bundled(bundled.channel),
            )));
        }
        let Some(text) = self.store().local(id)? else {
            return Ok(None);
        };
        Ok(Collector::parse(&text, Trust::Reviewed)
            .ok()
            .map(|collector| (collector, Origin::Local)))
    }

    fn known(&self, id: &str) -> Result<(Collector, Origin)> {
        self.collector(id)?
            .ok_or_else(|| Error::Collector("no such collector".into()))
    }

    /// Every collector the profile can use: the bundled ones, then its own.
    pub fn items(&self, pro: bool) -> Result<Vec<Item>> {
        let states: HashMap<String, State> = self
            .store()
            .states()?
            .into_iter()
            .map(|state| (state.id.clone(), state))
            .collect();
        let mut all: Vec<(Collector, Origin)> = bundled::all()
            .iter()
            .map(|bundled| (bundled.collector.clone(), Origin::Bundled(bundled.channel)))
            .collect();
        for text in self.store().locals()? {
            if let Ok(collector) = Collector::parse(&text, Trust::Reviewed) {
                all.push((collector, Origin::Local));
            }
        }
        all.into_iter()
            .map(|(collector, origin)| {
                let state = states.get(&collector.id).cloned().unwrap_or_default();
                self.item_of(collector, origin, state, pro)
            })
            .collect()
    }

    fn item_of(
        &self,
        collector: Collector,
        origin: Origin,
        state: State,
        pro: bool,
    ) -> Result<Item> {
        let latest = self.store().latest(&collector.id)?;
        let source = match collector.source {
            Source::Http { .. } => "http",
            Source::Page { .. } => "page",
        };
        let fields = collector
            .extract
            .iter()
            .map(|extract| Field {
                name: extract.name.clone(),
                label: extract
                    .label
                    .clone()
                    .unwrap_or_else(|| extract.name.clone()),
                unit: extract.unit.clone(),
                sensitive: extract.sensitive,
            })
            .collect();
        Ok(Item {
            hosts: collector.hosts(),
            every_minutes: collector.schedule.every_minutes,
            has_script: collector.has_script(),
            summary: collector.meta.summary.clone().unwrap_or_default(),
            homepage: collector.meta.homepage.clone(),
            origin: origin.label(),
            source,
            widget: collector.widget.clone(),
            fields,
            enabled: state.enabled,
            last_run: state.last_run,
            failures: state.failures,
            paused: state.paused,
            last_error: state.last_error,
            show_on_page: state.show_on_page,
            cross_host_ack: state.cross_host_ack,
            latest,
            available: origin != Origin::Local || pro,
            id: collector.id,
            name: collector.name,
            version: collector.version,
        })
    }

    /// Switches a collector on or off. Switching on is refused past the profile's cap.
    pub fn set_enabled(&self, id: &str, enabled: bool, pro: bool, now: i64) -> Result<()> {
        let (_, origin) = self.known(id)?;
        if enabled {
            if origin == Origin::Local && !pro {
                return Err(Error::ProRequired);
            }
            let cap = if pro { PRO_ACTIVE_CAP } else { FREE_ACTIVE_CAP };
            let store = self.store();
            if !store.state(id)?.enabled && store.enabled_count()? >= cap {
                return Err(Error::Collector(format!(
                    "at most {cap} collectors can be on at once"
                )));
            }
        }
        self.store().set_enabled(id, enabled, now)
    }

    pub fn resume(&self, id: &str, now: i64) -> Result<()> {
        self.known(id)?;
        self.store().resume(id, now)
    }

    pub fn history(&self, id: &str, field: &str, limit: u32) -> Result<Vec<Sample>> {
        self.store().history(id, field, limit.min(5_000))
    }

    pub fn dashboard_save_local(&self, id: &str, json: &str) -> Result<()> {
        self.store().dashboard_save_local(id, json)
    }

    pub fn dashboard_local(&self, id: &str) -> Result<Option<dashboard::schema::Dashboard>> {
        self.store()
            .dashboard_local(id)?
            .map(|json| {
                let dashboard: dashboard::schema::Dashboard = serde_json::from_str(&json)?;
                dashboard::validate::validate(&dashboard)?;
                Ok(dashboard)
            })
            .transpose()
    }

    pub fn dashboard_locals(&self) -> Result<Vec<dashboard::schema::Dashboard>> {
        self.store()
            .dashboard_locals()?
            .into_iter()
            .map(|json| {
                let dashboard: dashboard::schema::Dashboard = serde_json::from_str(&json)?;
                dashboard::validate::validate(&dashboard)?;
                Ok(dashboard)
            })
            .collect()
    }

    pub fn dashboard_delete_local(&self, id: &str) -> Result<()> {
        if !id.starts_with("local.") {
            return Err(Error::Collector(
                "only local dashboards can be deleted".into(),
            ));
        }
        self.store().dashboard_delete_local(id)
    }

    pub fn dashboard_view(
        &self,
        id: &str,
    ) -> Result<Option<(Collector, Origin, bool, bool, HashMap<String, Vec<Sample>>)>> {
        let Some((collector, origin)) = self.collector(id)? else {
            return Ok(None);
        };
        let state = self.store().state(id)?;
        let samples = collector
            .extract
            .iter()
            .filter(|field| !field.sensitive)
            .map(|field| {
                Ok((
                    field.name.clone(),
                    self.store().history(id, &field.name, 500)?,
                ))
            })
            .collect::<Result<HashMap<_, _>>>()?;
        Ok(Some((
            collector,
            origin,
            state.enabled,
            state.failures > 0 || state.paused,
            samples,
        )))
    }

    pub fn clear_history(&self, id: &str) -> Result<()> {
        self.known(id)?;
        self.store().clear_history(id)
    }

    pub fn rows_without_sensitive(&self, id: &str, include_sensitive: bool) -> Result<Vec<Row>> {
        outputs::rows_without_sensitive(self, id, include_sensitive)
    }
    pub fn rows(&self, id: &str) -> Result<Vec<Row>> {
        self.known(id)?;
        self.store().rows(id)
    }

    /// Saves a collector the user's assistant wrote and the user accepted. Pro only.
    pub fn save_local(&self, collector: &Collector, pro: bool) -> Result<()> {
        if !pro {
            return Err(Error::ProRequired);
        }
        if !collector.id.starts_with(schema::LOCAL_ID_PREFIX) {
            return Err(Error::Collector(
                "a local collector id starts with local.".into(),
            ));
        }
        collector.validate(Trust::Reviewed)?;
        self.store()
            .save_local(&collector.id, &serde_json::to_string(collector)?)
    }

    pub fn remove_local(&self, id: &str) -> Result<()> {
        if !id.starts_with(schema::LOCAL_ID_PREFIX) {
            return Err(Error::Collector(
                "only a local collector can be removed".into(),
            ));
        }
        self.store().remove_local(id)
    }

    pub fn state(&self, id: &str) -> Result<State> {
        self.store().state(id)
    }

    pub fn set_show_on_page(&self, id: &str, show: bool) -> Result<()> {
        self.known(id)?;
        self.store().set_show_on_page(id, show)
    }

    pub fn set_widget_ack_host(&self, id: &str, host: &str, ack: bool) -> Result<()> {
        let (collector, _) = self.known(id)?;
        let widget = collector
            .widget
            .as_ref()
            .ok_or_else(|| Error::Collector("this collector has no page widget".into()))?;
        let canonical_host = url::Url::parse(&format!("https://{host}/"))
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned))
            .filter(|canonical| canonical == host);
        if !widget.cross_host
            || canonical_host.is_none()
            || !widget.on.iter().any(|pattern| {
                Matcher::parse(pattern).is_ok_and(|matcher| {
                    regex::Regex::new(&matcher.host).is_ok_and(|regex| regex.is_match(host))
                })
            })
            || source_host_matches(&collector, host)
        {
            return Err(Error::Collector(
                "the host is not a cross-host widget site".into(),
            ));
        }
        self.store().set_cross_host_ack(id, host, ack)
    }

    pub fn widget_script(&self, address: &str) -> Result<String> {
        let Ok(url) = url::Url::parse(address) else {
            return Ok(String::new());
        };
        let host = url.host_str().unwrap_or_default();
        let states: HashMap<String, State> = self
            .store()
            .states()?
            .into_iter()
            .map(|state| (state.id.clone(), state))
            .collect();
        let mut collectors: Vec<Collector> = bundled::all()
            .iter()
            .map(|item| item.collector.clone())
            .collect();
        for text in self.store().locals()? {
            if let Ok(collector) = Collector::parse(&text, Trust::Reviewed) {
                collectors.push(collector);
            }
        }
        let mut widgets = Vec::new();
        for collector in collectors {
            let Some(widget) = collector.widget.as_ref() else {
                continue;
            };
            let Some(state) = states.get(&collector.id) else {
                continue;
            };
            if !state.show_on_page
                || !widget.on.iter().any(|pattern| {
                    Matcher::parse(pattern).is_ok_and(|matcher| matcher.matches(&url))
                })
            {
                continue;
            }
            let same_host = source_host_matches(&collector, host);
            if !same_host && !state.cross_host_ack.iter().any(|ack| ack == host) {
                continue;
            }
            let Some(field) = collector
                .extract
                .iter()
                .find(|field| field.name == widget.field && !field.sensitive)
            else {
                continue;
            };
            let Some(latest) = self
                .store()
                .latest(&collector.id)?
                .into_iter()
                .find(|latest| latest.field == field.name)
            else {
                continue;
            };
            let value = match latest.value {
                extract::Value::Number(number) => number.to_string(),
                extract::Value::Text(text) => text,
            };
            let placement = match widget.placement {
                schema::WidgetPlacement::Badge => "badge",
                schema::WidgetPlacement::Corner => "corner",
                schema::WidgetPlacement::InlineAfter => "inline-after",
            };
            widgets.push(widget::PageWidget {
                label: widget.label.clone(),
                value,
                unit: field.unit.clone(),
                placement,
                selector: widget.selector.clone(),
            });
        }
        widget::page_script(&widgets)
    }

    pub fn sinks(&self) -> Result<Vec<store::SinkState>> {
        self.store().sinks()
    }

    pub fn validate_sink_config(&self, config: &SinkConfig) -> Result<()> {
        let (collector, _) = self.known(&config.collector_id)?;
        sinks::validate_config(config)?;
        if config.fields.iter().any(|field| {
            !collector
                .extract
                .iter()
                .any(|extract| extract.name == *field)
        }) {
            return Err(Error::Collector(
                "sink field selection contains an unknown field".into(),
            ));
        }
        Ok(())
    }

    pub fn save_sink(&self, config: &SinkConfig, secret_id: uuid::Uuid) -> Result<()> {
        self.validate_sink_config(config)?;
        self.store().save_sink(config, secret_id)
    }

    pub fn sink_secret(&self, id: uuid::Uuid) -> Result<Option<uuid::Uuid>> {
        self.store().sink_secret(id)
    }

    pub fn delete_sink(&self, id: uuid::Uuid) -> Result<Option<uuid::Uuid>> {
        self.store().delete_sink(id)
    }

    pub async fn test_sink<R: Runtime>(
        &self,
        config: &store::SinkConfig,
        secret: &str,
        runtime: &R,
    ) -> Result<()> {
        runtime.sink_test(config, secret).await
    }

    /// Runs one collector now, whatever its schedule says.
    pub async fn run<R: Runtime>(&self, id: &str, runtime: &R, pro: bool, now: i64) -> Result<()> {
        let (collector, origin) = self.known(id)?;
        if origin == Origin::Local && !pro {
            return Err(Error::ProRequired);
        }
        self.run_collector(&collector, runtime, now).await
    }

    /// Runs due collectors once and delivers pending output on every tick.
    pub async fn tick<R: Runtime>(&self, runtime: &R, pro: bool, now: i64) -> Result<Vec<String>> {
        let Ok(_guard) = self.ticking.try_lock() else {
            return Ok(Vec::new());
        };
        self.deliver_sinks(runtime, now).await?;
        let due = self.store().due(now)?;
        let mut ran = Vec::new();
        let mut last_host: Option<String> = None;
        for id in due {
            let Some((collector, origin)) = self.collector(&id)? else {
                continue;
            };
            if origin == Origin::Local && !pro {
                continue;
            }
            let hosts = collector.hosts();
            if !hosts.is_empty() && hosts.first() == last_host.as_ref() {
                tokio::time::sleep(SAME_HOST_GAP).await;
            }
            last_host = hosts.into_iter().next();
            let _ = self.run_collector(&collector, runtime, now).await;
            ran.push(id);
        }
        Ok(ran)
    }

    async fn run_collector<R: Runtime>(
        &self,
        collector: &Collector,
        runtime: &R,
        now: i64,
    ) -> Result<()> {
        let every = collector.schedule.every_minutes;
        match self.read(collector, runtime).await {
            Ok(readings) => {
                self.store()
                    .record(&collector.id, &readings, now, every, &collector.retention)?;
                let sensitive: Vec<String> = collector
                    .extract
                    .iter()
                    .filter(|field| field.sensitive)
                    .map(|field| field.name.clone())
                    .collect();
                self.store()
                    .enqueue(&collector.id, &readings, &sensitive, now)?;
                self.deliver_sinks(runtime, now).await
            }
            Err(error) => {
                self.store()
                    .record_failure(&collector.id, &error.to_string(), now, every)?;
                Err(error)
            }
        }
    }

    async fn deliver_sinks<R: Runtime>(&self, runtime: &R, now: i64) -> Result<()> {
        let sinks = self.store().sinks()?;
        for sink in sinks
            .into_iter()
            .filter(|sink| sink.enabled && sink.retry_at <= now)
        {
            let rows = self.store().outbox(sink.config.id, sinks::OUTBOX_BATCH)?;
            if rows.is_empty() {
                continue;
            }
            if sinks::deliver_one(&sink, &rows, runtime).await.is_ok() {
                self.store()
                    .outbox_success(sink.config.id, rows.last().map_or(0, |row| row.sequence))?;
            } else {
                self.store()
                    .outbox_failure(sink.config.id, now, "Sink delivery failed")?;
            }
        }
        Ok(())
    }

    async fn read<R: Runtime>(&self, collector: &Collector, runtime: &R) -> Result<Vec<Reading>> {
        match &collector.source {
            Source::Http { url, .. } => {
                let body = runtime.http(url).await?;
                extract::from_body(collector, &body)
            }
            Source::Page { .. } => {
                let raws = runtime.page(collector).await?;
                extract::from_page(collector, &raws)
            }
        }
    }
}

fn source_host_matches(collector: &Collector, host: &str) -> bool {
    match &collector.source {
        Source::Http { url, .. } => url::Url::parse(url)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned))
            .is_some_and(|source_host| source_host == host),
        Source::Page { matches, .. } => matches.iter().any(|pattern| {
            Matcher::parse(pattern).is_ok_and(|matcher| {
                regex::Regex::new(&matcher.host).is_ok_and(|host_regex| host_regex.is_match(host))
            })
        }),
    }
}

/// Whether the collector carries a script (shown to the user in the preview).
pub fn script_of(collector: &Collector) -> Vec<&str> {
    collector
        .extract
        .iter()
        .filter_map(|extract| match &extract.from {
            Locate::Script { code } => Some(code.as_str()),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    struct Fake {
        body: Mutex<std::result::Result<String, String>>,
        calls: Mutex<Vec<String>>,
    }

    impl Fake {
        fn ok(body: &str) -> Self {
            Self {
                body: Mutex::new(Ok(body.to_owned())),
                calls: Mutex::new(Vec::new()),
            }
        }
    }

    impl Runtime for Fake {
        fn http(&self, url: &str) -> impl Future<Output = Result<String>> + Send {
            self.calls.lock().unwrap().push(url.to_owned());
            let outcome = self.body.lock().unwrap().clone();
            async move { outcome.map_err(Error::Collector) }
        }

        async fn page(&self, _collector: &Collector) -> Result<Vec<Option<String>>> {
            Err(Error::Collector("no page".into()))
        }
    }

    fn collectors() -> Collectors {
        Collectors::with(Store::in_memory().unwrap())
    }

    const BTC: &str = "market.official.bitcoin";
    const BODY: &str = r#"{"bitcoin":{"lkr":20654321,"usd":67890.5,"eur":62100.25}}"#;

    #[tokio::test]
    async fn a_tick_runs_only_what_is_due_and_stores_the_values() {
        let collectors = collectors();
        let fake = Fake::ok(BODY);
        assert!(
            collectors
                .tick(&fake, true, 1_000)
                .await
                .unwrap()
                .is_empty()
        );
        collectors.set_enabled(BTC, true, true, 1_000).unwrap();
        assert_eq!(collectors.tick(&fake, true, 1_000).await.unwrap(), [BTC]);
        let latest = collectors.items(true).unwrap();
        let item = latest.iter().find(|item| item.id == BTC).unwrap();
        assert_eq!(item.latest.len(), 3);
        assert!(
            collectors
                .tick(&fake, true, 1_100)
                .await
                .unwrap()
                .is_empty()
        );
        assert_eq!(fake.calls.lock().unwrap().len(), 1);
        let later = 1_000 + 15 * 60;
        assert_eq!(collectors.tick(&fake, true, later).await.unwrap(), [BTC]);
        assert_eq!(collectors.history(BTC, "usd", 10).unwrap().len(), 2);
    }

    #[tokio::test]
    async fn a_failing_collector_is_counted_and_pauses_after_repeated_failures() {
        let collectors = collectors();
        let fake = Fake::ok("not json");
        collectors.set_enabled(BTC, true, true, 0).unwrap();
        let mut at = 0;
        for _ in 0..store::MAX_FAILURES {
            collectors.tick(&fake, true, at).await.unwrap();
            at += 15 * 60;
        }
        let state = collectors.state(BTC).unwrap();
        assert!(state.paused);
        assert!(state.last_error.is_some());
        assert!(
            collectors
                .tick(&fake, true, at + 10_000)
                .await
                .unwrap()
                .is_empty()
        );
        collectors.resume(BTC, at + 10_000).unwrap();
        *fake.body.lock().unwrap() = Ok(BODY.to_owned());
        assert_eq!(
            collectors.tick(&fake, true, at + 10_000).await.unwrap(),
            [BTC]
        );
        assert_eq!(collectors.state(BTC).unwrap().failures, 0);
    }

    #[test]
    fn a_free_profile_may_switch_on_three_and_a_pro_profile_more() {
        let collectors = collectors();
        let ids: Vec<String> = bundled::all()
            .iter()
            .map(|bundled| bundled.collector.id.clone())
            .collect();
        assert!(ids.len() > FREE_ACTIVE_CAP as usize);
        for id in ids.iter().take(FREE_ACTIVE_CAP as usize) {
            collectors.set_enabled(id, true, false, 0).unwrap();
        }
        let next = &ids[FREE_ACTIVE_CAP as usize];
        assert!(collectors.set_enabled(next, true, false, 0).is_err());
        collectors.set_enabled(next, true, true, 0).unwrap();
        collectors.set_enabled(&ids[0], false, false, 0).unwrap();
        assert_eq!(collectors.store().enabled_count().unwrap(), FREE_ACTIVE_CAP);
    }

    fn local(id: &str) -> Collector {
        Collector::parse(
            &format!(
                r#"{{"schema":1,"id":"{id}","name":"Mine","version":"1.0.0",
                "source":{{"kind":"http","url":"https://api.example.com/x","format":"json"}},
                "extract":[{{"name":"v","from":{{"kind":"path","path":"v"}},"parse":{{"kind":"number"}}}}],
                "schedule":{{"everyMinutes":30}}}}"#
            ),
            Trust::Reviewed,
        )
        .unwrap()
    }

    #[tokio::test]
    async fn local_collectors_need_pro_to_be_saved_enabled_and_run() {
        let collectors = collectors();
        let mine = local("local.mine");
        assert!(matches!(
            collectors.save_local(&mine, false),
            Err(Error::ProRequired)
        ));
        collectors.save_local(&mine, true).unwrap();
        assert!(
            collectors
                .set_enabled("local.mine", true, false, 0)
                .is_err()
        );
        collectors.set_enabled("local.mine", true, true, 0).unwrap();
        let fake = Fake::ok(r#"{"v": 4}"#);
        assert!(collectors.tick(&fake, false, 0).await.unwrap().is_empty());
        assert_eq!(
            collectors.tick(&fake, true, 0).await.unwrap(),
            ["local.mine"]
        );
        let items = collectors.items(false).unwrap();
        assert!(
            !items
                .iter()
                .find(|i| i.id == "local.mine")
                .unwrap()
                .available
        );
        collectors.remove_local("local.mine").unwrap();
        assert!(collectors.collector("local.mine").unwrap().is_none());
        assert!(collectors.remove_local(BTC).is_err());
    }

    #[test]
    fn a_local_collector_cannot_take_a_market_id() {
        let collectors = collectors();
        let mut mine = local("local.mine");
        mine.id = "market.mine".into();
        assert!(collectors.save_local(&mine, true).is_err());
    }

    fn widget_collector(id: &str, field: &str, sensitive: bool) -> Collector {
        let source_field = if sensitive { "secret" } else { field };
        let json = format!(
            r#"{{
                "schema":1,"id":"local.{id}","name":"Widget test","version":"1.0.0",
                "source":{{"kind":"http","url":"https://store.example.com/data","format":"text"}},
                "extract":[{{"name":"{source_field}","from":{{"kind":"body"}},"parse":{{"kind":"text"}},"sensitive":{sensitive}}}],
                "schedule":{{"everyMinutes":30}},
                "widget":{{"field":"{source_field}","label":"Price","placement":"badge","on":["https://store.example.com/*","https://shop.example.com/*","https://other.example.net/*"],"crossHost":true}}
            }}"#
        );
        Collector::parse(&json, Trust::Reviewed).expect("valid test widget")
    }

    fn seed_widget(collectors: &Collectors, id: &str, value: &str) {
        collectors.store().set_show_on_page(id, true).unwrap();
        collectors
            .store()
            .record(
                id,
                &[Reading {
                    field: if id == "local.secret" {
                        "secret"
                    } else {
                        "price"
                    }
                    .into(),
                    value: extract::Value::Text(value.into()),
                }],
                1,
                30,
                &schema::Retention::default(),
            )
            .unwrap();
    }

    #[test]
    fn page_widget_shows_only_same_host_non_sensitive_values_unless_that_host_is_acknowledged() {
        let collectors = collectors();
        for (id, field, sensitive) in [
            ("local.safe", "price", false),
            ("local.secret", "secret", true),
        ] {
            let collector = widget_collector(id.strip_prefix("local.").unwrap(), field, sensitive);
            collectors
                .store()
                .save_local(id, &serde_json::to_string(&collector).unwrap())
                .unwrap();
        }
        seed_widget(&collectors, "local.safe", "42.50");
        seed_widget(&collectors, "local.secret", "private-token");

        let same_host = collectors
            .widget_script("https://store.example.com/item")
            .unwrap();
        assert!(same_host.contains("42.50"));
        assert!(!same_host.contains("private-token"));
        assert!(
            collectors
                .widget_script("https://shop.example.com/item")
                .unwrap()
                .is_empty()
        );

        collectors
            .set_widget_ack_host("local.safe", "shop.example.com", true)
            .unwrap();
        let acknowledged = collectors
            .widget_script("https://shop.example.com/item")
            .unwrap();
        assert!(acknowledged.contains("42.50"));
        assert!(!acknowledged.contains("private-token"));
        assert!(
            collectors
                .widget_script("https://other.example.net/item")
                .unwrap()
                .is_empty()
        );

        collectors.set_show_on_page("local.safe", false).unwrap();
        assert!(
            collectors
                .widget_script("https://store.example.com/item")
                .unwrap()
                .is_empty()
        );
    }
    #[tokio::test]
    #[ignore = "requires disposable TLS and plaintext PostgreSQL clusters"]
    async fn live_postgres_sink_tls_delivery_and_retry() {
        use crate::secrets::SecretStore;
        use std::{fs, process::Command};

        use sqlx::{
            Connection,
            postgres::{PgConnectOptions, PgConnection, PgSslMode},
        };

        fn env(name: &str) -> String {
            std::env::var(name).unwrap_or_else(|_| panic!("{name} must be set for this test"))
        }

        fn options(
            host: &str,
            port: u16,
            database: &str,
            username: &str,
            password: &str,
        ) -> PgConnectOptions {
            PgConnectOptions::new()
                .host(host)
                .port(port)
                .database(database)
                .username(username)
                .password(password)
                .ssl_mode(PgSslMode::Require)
        }

        let host = env("OPENMEDIA_TEST_PG_HOST");
        let port = env("OPENMEDIA_TEST_PG_PORT").parse().unwrap();
        let database = env("OPENMEDIA_TEST_PG_DATABASE");
        let username = env("OPENMEDIA_TEST_PG_USERNAME");
        let password = env("OPENMEDIA_TEST_PG_PASSWORD");
        let pg_ctl = env("OPENMEDIA_TEST_PG_CTL");
        let data_dir = env("OPENMEDIA_TEST_PG_DATA");
        let plaintext_port = env("OPENMEDIA_TEST_PG_PLAINTEXT_PORT").parse().unwrap();
        let table = format!("collector_sink_{}", uuid::Uuid::new_v4().simple());
        let mut connection =
            PgConnection::connect_with(&options(&host, port, &database, &username, &password))
                .await
                .unwrap();
        sqlx::query(&format!(
            "CREATE TABLE \"{table}\" (collector_id text, field text, at bigint, num double precision, text text)"
        ))
        .execute(&mut connection)
        .await
        .unwrap();
        connection.close().await.unwrap();

        let secrets = crate::secrets::MemoryStore::default();
        let secret_id = uuid::Uuid::new_v4();
        secrets.set(secret_id, &password).unwrap();
        let runtime = LivePostgresRuntime {
            secrets,
            body: r#"{"bitcoin":{"lkr":20654321,"usd":67890.5,"eur":62100.25}}"#,
        };
        let temp_dir = tempfile::tempdir().unwrap();
        let db_path = temp_dir.path().join("collectors.db");
        let collectors = Collectors::with(Store::open(&db_path).unwrap());
        let config = SinkConfig {
            id: uuid::Uuid::new_v4(),
            collector_id: BTC.to_owned(),
            kind: store::SinkKind::Postgres,
            host: host.clone(),
            port,
            database: database.clone(),
            username: username.clone(),
            table: table.clone(),
            fields: vec!["usd".into()],
            include_sensitive: false,
            header_name: None,
        };

        collectors.save_sink(&config, secret_id).unwrap();
        assert_eq!(collectors.sinks().unwrap().len(), 1);
        collectors
            .test_sink(&config, &password, &runtime)
            .await
            .unwrap();
        let mut plaintext = config.clone();
        plaintext.port = plaintext_port;
        let error = collectors
            .test_sink(&plaintext, &password, &runtime)
            .await
            .unwrap_err()
            .to_string();
        assert!(!error.contains(&password));
        assert!(error.contains("database sink connection failed"));

        collectors.run(BTC, &runtime, true, 1_000).await.unwrap();
        let mut connection = connection_for_pg(&host, port, &database, &username, &password).await;
        let rows = sqlx::query_as::<_, (String, String, i64, Option<f64>, Option<String>)>(
            &format!("SELECT collector_id, field, at, num, text FROM \"{table}\" ORDER BY at"),
        )
        .fetch_all(&mut connection)
        .await
        .unwrap();
        connection.close().await.unwrap();
        assert_eq!(
            rows,
            [(BTC.to_owned(), "usd".to_owned(), 1_000, Some(67890.5), None)]
        );
        assert!(collectors.store().outbox(config.id, 10).unwrap().is_empty());

        let stop = Command::new(&pg_ctl)
            .args(["-D", &data_dir, "stop", "-m", "fast"])
            .status()
            .unwrap();
        assert!(stop.success());
        collectors.run(BTC, &runtime, true, 1_001).await.unwrap();
        let failed = collectors.sinks().unwrap().remove(0);
        assert_eq!(failed.last_error.as_deref(), Some("Sink delivery failed"));
        assert!(!failed.last_error.unwrap().contains(&password));
        assert_eq!(failed.retry_at, 1_021);
        assert_eq!(collectors.store().outbox(config.id, 10).unwrap().len(), 1);
        collectors.tick(&runtime, true, 1_020).await.unwrap();
        assert_eq!(collectors.store().outbox(config.id, 10).unwrap().len(), 1);

        let start = Command::new(&pg_ctl)
            .args(["-D", &data_dir, "start", "-l"])
            .arg(format!("{data_dir}/live-sink-test.log"))
            .status()
            .unwrap();
        assert!(start.success());
        collectors.tick(&runtime, true, 1_021).await.unwrap();
        assert!(collectors.store().outbox(config.id, 10).unwrap().is_empty());
        let mut connection =
            PgConnection::connect_with(&options(&host, port, &database, &username, &password))
                .await
                .unwrap();
        let rows = sqlx::query_as::<_, (String, String, i64, Option<f64>, Option<String>)>(
            &format!("SELECT collector_id, field, at, num, text FROM \"{table}\" ORDER BY at"),
        )
        .fetch_all(&mut connection)
        .await
        .unwrap();
        assert_eq!(
            rows,
            [
                (BTC.to_owned(), "usd".to_owned(), 1_000, Some(67890.5), None),
                (BTC.to_owned(), "usd".to_owned(), 1_001, Some(67890.5), None),
            ]
        );
        connection.close().await.unwrap();

        for entry in fs::read_dir(db_path.parent().unwrap()).unwrap() {
            let bytes = fs::read(entry.unwrap().path()).unwrap();
            assert!(!String::from_utf8_lossy(&bytes).contains(&password));
        }
        for log in ["server.log", "live-sink-test.log"] {
            let contents = fs::read_to_string(format!("{data_dir}/{log}")).unwrap();
            assert!(!contents.contains(&password));
        }
        assert!(sinks::validate_identifier("valid_table"));
        assert!(!sinks::validate_identifier("samples; DROP TABLE users"));
        collectors.delete_sink(config.id).unwrap();
        assert!(collectors.sinks().unwrap().is_empty());
    }

    #[tokio::test]
    #[ignore = "requires local TLS and plaintext MySQL-compatible servers"]
    async fn live_mysql_sink_tls_delivery_and_retry() {
        use crate::secrets::SecretStore;
        use std::{fs, process::Command};

        use sqlx::{
            Connection,
            mysql::{MySqlConnectOptions, MySqlConnection, MySqlSslMode},
        };

        fn env(name: &str) -> String {
            std::env::var(name).unwrap_or_else(|_| panic!("{name} must be set for this test"))
        }

        fn options(
            host: &str,
            port: u16,
            database: &str,
            username: &str,
            password: &str,
        ) -> MySqlConnectOptions {
            MySqlConnectOptions::new()
                .host(host)
                .port(port)
                .database(database)
                .username(username)
                .password(password)
                .ssl_mode(MySqlSslMode::Required)
        }

        let host = env("OPENMEDIA_TEST_MYSQL_HOST");
        let port = env("OPENMEDIA_TEST_MYSQL_PORT").parse().unwrap();
        let database = env("OPENMEDIA_TEST_MYSQL_DATABASE");
        let username = env("OPENMEDIA_TEST_MYSQL_USERNAME");
        let password = env("OPENMEDIA_TEST_MYSQL_PASSWORD");
        let plaintext_port = env("OPENMEDIA_TEST_MYSQL_PLAINTEXT_PORT").parse().unwrap();
        let container = env("OPENMEDIA_TEST_MYSQL_CONTAINER");
        let table = format!("collector_sink_{}", uuid::Uuid::new_v4().simple());
        let mut connection =
            MySqlConnection::connect_with(&options(&host, port, &database, &username, &password))
                .await
                .unwrap();
        sqlx::query(&format!(
            "CREATE TABLE `{table}` (collector_id text, field text, at bigint, num double, text text)"
        ))
        .execute(&mut connection)
        .await
        .unwrap();
        connection.close().await.unwrap();

        let secrets = crate::secrets::MemoryStore::default();
        let secret_id = uuid::Uuid::new_v4();
        secrets.set(secret_id, &password).unwrap();
        let runtime = LivePostgresRuntime {
            secrets,
            body: r#"{"bitcoin":{"lkr":20654321,"usd":67890.5,"eur":62100.25}}"#,
        };
        let temp_dir = tempfile::tempdir().unwrap();
        let db_path = temp_dir.path().join("collectors.db");
        let collectors = Collectors::with(Store::open(&db_path).unwrap());
        let config = SinkConfig {
            id: uuid::Uuid::new_v4(),
            collector_id: BTC.to_owned(),
            kind: store::SinkKind::Mysql,
            host: host.clone(),
            port,
            database: database.clone(),
            username: username.clone(),
            table: table.clone(),
            fields: vec!["usd".into()],
            include_sensitive: false,
            header_name: None,
        };

        collectors.save_sink(&config, secret_id).unwrap();
        assert_eq!(collectors.sinks().unwrap().len(), 1);
        collectors
            .test_sink(&config, &password, &runtime)
            .await
            .unwrap();
        let mut plaintext = config.clone();
        plaintext.port = plaintext_port;
        let error = collectors
            .test_sink(&plaintext, &password, &runtime)
            .await
            .unwrap_err()
            .to_string();
        assert!(!error.contains(&password));
        assert!(error.contains("database sink connection failed"));

        let mut hostile = config.clone();
        hostile.table = "samples; DROP TABLE users".into();
        assert!(collectors.save_sink(&hostile, secret_id).is_err());

        collectors.run(BTC, &runtime, true, 1_000).await.unwrap();
        let mut connection =
            MySqlConnection::connect_with(&options(&host, port, &database, &username, &password))
                .await
                .unwrap();
        let rows = sqlx::query_as::<_, (String, String, i64, Option<f64>, Option<String>)>(
            &format!("SELECT collector_id, field, at, num, text FROM `{table}` ORDER BY at"),
        )
        .fetch_all(&mut connection)
        .await
        .unwrap();
        connection.close().await.unwrap();
        assert_eq!(
            rows,
            [(BTC.to_owned(), "usd".to_owned(), 1_000, Some(67890.5), None)]
        );
        assert!(collectors.store().outbox(config.id, 10).unwrap().is_empty());

        let stop = Command::new("docker")
            .args(["stop", "--timeout", "5", &container])
            .status()
            .unwrap();
        assert!(stop.success());
        collectors.run(BTC, &runtime, true, 1_001).await.unwrap();
        let failed = collectors.sinks().unwrap().remove(0);
        assert_eq!(failed.last_error.as_deref(), Some("Sink delivery failed"));
        assert!(!failed.last_error.unwrap().contains(&password));
        assert_eq!(failed.retry_at, 1_021);
        assert_eq!(collectors.store().outbox(config.id, 10).unwrap().len(), 1);
        collectors.tick(&runtime, true, 1_020).await.unwrap();
        assert_eq!(collectors.store().outbox(config.id, 10).unwrap().len(), 1);

        let start = Command::new("docker")
            .args(["start", &container])
            .status()
            .unwrap();
        assert!(start.success());
        let mut online = false;
        for _ in 0..60 {
            if collectors
                .test_sink(&config, &password, &runtime)
                .await
                .is_ok()
            {
                online = true;
                break;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        assert!(online, "MySQL did not become ready after restart");
        collectors.tick(&runtime, true, 1_021).await.unwrap();
        assert!(collectors.store().outbox(config.id, 10).unwrap().is_empty());
        let mut connection =
            MySqlConnection::connect_with(&options(&host, port, &database, &username, &password))
                .await
                .unwrap();
        let rows = sqlx::query_as::<_, (String, String, i64, Option<f64>, Option<String>)>(
            &format!("SELECT collector_id, field, at, num, text FROM `{table}` ORDER BY at"),
        )
        .fetch_all(&mut connection)
        .await
        .unwrap();
        connection.close().await.unwrap();
        assert_eq!(
            rows,
            [
                (BTC.to_owned(), "usd".to_owned(), 1_000, Some(67890.5), None),
                (BTC.to_owned(), "usd".to_owned(), 1_001, Some(67890.5), None),
            ]
        );

        for entry in fs::read_dir(db_path.parent().unwrap()).unwrap() {
            let bytes = fs::read(entry.unwrap().path()).unwrap();
            assert!(!String::from_utf8_lossy(&bytes).contains(&password));
        }
        let logs = Command::new("docker")
            .args(["logs", &container])
            .output()
            .unwrap();
        let logs = format!(
            "{}{}",
            String::from_utf8_lossy(&logs.stdout),
            String::from_utf8_lossy(&logs.stderr)
        );
        assert!(!logs.contains(&password));
        assert!(
            !collectors.sinks().unwrap()[0]
                .last_error
                .as_deref()
                .unwrap_or_default()
                .contains(&password)
        );
        collectors.delete_sink(config.id).unwrap();
        assert!(collectors.sinks().unwrap().is_empty());
        runtime.secrets.delete(secret_id).unwrap();
    }
    #[tokio::test]
    #[ignore = "requires a local HTTPS server with a self-signed certificate"]
    async fn live_https_sink_rejects_self_signed_certificate() {
        use crate::secrets::SecretStore;

        let endpoint = std::env::var("OPENMEDIA_TEST_HTTPS_URL")
            .expect("OPENMEDIA_TEST_HTTPS_URL must point to the local TLS test server");
        let secret = std::env::var("OPENMEDIA_TEST_HTTP_SECRET")
            .expect("OPENMEDIA_TEST_HTTP_SECRET must be set for this test");
        let secrets = crate::secrets::MemoryStore::default();
        let secret_id = uuid::Uuid::new_v4();
        secrets.set(secret_id, &secret).unwrap();
        let runtime = LivePostgresRuntime {
            secrets,
            body: r#"{"bitcoin":{"lkr":20654321,"usd":67890.5,"eur":62100.25}}"#,
        };
        let collectors = Collectors::with(Store::in_memory().unwrap());
        let config = SinkConfig {
            id: uuid::Uuid::new_v4(),
            collector_id: BTC.to_owned(),
            kind: store::SinkKind::Http,
            host: endpoint,
            port: 443,
            database: String::new(),
            username: String::new(),
            table: "samples".into(),
            fields: vec!["usd".into()],
            include_sensitive: false,
            header_name: Some("Authorization".into()),
        };

        collectors.save_sink(&config, secret_id).unwrap();
        let error = collectors
            .test_sink(&config, &secret, &runtime)
            .await
            .unwrap_err()
            .to_string();
        assert_eq!(error, "collector: sink connection failed");
        assert!(!error.contains(&secret));
        collectors.run(BTC, &runtime, true, 1_000).await.unwrap();
        assert_eq!(collectors.store().outbox(config.id, 10).unwrap().len(), 1);
        let state = collectors.sinks().unwrap().remove(0);
        assert_eq!(state.last_error.as_deref(), Some("Sink delivery failed"));
        assert!(!state.last_error.unwrap().contains(&secret));
    }

    struct LivePostgresRuntime {
        secrets: crate::secrets::MemoryStore,
        body: &'static str,
    }

    impl Runtime for LivePostgresRuntime {
        fn http(&self, _url: &str) -> impl Future<Output = Result<String>> + Send {
            async move { Ok(self.body.to_owned()) }
        }

        async fn page(&self, _collector: &Collector) -> Result<Vec<Option<String>>> {
            Err(Error::Collector("unused in live sink test".into()))
        }

        async fn sink_secret(&self, id: uuid::Uuid) -> Result<zeroize::Zeroizing<String>> {
            sinks::Transport::secret(
                &sinks::NetworkTransport {
                    secrets: &self.secrets,
                },
                id,
            )
            .await
        }

        async fn sink_send(
            &self,
            sink: &SinkState,
            rows: &[OutboxRow],
            secret: &str,
        ) -> Result<()> {
            sinks::Transport::send(
                &sinks::NetworkTransport {
                    secrets: &self.secrets,
                },
                sink,
                rows,
                secret,
            )
            .await
        }

        async fn sink_test(&self, sink: &SinkConfig, secret: &str) -> Result<()> {
            sinks::Transport::test(
                &sinks::NetworkTransport {
                    secrets: &self.secrets,
                },
                sink,
                secret,
            )
            .await
        }
    }

    async fn connection_for_pg(
        host: &str,
        port: u16,
        database: &str,
        username: &str,
        password: &str,
    ) -> sqlx::postgres::PgConnection {
        use sqlx::{
            Connection,
            postgres::{PgConnectOptions, PgConnection, PgSslMode},
        };
        PgConnection::connect_with(
            &PgConnectOptions::new()
                .host(host)
                .port(port)
                .database(database)
                .username(username)
                .password(password)
                .ssl_mode(PgSslMode::Require),
        )
        .await
        .unwrap()
    }
}
