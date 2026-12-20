//! Collectors: data scrapers that read a site or an API while the app is open, keep what changed on
//! the device and show it as a dashboard and as phone widgets. Design: `docs/wiki/collectors.md`.
//!
//! A run happens only while the app is open: a timer ticks once a minute, the shell asks for a tick
//! when it comes to the foreground, and each tick runs the collectors that are due, once, with no
//! back-fill. The floors (minimum interval, active cap, pause after repeated failures, request
//! delay) live here and in the schema, not in a collector.

pub mod alerts;
pub mod ask;
pub mod background;
pub mod block;
pub mod bundled;
pub mod commands;
pub mod dashboard;
pub mod engine;
mod export;
mod fetch;
mod fmt;
pub mod local_widgets;
pub mod locate;
pub mod preview;
mod query;
mod read;
mod render;
pub mod schema;
mod sinks;
mod store;
pub mod value;
pub mod widgets;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use url::Url;

use bundled::Channel;
use dashboard::{Ctx, PageRef};
pub use export::{ExportFormat, ExportScope};
use schema::{Collector, LOCAL_ID_PREFIX, MAX_INTERVAL_MINUTES};
pub use sinks::new_secret_id;
pub use store::{OutboxRow, RunStatus, SinkConfig, SinkState, Store};
use store::{RunInput, State};

use crate::error::{Error, Result};

/// Collectors a free profile may have switched on at once, and a Pro one.
pub const FREE_ACTIVE_CAP: u32 = 1;
pub const PRO_ACTIVE_CAP: u32 = 25;

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
        })
}

/// A fetched page: its final address (after redirects) and its text.
#[derive(Debug, Clone)]
pub struct Fetched {
    pub url: Url,
    pub body: String,
}

/// What a collector run needs from the outside world.
#[allow(async_fn_in_trait)]
pub trait Runtime: Sync {
    fn get(&self, url: &Url) -> impl Future<Output = Result<Fetched>> + Send;
    /// Loads the page in a hidden view of the active profile and returns the rendered document.
    fn render(
        &self,
        url: &Url,
        wait_for: Option<&str>,
        timeout_ms: u32,
    ) -> impl Future<Output = Result<Fetched>> + Send;
    fn pause(&self, delay: Duration) -> impl Future<Output = ()> + Send;
    fn now(&self) -> i64 {
        now()
    }
    /// Reports a crawl's progress; the shell draws a bar.
    fn progress(&self, _collector_id: &str, _progress: engine::Progress) {}
    /// Emits a collector alert without including the matching field or value.
    fn alert(&self, _collector_id: &str) {}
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
    async fn send(&self, sink: &SinkState, rows: &[OutboxRow], secret: &str) -> Result<()> {
        self.sink_send(sink, rows, secret).await
    }
    async fn test(&self, sink: &SinkConfig, secret: &str) -> Result<()> {
        self.sink_test(sink, secret).await
    }
}

/// Whether background refresh is on at all: off until the user opts in.
const BACKGROUND_META: &str = "background_refresh";
const BACKGROUND_OFF_PREFIX: &str = "background_off:";
const CURSORS_PREFIX: &str = "cursors:";
/// The OS cannot run periodic work more often than this (Android's WorkManager floor).
pub const BACKGROUND_MIN_PERIOD_MINUTES: u32 = 15;

/// What a background pass did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct BackgroundRun {
    /// Collectors that ran (successfully or not).
    pub ran: Vec<String>,
    /// Due collectors that need the app open (they read rendered pages).
    pub skipped: Vec<String>,
}

/// Where a collector came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Bundled(Channel),
    Local,
}

impl Origin {
    pub fn label(self) -> &'static str {
        match self {
            Self::Bundled(channel) => channel.label(),
            Self::Local => "local",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub collector: Collector,
    pub origin: Origin,
}

impl Entry {
    /// False for a local collector while the profile is not Pro.
    pub fn available(&self, pro: bool) -> bool {
        pro || self.origin != Origin::Local
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Headline {
    pub label: String,
    pub value: String,
    pub delta: Option<dashboard::Delta>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetBrief {
    pub id: String,
    pub name: String,
    pub template: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldBrief {
    pub name: String,
    pub label: String,
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub unit: Option<String>,
    pub track: bool,
    pub sensitive: bool,
}

/// One collector as the library and the My collectors screen show it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    /// On the My collectors page: your own collectors always are.
    pub added: bool,
    pub name: String,
    pub summary: String,
    pub homepage: Option<String>,
    pub version: String,
    pub tags: Vec<String>,
    pub origin: &'static str,
    pub hosts: Vec<String>,
    pub max_requests: u32,
    pub has_render: bool,
    pub default_minutes: u32,
    pub min_minutes: u32,
    pub interval_minutes: u32,
    pub enabled: bool,
    pub available: bool,
    pub running: bool,
    pub last_run: Option<i64>,
    pub next_due: Option<i64>,
    pub last_status: Option<String>,
    pub failures: u32,
    pub paused: bool,
    pub last_error: Option<String>,
    pub item_count: u32,
    pub watch_count: u32,
    pub run_count: u32,
    pub first_run: Option<i64>,
    pub sparkline: Vec<f64>,
    pub headline: Option<Headline>,
    pub pages: Vec<PageRef>,
    pub widgets: Vec<WidgetBrief>,
    pub fields: Vec<FieldBrief>,
}

/// What one run did.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunReport {
    pub status: RunStatus,
    pub requests: u32,
    pub records: u32,
    pub new: u32,
    pub changed: u32,
    pub gone: u32,
}

/// The active profile's collectors: the bundled library plus the local ones in its store.
pub struct Collectors {
    store: RwLock<Arc<Store>>,
    /// Held for a whole tick so a timer tick and a foreground tick never run a collector twice.
    ticking: tokio::sync::Mutex<()>,
    running: Mutex<HashMap<String, Arc<engine::Control>>>,
}

/// A run that has done nothing for this long is stuck; the user's *Run now* replaces it.
const STALLED_AFTER: Duration = Duration::from_secs(4 * 60);
/// How long a replacing run waits for the stuck one to let go.
const TAKEOVER_WAIT: Duration = Duration::from_secs(10);
/// Past the crawl's own time cap a run is ended whatever it is doing.
const HARD_CAP_GRACE: Duration = Duration::from_secs(5 * 60);

struct RunGuard<'a> {
    running: &'a Mutex<HashMap<String, Arc<engine::Control>>>,
    id: String,
    control: Arc<engine::Control>,
}

impl Drop for RunGuard<'_> {
    fn drop(&mut self) {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        if running
            .get(&self.id)
            .is_some_and(|current| Arc::ptr_eq(current, &self.control))
        {
            running.remove(&self.id);
        }
    }
}

fn effective_interval(collector: &Collector, state: &State) -> u32 {
    state
        .interval_minutes
        .unwrap_or(collector.schedule.every_minutes)
        .max(collector.min_interval())
}

fn stopped() -> Error {
    Error::Collector("the run was stopped".into())
}

/// Seconds until the next try after a failed run. A dropped connection or a busy site usually
/// clears, so the first two failures are tried again soon, but never sooner than the collector's
/// own floor (60 minutes for a crawl of more than three requests) and never later than its
/// interval; after that, and always when a protection turned the reader away, it waits a full
/// interval, since trying sooner only makes a block worse.
fn retry_delay(failures: u32, blocked: bool, interval_minutes: u32, floor_minutes: u32) -> i64 {
    let interval = i64::from(interval_minutes) * 60;
    if blocked {
        return interval;
    }
    match failures {
        0 => 15 * 60,
        1 => 45 * 60,
        _ => interval,
    }
    .max(i64::from(floor_minutes) * 60)
    .min(interval)
}

fn failure_reason(crawl: &engine::Crawl, min_records: u32) -> Option<String> {
    let found = u32::try_from(crawl.records.len()).unwrap_or(u32::MAX);
    let first_note = crawl
        .notes
        .first()
        .map(|note| format!(" ({note})"))
        .unwrap_or_default();
    if let Some(block) = crawl.blocked
        && (crawl.unreachable() || found < min_records)
    {
        Some(block.to_string())
    } else if crawl.unreachable() {
        Some(format!("the site could not be read{first_note}"))
    } else if found < min_records && !crawl.genuinely_empty() {
        Some(format!(
            "found {found} items, expected at least {min_records}{first_note}"
        ))
    } else if crawl.layout_suspect() {
        Some(format!(
            "the page layout may have changed: {} of {} matching elements could not be read",
            crawl.skipped,
            u64::from(crawl.skipped) + u64::from(found)
        ))
    } else {
        None
    }
}

impl Collectors {
    pub fn load(path: PathBuf) -> Result<Self> {
        Ok(Self::with(Store::open(&path)?))
    }

    pub fn with(store: Store) -> Self {
        Self {
            store: RwLock::new(Arc::new(store)),
            ticking: tokio::sync::Mutex::new(()),
            running: Mutex::new(HashMap::new()),
        }
    }

    /// Switches to another profile's collectors.
    pub fn adopt(&self, other: Self) {
        let incoming = other.store();
        *self.store.write().unwrap_or_else(PoisonError::into_inner) = incoming;
    }

    pub fn store(&self) -> Arc<Store> {
        Arc::clone(&self.store.read().unwrap_or_else(PoisonError::into_inner))
    }

    /// Bundled collectors, then the local ones; a local definition that no longer parses is skipped.
    pub fn catalog(&self) -> Result<Vec<Entry>> {
        let mut entries: Vec<Entry> = bundled::all()
            .iter()
            .map(|bundled| Entry {
                collector: bundled.collector.clone(),
                origin: Origin::Bundled(bundled.channel),
            })
            .collect();
        for text in self.store().defs()? {
            if let Ok(collector) = Collector::parse(&text) {
                entries.push(Entry {
                    collector,
                    origin: Origin::Local,
                });
            }
        }
        Ok(entries)
    }

    pub fn entry(&self, id: &str) -> Result<Option<Entry>> {
        Ok(self
            .catalog()?
            .into_iter()
            .find(|entry| entry.collector.id == id))
    }

    fn require_entry(&self, id: &str) -> Result<Entry> {
        self.entry(id)?
            .ok_or_else(|| Error::Collector("no such collector".into()))
    }

    fn require_available(&self, id: &str, pro: bool) -> Result<Entry> {
        let entry = self.require_entry(id)?;
        if entry.available(pro) {
            Ok(entry)
        } else {
            Err(Error::ProRequired)
        }
    }

    /// Runs `read` over one collector's stored data, for a question the user asked about it.
    pub fn with_data<T>(
        &self,
        id: &str,
        pro: bool,
        at: i64,
        read: impl FnOnce(&Ctx<'_>) -> T,
    ) -> Result<T> {
        let entry = self.require_available(id, pro)?;
        let store = self.store();
        let state = store.state(id)?;
        Ok(read(&Ctx {
            store: &store,
            collector: &entry.collector,
            state: &state,
            now: at,
        }))
    }

    pub fn is_running(&self, id: &str) -> bool {
        self.running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains_key(id)
    }

    pub fn items(&self, pro: bool, at: i64) -> Result<Vec<Item>> {
        let store = self.store();
        self.catalog()?
            .iter()
            .map(|entry| self.item(&store, entry, pro, at))
            .collect()
    }

    pub fn item_for(&self, id: &str, pro: bool, at: i64) -> Result<Item> {
        let entry = self.require_entry(id)?;
        self.item(&self.store(), &entry, pro, at)
    }

    fn item(&self, store: &Store, entry: &Entry, pro: bool, at: i64) -> Result<Item> {
        let collector = &entry.collector;
        let state = store.state(&collector.id)?;
        let ctx = Ctx {
            store,
            collector,
            state: &state,
            now: at,
        };
        let (headline, sparkline) = dashboard::headline(&ctx)?;
        Ok(Item {
            id: collector.id.clone(),
            added: state.added || matches!(entry.origin, Origin::Local),
            name: collector.name.clone(),
            summary: collector.meta.summary.clone().unwrap_or_default(),
            homepage: collector.meta.homepage.clone(),
            version: collector.version.clone(),
            tags: collector.meta.tags.clone(),
            origin: entry.origin.label(),
            hosts: collector.source.hosts.clone(),
            max_requests: collector.source.max_requests,
            has_render: collector.has_render(),
            default_minutes: collector.schedule.every_minutes,
            min_minutes: collector.min_interval(),
            interval_minutes: effective_interval(collector, &state),
            enabled: state.enabled,
            available: entry.available(pro),
            running: self.is_running(&collector.id),
            last_run: state.last_run,
            next_due: (state.enabled && !state.paused).then_some(state.next_due),
            last_status: state.last_status.clone(),
            failures: state.failures,
            paused: state.paused,
            last_error: state.last_error.clone(),
            item_count: store.item_count(&collector.id)?,
            watch_count: store.watch_count(&collector.id)?,
            run_count: store.run_count(&collector.id)?,
            first_run: store.first_run(&collector.id)?,
            sparkline,
            headline,
            pages: collector
                .dashboard
                .pages
                .iter()
                .map(|page| PageRef {
                    id: page.id.clone(),
                    title: page.title.clone(),
                })
                .collect(),
            widgets: collector
                .widgets
                .iter()
                .map(|widget| WidgetBrief {
                    id: widget.id.clone(),
                    name: widget.name.clone(),
                    template: widgets::template_name(widget.template),
                })
                .collect(),
            fields: collector
                .record
                .fields
                .iter()
                .map(|field| FieldBrief {
                    name: field.name.clone(),
                    label: field.label().to_owned(),
                    kind: field_kind(field.kind),
                    unit: field.unit.clone(),
                    track: field.track,
                    sensitive: field.sensitive,
                })
                .collect(),
        })
    }

    pub fn set_enabled(&self, id: &str, enabled: bool, pro: bool, at: i64) -> Result<()> {
        self.require_available(id, pro)?;
        let store = self.store();
        if enabled && !store.state(id)?.enabled {
            let cap = if pro { PRO_ACTIVE_CAP } else { FREE_ACTIVE_CAP };
            if self.enabled_available(&store, pro)? >= cap {
                let noun = if cap == 1 { "collector" } else { "collectors" };
                return Err(Error::Collector(format!(
                    "at most {cap} {noun} can be switched on at once"
                )));
            }
        }
        store.set_enabled(id, enabled, at)
    }

    /// How many collectors the plan can use are switched on. A local collector left on by a
    /// lapsed Pro plan does not run and cannot be switched off, so it must not use up the cap.
    fn enabled_available(&self, store: &Store, pro: bool) -> Result<u32> {
        let mut count = 0;
        for id in store.enabled_ids()? {
            if self.entry(&id)?.is_some_and(|entry| entry.available(pro)) {
                count += 1;
            }
        }
        Ok(count)
    }

    pub fn set_interval(&self, id: &str, minutes: u32, pro: bool, at: i64) -> Result<()> {
        let entry = self.require_available(id, pro)?;
        let floor = entry.collector.min_interval();
        if !(floor..=MAX_INTERVAL_MINUTES).contains(&minutes) {
            return Err(Error::Collector(format!(
                "the interval must be between {floor} and {MAX_INTERVAL_MINUTES} minutes"
            )));
        }
        self.store().set_interval(id, Some(minutes), at)
    }
    pub fn alert_rule(&self, id: &str, pro: bool) -> Result<Option<alerts::AlertRule>> {
        self.require_available(id, pro)?;
        Ok(self.store().alert_rule(id)?.map(|(rule, _, _)| rule))
    }

    pub fn set_alert_rule(&self, id: &str, rule: &alerts::AlertRule, pro: bool) -> Result<()> {
        let entry = self.require_available(id, pro)?;
        rule.validate(&entry.collector.record.fields)
            .map_err(|reason| Error::Collector(reason.into()))?;
        self.store().save_alert_rule(id, rule)
    }

    pub fn resume(&self, id: &str, pro: bool, at: i64) -> Result<()> {
        self.require_available(id, pro)?;
        self.store().resume(id, at)
    }

    pub fn clear_data(&self, id: &str, pro: bool) -> Result<()> {
        self.require_available(id, pro)?;
        self.store().clear_data(id)
    }

    /// Saves a collector the user accepted as a local one. Requires Pro.
    pub fn save_local(&self, collector: &Collector, pro: bool) -> Result<()> {
        if !pro {
            return Err(Error::ProRequired);
        }
        collector.validate()?;
        if !collector.is_local() {
            return Err(Error::Collector(
                "a local collector's id starts with local.".into(),
            ));
        }
        if bundled::all()
            .iter()
            .any(|bundled| bundled.collector.id == collector.id)
        {
            return Err(Error::Collector(
                "that id belongs to a bundled collector".into(),
            ));
        }
        self.store()
            .save_def(&collector.id, &serde_json::to_string(collector)?)
    }

    /// Replaces only local collector definitions; readings, state and sinks are left untouched.
    pub fn replace_backup_defs(&self, definitions: &[(String, String)]) -> Result<()> {
        self.store().replace_local_defs(definitions)
    }

    /// Puts a library collector on the My collectors page, switched off.
    pub fn add(&self, id: &str, pro: bool, at: i64) -> Result<()> {
        self.require_available(id, pro)?;
        self.store().set_added(id, true, at)
    }

    /// Takes a collector off the My collectors page: a library one is switched off and kept
    /// with its data, one of your own is deleted. Returns the sink secrets to forget.
    pub fn remove(&self, id: &str, at: i64) -> Result<Vec<uuid::Uuid>> {
        if id.starts_with(LOCAL_ID_PREFIX) {
            return self.store().remove(id);
        }
        self.require_entry(id)?;
        self.store().set_added(id, false, at)?;
        Ok(Vec::new())
    }

    /// Makes a local copy of any collector with its collected data; the copy starts switched off.
    pub fn fork(&self, id: &str, pro: bool) -> Result<String> {
        let entry = self.require_available(id, pro)?;
        if !pro {
            return Err(Error::ProRequired);
        }
        let slug = entry
            .collector
            .id
            .rsplit('.')
            .next()
            .unwrap_or("collector")
            .to_owned();
        let taken: HashSet<String> = self
            .catalog()?
            .into_iter()
            .map(|entry| entry.collector.id)
            .collect();
        let new_id = (1..)
            .map(|n| {
                if n == 1 {
                    format!("{LOCAL_ID_PREFIX}{slug}")
                } else {
                    format!("{LOCAL_ID_PREFIX}{slug}-{n}")
                }
            })
            .find(|candidate| !taken.contains(candidate))
            .unwrap_or_else(|| format!("{LOCAL_ID_PREFIX}{slug}"));
        let mut copy = entry.collector.clone();
        copy.id.clone_from(&new_id);
        self.save_local(&copy, pro)?;
        self.store().clone_data(id, &new_id)?;
        Ok(new_id)
    }

    pub fn set_watched(&self, id: &str, key: &str, watched: bool, at: i64) -> Result<()> {
        self.store().set_watched(id, key, watched, at)
    }

    /// Claims the collector's one run slot. With `replace_after`, a run that has made no progress
    /// for that long is stopped and replaced (the user's *Run now* on a stuck collector); without
    /// it, a collector that is running is simply busy.
    async fn begin(&self, id: &str, replace_after: Option<Duration>) -> Result<RunGuard<'_>> {
        let give_up = tokio::time::Instant::now() + TAKEOVER_WAIT;
        loop {
            {
                let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
                match running.get(id) {
                    None => {
                        let control = Arc::new(engine::Control::new());
                        running.insert(id.to_owned(), Arc::clone(&control));
                        return Ok(RunGuard {
                            running: &self.running,
                            id: id.to_owned(),
                            control,
                        });
                    }
                    Some(current) => match replace_after {
                        Some(after) if current.idle() >= after => current.cancel(),
                        _ => {
                            return Err(Error::Collector(
                                "this collector is already running".into(),
                            ));
                        }
                    },
                }
            }
            if tokio::time::Instant::now() >= give_up {
                return Err(Error::Collector(
                    "the stuck run has not let go yet; try again in a moment".into(),
                ));
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// Runs one collector now. A failed run is recorded against the collector and returned as an
    /// error carrying the reason.
    pub async fn run<R: Runtime>(&self, runtime: &R, id: &str, pro: bool) -> Result<RunReport> {
        self.run_as(runtime, id, pro, None).await
    }

    /// Like `run`, for a user who asked: a run of this collector that stopped making progress is
    /// ended and replaced instead of blocking it until the app restarts.
    pub async fn run_now<R: Runtime>(&self, runtime: &R, id: &str, pro: bool) -> Result<RunReport> {
        self.run_as(runtime, id, pro, Some(STALLED_AFTER)).await
    }

    pub(crate) async fn run_as<R: Runtime>(
        &self,
        runtime: &R,
        id: &str,
        pro: bool,
        replace_after: Option<Duration>,
    ) -> Result<RunReport> {
        self.run_limited(runtime, id, pro, replace_after, engine::Limits::full())
            .await
    }

    /// Runs one collector under `limits`. A crawl that hits the wall-clock cap keeps what it read
    /// and is stored as `Partial`.
    pub(crate) async fn run_limited<R: Runtime>(
        &self,
        runtime: &R,
        id: &str,
        pro: bool,
        replace_after: Option<Duration>,
        limits: engine::Limits,
    ) -> Result<RunReport> {
        let entry = self.require_available(id, pro)?;
        let guard = self.begin(id, replace_after).await?;
        let control = Arc::clone(&guard.control);
        control.set_cursors(self.load_cursors(id)?);
        let collector = &entry.collector;
        let store = self.store();
        let state = store.state(id)?;
        let interval = effective_interval(collector, &state);
        let started = runtime.now();
        let report = |progress: engine::Progress| runtime.progress(id, progress);
        let crawl = tokio::select! {
            result = engine::crawl(collector, runtime, limits, &control, &report) => result,
            () = control.stopped() => Err(stopped()),
            () = tokio::time::sleep(limits.max_run + HARD_CAP_GRACE) => Err(Error::Collector(
                "the run stopped answering and was ended".into(),
            )),
        };
        let finished = runtime.now().max(started);
        if control.is_cancelled() {
            return Err(stopped());
        }
        let fail = |reason: &str, requests: u32, blocked: bool| {
            store.record_failure(
                id,
                reason,
                started,
                finished,
                requests,
                retry_delay(state.failures, blocked, interval, collector.min_interval()),
            )
        };
        let crawl = match crawl {
            Ok(crawl) => crawl,
            Err(error) => {
                fail(&error.to_string(), 0, matches!(error, Error::Blocked(_)))?;
                return Err(error);
            }
        };
        let min_records =
            if collector.source.window && (!crawl.complete || !crawl.cursors.is_empty()) {
                1
            } else {
                collector.source.min_records
            };
        if let Some(reason) = failure_reason(&crawl, min_records) {
            self.keep_failure_cursors(id, &crawl.cursors)?;
            fail(&reason, crawl.requests, crawl.blocked.is_some())?;
            return Err(Error::Collector(reason));
        }
        let cursors = self.merged_cursors(id, &crawl.cursors)?;
        let status = if crawl.complete {
            RunStatus::Ok
        } else {
            RunStatus::Partial
        };
        let applied = store.apply_run_resuming(
            collector,
            &crawl.records,
            &RunInput {
                started,
                finished,
                status,
                requests: crawl.requests,
                skipped: crawl.skipped,
                complete: crawl.complete && !collector.source.window,
                interval_minutes: interval,
                retention_days: collector.retention.days,
            },
            cursors
                .as_ref()
                .map(|(key, value)| (key.as_str(), value.as_deref())),
        )?;
        if store.evaluate_alert(id, finished)? {
            runtime.alert(id);
        }
        Ok(RunReport {
            status,
            requests: crawl.requests,
            records: u32::try_from(crawl.records.len()).unwrap_or(u32::MAX),
            new: applied.new,
            changed: applied.changed,
            gone: applied.gone,
        })
    }

    /// Runs every due collector once, one after another. Returns the ids that ran (successfully or
    /// not); a failure is already recorded and does not stop the others.
    pub async fn run_due<R: Runtime>(&self, runtime: &R, pro: bool) -> Result<Vec<String>> {
        let _tick = self.ticking.lock().await;
        let mut ran = Vec::new();
        for id in self.store().due(runtime.now())? {
            if self.entry(&id)?.is_none_or(|entry| !entry.available(pro)) {
                continue;
            }
            let _ = self.run(runtime, &id, pro).await;
            ran.push(id);
        }
        Ok(ran)
    }

    /// Runs the due collectors that can be read without the app's hidden page view, one after
    /// another, within `budget`. A collector with a rendered step is left for the next foreground
    /// run and is neither run nor counted as failing. The run that is going when the budget ends
    /// keeps what it read and is stored as `Partial`; collectors not reached stay due. Sinks are
    /// not touched, so their credentials are never read here.
    pub async fn run_due_background<R: Runtime>(
        &self,
        runtime: &R,
        pro: bool,
        budget: Duration,
    ) -> Result<BackgroundRun> {
        let _tick = self.ticking.lock().await;
        let deadline = tokio::time::Instant::now() + budget;
        let mut outcome = BackgroundRun::default();
        for id in self.store().due(runtime.now())? {
            let Some(entry) = self.entry(&id)?.filter(|entry| entry.available(pro)) else {
                continue;
            };
            if self.background_off(&id)? {
                continue;
            }
            if entry.collector.has_render() {
                outcome.skipped.push(id);
                continue;
            }
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                break;
            }
            let limits = engine::Limits {
                max_run: remaining.min(engine::Limits::full().max_run),
                ..engine::Limits::full()
            };
            let _ = self.run_limited(runtime, &id, pro, None, limits).await;
            outcome.ran.push(id);
        }
        Ok(outcome)
    }

    /// Where the last runs stopped reading the lists a collector resumes, by step and address.
    fn load_cursors(&self, id: &str) -> Result<HashMap<String, u32>> {
        Ok(self
            .store()
            .meta(&format!("{CURSORS_PREFIX}{id}"))?
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default())
    }

    /// The `meta` entry holding every cursor of a collector once `update` is applied, to be
    /// stored with the run; `None` when the run touched no cursor.
    fn merged_cursors(
        &self,
        id: &str,
        update: &BTreeMap<String, Option<u32>>,
    ) -> Result<Option<(String, Option<String>)>> {
        if update.is_empty() {
            return Ok(None);
        }
        let mut kept = self.load_cursors(id)?;
        for (key, next) in update {
            match next {
                Some(next) => kept.insert(key.clone(), *next),
                None => kept.remove(key),
            };
        }
        let text = (!kept.is_empty())
            .then(|| serde_json::to_string(&kept))
            .transpose()
            .map_err(|error| Error::Collector(error.to_string()))?;
        Ok(Some((format!("{CURSORS_PREFIX}{id}"), text)))
    }

    /// A run that failed commits no records, so the offsets it reached are not kept; what is kept
    /// is what cannot skip anything unread: the count of runs a page failed in a row, and a list
    /// starting over (its end, or a page declared to end it).
    fn keep_failure_cursors(&self, id: &str, update: &BTreeMap<String, Option<u32>>) -> Result<()> {
        let settled: BTreeMap<String, Option<u32>> = update
            .iter()
            .filter(|(key, next)| next.is_none() || key.ends_with("|errors"))
            .map(|(key, next)| (key.clone(), *next))
            .collect();
        if let Some((key, value)) = self.merged_cursors(id, &settled)? {
            self.store().set_meta(&key, value.as_deref())?;
        }
        Ok(())
    }

    /// Whether the user switched background refresh on. Off until they do.
    pub fn background_enabled(&self) -> Result<bool> {
        Ok(self.store().meta(BACKGROUND_META)?.as_deref() == Some("1"))
    }

    pub fn set_background_enabled(&self, enabled: bool) -> Result<()> {
        self.store()
            .set_meta(BACKGROUND_META, enabled.then_some("1"))
    }

    /// Whether the user kept this collector out of background refresh.
    pub fn background_off(&self, id: &str) -> Result<bool> {
        Ok(self
            .store()
            .meta(&format!("{BACKGROUND_OFF_PREFIX}{id}"))?
            .is_some())
    }

    pub fn set_background_off(&self, id: &str, off: bool) -> Result<()> {
        self.store()
            .set_meta(&format!("{BACKGROUND_OFF_PREFIX}{id}"), off.then_some("1"))
    }

    /// How often the OS should wake a background refresh: the shortest interval among the enabled
    /// collectors it can run (no rendered steps, not opted out), never below the OS floor. `None`
    /// when background refresh is off or nothing qualifies, which cancels the OS schedule.
    pub fn background_period(&self, pro: bool) -> Result<Option<u32>> {
        if !self.background_enabled()? {
            return Ok(None);
        }
        let store = self.store();
        let mut shortest: Option<u32> = None;
        for entry in self.catalog()? {
            if !entry.available(pro) || entry.collector.has_render() {
                continue;
            }
            let state = store.state(&entry.collector.id)?;
            if !state.enabled || state.paused || self.background_off(&entry.collector.id)? {
                continue;
            }
            let interval = effective_interval(&entry.collector, &state);
            shortest = Some(shortest.map_or(interval, |current| current.min(interval)));
        }
        Ok(shortest.map(|minutes| minutes.max(BACKGROUND_MIN_PERIOD_MINUTES)))
    }

    /// Delivers queued rows to every sink that is due; one that fails backs off.
    pub async fn deliver_sinks<R: Runtime>(&self, runtime: &R) -> Result<()> {
        let store = self.store();
        let at = runtime.now();
        for sink in store
            .sinks()?
            .into_iter()
            .filter(|sink| sink.enabled && sink.retry_at <= at)
        {
            for _ in 0..50 {
                let rows = store.outbox(sink.config.id, sinks::OUTBOX_BATCH)?;
                let Some(last) = rows.last().map(|row| row.sequence) else {
                    break;
                };
                if sinks::deliver_one(&sink, &rows, runtime).await.is_ok() {
                    store.outbox_success(sink.config.id, last)?;
                } else {
                    store.outbox_failure(sink.config.id, at, "Sink delivery failed")?;
                    break;
                }
            }
        }
        Ok(())
    }

    pub fn dashboard_page(
        &self,
        id: &str,
        page_id: Option<&str>,
        pro: bool,
        at: i64,
    ) -> Result<dashboard::DashboardPage> {
        let entry = self.require_available(id, pro)?;
        let store = self.store();
        let state = store.state(id)?;
        dashboard::page(
            &Ctx {
                store: &store,
                collector: &entry.collector,
                state: &state,
                now: at,
            },
            page_id,
        )
    }

    pub fn dashboard_panel(
        &self,
        id: &str,
        panel_id: &str,
        table: &dashboard::TableCtx,
        pro: bool,
        at: i64,
    ) -> Result<dashboard::PanelOut> {
        let entry = self.require_available(id, pro)?;
        let store = self.store();
        let state = store.state(id)?;
        dashboard::panel(
            &Ctx {
                store: &store,
                collector: &entry.collector,
                state: &state,
                now: at,
            },
            panel_id,
            table,
        )
    }

    pub fn item_detail(
        &self,
        id: &str,
        key: &str,
        pro: bool,
        at: i64,
    ) -> Result<dashboard::ItemDetail> {
        let entry = self.require_available(id, pro)?;
        let store = self.store();
        let state = store.state(id)?;
        dashboard::item_detail(
            &Ctx {
                store: &store,
                collector: &entry.collector,
                state: &state,
                now: at,
            },
            key,
        )
    }

    /// The widget snapshot for every collector and local widget the profile may use.
    pub fn widget_snapshot(&self, pro: bool, at: i64) -> Result<widgets::Snapshot> {
        self.widget_snapshot_with_state(pro, at, &local_widgets::WidgetsState::default())
    }

    pub fn widget_snapshot_with_state(
        &self,
        pro: bool,
        at: i64,
        state: &local_widgets::WidgetsState,
    ) -> Result<widgets::Snapshot> {
        let entries: Vec<Entry> = self
            .catalog()?
            .into_iter()
            .filter(|entry| entry.available(pro))
            .collect();
        let store = self.store();
        let local_widgets = store
            .local_widgets()?
            .iter()
            .map(|json| local_widgets::LocalWidget::parse(json))
            .collect::<Result<Vec<_>>>()?;
        widgets::snapshot_with_local(&store, &entries, &local_widgets, state, at)
    }

    pub fn local_widgets(&self) -> Result<Vec<local_widgets::LocalWidget>> {
        self.store()
            .local_widgets()?
            .iter()
            .map(|json| local_widgets::LocalWidget::parse(json))
            .collect()
    }

    pub fn save_local_widget(&self, json: &str, pro: bool) -> Result<()> {
        let widget = local_widgets::LocalWidget::parse(json)?;
        let store = self.store();
        let existing = store.local_widgets()?;
        let is_new = existing
            .iter()
            .map(|json| local_widgets::LocalWidget::parse(json))
            .collect::<Result<Vec<_>>>()?
            .iter()
            .all(|saved| saved.id() != widget.id());
        let cap = if pro { 8 } else { 3 };
        if is_new && existing.len() >= cap {
            return Err(Error::Collector(format!(
                "at most {cap} local widgets can be created"
            )));
        }
        store.save_local_widget(widget.id(), &serde_json::to_string(&widget)?)
    }

    pub fn delete_local_widget(&self, id: &str) -> Result<()> {
        if !self.local_widgets()?.iter().any(|widget| widget.id() == id) {
            return Err(Error::Collector("no such local widget".into()));
        }
        self.store().delete_local_widget(id)
    }

    pub fn reorder_local_widgets(&self, ids: &[String]) -> Result<()> {
        self.store().reorder_local_widgets(ids)
    }

    pub fn set_default_widget(&self, collector_id: &str, widget_id: &str, pro: bool) -> Result<()> {
        let found = if collector_id == "local" {
            self.local_widgets()?
                .iter()
                .any(|widget| widget.id() == widget_id)
        } else {
            let entry = self.require_available(collector_id, pro)?;
            entry
                .collector
                .widgets
                .iter()
                .any(|widget| widget.id == widget_id)
        };
        if !found {
            return Err(Error::Collector("no such widget".into()));
        }
        self.store().set_meta(
            widgets::DEFAULT_META,
            Some(&format!("{collector_id}|{widget_id}")),
        )
    }

    pub fn sinks(&self) -> Result<Vec<SinkState>> {
        self.store().sinks()
    }

    pub fn sink_secret(&self, id: uuid::Uuid) -> Result<Option<uuid::Uuid>> {
        self.store().sink_secret(id)
    }

    pub fn delete_sink(&self, id: uuid::Uuid) -> Result<Option<uuid::Uuid>> {
        self.store().delete_sink(id)
    }

    pub fn save_sink(&self, config: &SinkConfig, secret_id: uuid::Uuid) -> Result<()> {
        sinks::validate_config(config)?;
        self.require_entry(&config.collector_id)?;
        self.store().save_sink(config, secret_id)
    }

    pub async fn test_sink<R: Runtime>(
        &self,
        config: &SinkConfig,
        credential: &str,
        runtime: &R,
    ) -> Result<()> {
        sinks::validate_config(config)?;
        runtime.sink_test(config, credential).await
    }

    pub fn export(
        &self,
        id: &str,
        scope: ExportScope,
        format: ExportFormat,
        include_sensitive: bool,
        pro: bool,
    ) -> Result<String> {
        if !pro {
            return Err(Error::ProRequired);
        }
        let entry = self.require_available(id, pro)?;
        export::export(
            &self.store(),
            &entry.collector,
            scope,
            format,
            include_sensitive,
        )
    }
}

fn field_kind(kind: schema::FieldType) -> &'static str {
    match kind {
        schema::FieldType::Text => "text",
        schema::FieldType::Number => "number",
        schema::FieldType::Bool => "bool",
        schema::FieldType::Url => "url",
        schema::FieldType::Image => "image",
    }
}

#[cfg(test)]
pub(crate) mod tests;
