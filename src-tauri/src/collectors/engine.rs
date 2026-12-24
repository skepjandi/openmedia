//! Running a collector's crawl: follow the steps, fetch each page politely, read it, and gather the
//! records. Nothing here touches the store; the caller decides what a run's outcome means.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::Notify;

use url::Url;

use super::block::{self, Block};
use super::read::{self, Rec};
use super::schema::{Collector, Paginate, Step};
use super::{Fetched, Runtime};
use crate::error::{Error, Result};
/// The key under which a resuming crawl remembers which address to start with.
const UNIT_CURSOR: &str = "@unit";

const MAX_NOTES: usize = 20;
/// Pages in a row that a protection or a rate limit turned away before the crawl gives up; one
/// page's refusal only skips that page.
const BLOCK_LIMIT: u32 = 3;
/// Pages in a row that got no answer at all (each already tried four times) before the crawl
/// gives up on the site.
const SILENCE_LIMIT: u32 = 3;
/// Extra rest after a turned-away page, per page in a row, on top of the collector's own delay.
const COOLDOWN: Duration = Duration::from_secs(5);

/// Lets a run be stopped from outside and shows whether it is still making progress, so a run that
/// hangs can be replaced instead of blocking its collector for good.
#[derive(Debug)]
pub struct Control {
    origin: Instant,
    cancelled: AtomicBool,
    wake: Notify,
    beat_ms: AtomicU64,
    cursors: Mutex<HashMap<String, u32>>,
}

impl Default for Control {
    fn default() -> Self {
        Self::new()
    }
}

impl Control {
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
            cancelled: AtomicBool::new(false),
            wake: Notify::new(),
            beat_ms: AtomicU64::new(0),
            cursors: Mutex::new(HashMap::new()),
        }
    }

    /// Where the last run stopped reading each `resume` list, keyed by step and address.
    pub fn set_cursors(&self, cursors: HashMap<String, u32>) {
        *self.cursors.lock().unwrap_or_else(PoisonError::into_inner) = cursors;
    }

    fn cursor(&self, key: &str) -> Option<u32> {
        self.cursors
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(key)
            .copied()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.wake.notify_one();
    }

    /// Completes once the run is cancelled.
    pub async fn stopped(&self) {
        while !self.is_cancelled() {
            self.wake.notified().await;
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    pub fn beat(&self) {
        let elapsed = u64::try_from(self.origin.elapsed().as_millis()).unwrap_or(u64::MAX);
        self.beat_ms.store(elapsed, Ordering::SeqCst);
    }

    /// How long since the run last did anything.
    pub fn idle(&self) -> Duration {
        self.origin
            .elapsed()
            .saturating_sub(Duration::from_millis(self.beat_ms.load(Ordering::SeqCst)))
    }
}

/// What a crawl may do beyond what the collector itself allows. The assistant's test runs use
/// `Limits::test()`.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_requests: u32,
    pub max_pages_per_step: u32,
    /// Wall-clock cap for the whole crawl; what was read by then is kept.
    pub max_run: Duration,
}

impl Limits {
    pub const fn full() -> Self {
        Self {
            max_requests: u32::MAX,
            max_pages_per_step: u32::MAX,
            max_run: Duration::from_secs(60 * 60),
        }
    }

    pub const fn test() -> Self {
        Self {
            max_requests: 12,
            max_pages_per_step: 3,
            max_run: Duration::from_secs(120),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub requests: u32,
    pub max_requests: u32,
    pub records: u32,
}

#[derive(Debug, Default)]
pub struct Crawl {
    pub records: Vec<Rec>,
    pub requests: u32,
    pub failed_requests: u32,
    pub skipped: u32,
    pub duplicates: u32,
    /// Pages with no records that carried their `records.empty` marker: an empty result the site
    /// really gave, not a layout change.
    pub confirmed_empty: u32,
    /// Pages of a records step with no records and no marker: nothing says they are really empty.
    pub unconfirmed_empty: u32,
    /// Every requested page answered and the budget was not exhausted.
    pub complete: bool,
    pub notes: Vec<String>,
    /// The last time a protection or a rate limit turned a page away.
    pub blocked: Option<Block>,
    /// The run was stopped from outside; nothing it read should be kept.
    pub cancelled: bool,
    /// The wall-clock cap ended the crawl early.
    pub timed_out: bool,
    /// For each `resume` list this run touched: the offset to continue from next time, or `None`
    /// when the list ended or wrapped and the next run starts over.
    pub cursors: BTreeMap<String, Option<u32>>,
    stopped: bool,
}

impl Crawl {
    fn note(&mut self, text: String) {
        if self.notes.len() < MAX_NOTES {
            self.notes.push(text);
        }
    }

    /// True when the crawl read nothing at all because no request succeeded.
    pub fn unreachable(&self) -> bool {
        self.requests > 0 && self.failed_requests == self.requests
    }

    /// Every page was answered, none had a record, and each of them carried the collector's own
    /// empty marker: the site really has nothing to list.
    pub fn genuinely_empty(&self) -> bool {
        self.records.is_empty()
            && self.skipped == 0
            && self.confirmed_empty > 0
            && self.unconfirmed_empty == 0
            && self.complete
            && self.blocked.is_none()
    }

    /// More than half of the elements that looked like records could not be read: the page layout
    /// most likely changed.
    pub fn layout_suspect(&self) -> bool {
        let seen = self.records.len() as u64 + u64::from(self.skipped);
        seen > 0 && u64::from(self.skipped) * 2 > seen
    }
}

struct State<'a, R: Runtime> {
    collector: &'a Collector,
    runtime: &'a R,
    limits: Limits,
    control: &'a Control,
    started: Instant,
    budget: u32,
    visited: HashSet<String>,
    keys: HashMap<String, ()>,
    block_streak: u32,
    silence_streak: u32,
    /// The last step was cut short (stopped, or out of budget) before its list ended.
    interrupted: bool,
    crawl: Crawl,
    on_progress: &'a (dyn Fn(Progress) + Sync),
}

pub async fn crawl<R: Runtime>(
    collector: &Collector,
    runtime: &R,
    limits: Limits,
    control: &Control,
    on_progress: &(dyn Fn(Progress) + Sync),
) -> Result<Crawl> {
    control.beat();
    let mut state = State {
        collector,
        runtime,
        limits,
        control,
        started: Instant::now(),
        budget: collector.source.max_requests.min(limits.max_requests),
        visited: HashSet::new(),
        keys: HashMap::new(),
        block_streak: 0,
        silence_streak: 0,
        interrupted: false,
        crawl: Crawl {
            complete: true,
            ..Crawl::default()
        },
        on_progress,
    };
    if collector.source.steps.iter().any(|step| {
        step.paginate
            .as_ref()
            .is_some_and(|paginate| paginate.resume.is_some())
    }) {
        state.run_units().await?;
        return Ok(state.crawl);
    }
    let mut links: HashMap<&str, Vec<Url>> = HashMap::new();
    for step in &collector.source.steps {
        let inputs = if step.from == "seed" {
            step.urls
                .iter()
                .filter_map(|raw| Url::parse(raw).ok())
                .collect()
        } else {
            links.get(step.from.as_str()).cloned().unwrap_or_default()
        };
        let found = state.run_step(step, inputs).await?;
        if state.crawl.stopped {
            break;
        }
        if step.links.is_some() {
            links.insert(&step.id, found);
        }
    }
    Ok(state.crawl)
}

impl<R: Runtime> State<'_, R> {
    fn host_allowed(&self, url: &Url) -> bool {
        url.host_str().is_some_and(|host| {
            self.collector
                .source
                .hosts
                .iter()
                .any(|allowed| allowed == host)
        })
    }

    /// A collector that resumes reads every seed address as one unit, starting at the unit the
    /// last run was cut short in, so a run that ends early (budget, time, a block) never leaves
    /// the addresses listed last unread for good.
    async fn run_units(&mut self) -> Result<()> {
        let collector = self.collector;
        let units: Vec<(&Step, Url)> = collector
            .source
            .steps
            .iter()
            .flat_map(|step| {
                step.urls
                    .iter()
                    .filter_map(|raw| Url::parse(raw).ok())
                    .map(move |url| (step, url))
            })
            .collect();
        if units.is_empty() {
            return Ok(());
        }
        let start = self
            .control
            .cursor(UNIT_CURSOR)
            .map_or(0, |saved| saved as usize % units.len());
        for offset in 0..units.len() {
            let index = (start + offset) % units.len();
            let (step, url) = &units[index];
            self.interrupted = false;
            self.run_step(step, vec![url.clone()]).await?;
            let last = offset + 1 == units.len();
            if self.interrupted || self.crawl.stopped {
                let at = u32::try_from(index).unwrap_or(0);
                self.crawl.cursors.insert(UNIT_CURSOR.into(), Some(at));
                return Ok(());
            }
            if self.budget == 0 && !last {
                let next = u32::try_from((index + 1) % units.len()).unwrap_or(0);
                self.crawl.cursors.insert(UNIT_CURSOR.into(), Some(next));
                self.crawl.complete = false;
                self.crawl
                    .note("the request budget ended before every address was read".into());
                return Ok(());
            }
        }
        self.crawl.cursors.insert(UNIT_CURSOR.into(), None);
        Ok(())
    }

    async fn run_step(&mut self, step: &Step, inputs: Vec<Url>) -> Result<Vec<Url>> {
        let mut found: Vec<Url> = Vec::new();
        let mut found_set: HashSet<String> = HashSet::new();
        let link_limit = step.links.as_ref().map_or(0, |links| links.limit as usize);
        let max_pages = step
            .paginate
            .as_ref()
            .map_or(1, |paginate| paginate.max_pages)
            .min(self.limits.max_pages_per_step);
        let resume = step
            .paginate
            .as_ref()
            .and_then(|paginate| paginate.resume.as_ref().zip(paginate.param.as_deref()));
        for input in inputs {
            let cursor_key = format!("{}|{input}", step.id);
            let mut current = Some(input.clone());
            let first_page = step
                .paginate
                .as_ref()
                .and_then(|paginate| paginate.start)
                .unwrap_or(1);
            let mut page_number = first_page;
            if let Some((_, param)) = resume
                && let Some(saved) = self.control.cursor(&cursor_key)
            {
                page_number = saved;
                current = Some(with_param(&input, param, saved));
            }
            let mut pages = 0;
            while let Some(url) = current.take() {
                if self.must_stop() {
                    if resume.is_some() {
                        self.crawl
                            .cursors
                            .insert(cursor_key.clone(), Some(page_number));
                    }
                    self.interrupted = true;
                    return Ok(found);
                }
                if pages >= max_pages {
                    if resume.is_some() {
                        self.crawl
                            .cursors
                            .insert(cursor_key.clone(), Some(page_number));
                    }
                    if !self.collector.source.window {
                        self.crawl.complete = false;
                        self.crawl.note(format!(
                            "{} has more pages than maxPages ({max_pages}); the rest was not read",
                            short(&input)
                        ));
                    }
                    break;
                }
                if !self.visited.insert(url.to_string()) {
                    break;
                }
                if self.budget == 0 {
                    if resume.is_some() {
                        self.crawl
                            .cursors
                            .insert(cursor_key.clone(), Some(page_number));
                    }
                    self.crawl
                        .note("the request budget ended before every page was read".into());
                    self.crawl.complete = false;
                    self.interrupted = true;
                    return Ok(found);
                }
                let complete_before = self.crawl.complete;
                let Some(page) = self.fetch(step, &url).await else {
                    if let Some((resume, _)) = resume
                        && self.block_streak == 0
                    {
                        self.keep_or_end_list(&cursor_key, resume.end_after_errors, page_number);
                        if resume.end_after_errors.is_some() && page_number > first_page {
                            self.crawl.complete = complete_before;
                        }
                    }
                    break;
                };
                if resume.is_some()
                    && self
                        .control
                        .cursor(&format!("{cursor_key}|errors"))
                        .is_some()
                {
                    self.crawl
                        .cursors
                        .insert(format!("{cursor_key}|errors"), None);
                }
                let read = match read::read_page(self.collector, step, &page.url, &page.body) {
                    Ok(read) => read,
                    Err(error) => {
                        self.fail(&url, &error);
                        break;
                    }
                };
                for link in read.links {
                    if found.len() < link_limit
                        && self.host_allowed(&link)
                        && found_set.insert(link.to_string())
                    {
                        found.push(link);
                    }
                }
                if read.confirmed_empty {
                    self.crawl.confirmed_empty += 1;
                } else if step.records.is_some() && read.records.is_empty() && read.skipped == 0 {
                    self.crawl.unconfirmed_empty += 1;
                }
                let had_records = !read.records.is_empty() || read.skipped > 0;
                self.take_records(read.records, read.skipped)?;
                pages += 1;
                current = match step.paginate.as_ref() {
                    None => None,
                    Some(Paginate {
                        param: Some(param),
                        resume: wrap,
                        ..
                    }) if had_records => {
                        page_number += 1;
                        if wrap
                            .as_ref()
                            .is_some_and(|resume| page_number >= resume.wrap_at)
                        {
                            self.crawl.cursors.insert(cursor_key.clone(), None);
                            None
                        } else {
                            Some(with_param(&input, param, page_number))
                        }
                    }
                    Some(Paginate {
                        param: Some(_),
                        resume: wrap,
                        ..
                    }) => {
                        if wrap.is_some() {
                            self.crawl.cursors.insert(cursor_key.clone(), None);
                        }
                        None
                    }
                    Some(_) => match read.next {
                        // The list goes on where this collector may not read, so what it has
                        // not seen is unread, not gone.
                        Some(next) if next.host_str().is_some() && !self.host_allowed(&next) => {
                            self.fail(
                                &next,
                                &Error::Collector(
                                    "the next page is on a host that is not in source.hosts".into(),
                                ),
                            );
                            None
                        }
                        next => next.filter(|next| self.host_allowed(next)),
                    },
                };
            }
        }
        Ok(found)
    }

    /// A resumed list's page could not be read: keep the offset for the next run, and end the list
    /// (start over next time) only when the collector declares it ends in errors and the same page
    /// has failed in that many runs in a row.
    fn keep_or_end_list(&mut self, cursor_key: &str, end_after: Option<u32>, page_number: u32) {
        let errors_key = format!("{cursor_key}|errors");
        let failed_runs = self.control.cursor(&errors_key).unwrap_or(0) + 1;
        if end_after.is_some_and(|limit| failed_runs >= limit) {
            self.crawl.cursors.insert(cursor_key.to_owned(), None);
            self.crawl.cursors.insert(errors_key, None);
        } else {
            self.crawl
                .cursors
                .insert(cursor_key.to_owned(), Some(page_number));
            if end_after.is_some() {
                self.crawl.cursors.insert(errors_key, Some(failed_runs));
            }
        }
    }

    fn take_records(&mut self, records: Vec<Rec>, skipped: u32) -> Result<()> {
        self.crawl.skipped += skipped;
        for record in records {
            if self.keys.insert(record.key.clone(), ()).is_some() {
                self.crawl.duplicates += 1;
            } else {
                self.crawl.records.push(record);
            }
        }
        if self.crawl.records.len() > self.collector.source.max_items as usize {
            return Err(Error::Collector(format!(
                "the crawl found more than {} items; narrow it or raise source.maxItems",
                self.collector.source.max_items
            )));
        }
        Ok(())
    }

    /// Ends the crawl, keeping what was read, when the run was stopped, ran out of time or kept
    /// being turned away.
    fn must_stop(&mut self) -> bool {
        if self.crawl.stopped {
            return true;
        }
        let reason = if self.control.is_cancelled() {
            self.crawl.cancelled = true;
            "the run was stopped"
        } else if self.started.elapsed() >= self.limits.max_run {
            self.crawl.timed_out = true;
            "the run took too long and was cut short"
        } else if self.block_streak >= BLOCK_LIMIT {
            "the site kept turning pages away, so the crawl stopped instead of pressing on"
        } else if self.silence_streak >= SILENCE_LIMIT {
            "the site stopped answering, so the crawl ended instead of waiting on every page"
        } else {
            return false;
        };
        self.crawl.stopped = true;
        self.crawl.complete = false;
        self.crawl.note(reason.into());
        true
    }

    fn fail(&mut self, url: &Url, error: &Error) {
        self.crawl.failed_requests += 1;
        self.crawl.complete = false;
        let message = error.to_string();
        self.crawl.note(format!("{}: {message}", short(url)));
    }

    /// A page a protection or rate limit turned away: skip it, rest a little longer each time in
    /// a row, and let `must_stop` end the crawl if it goes on.
    async fn turned_away(&mut self, url: &Url, found: Block) {
        self.block_streak += 1;
        self.crawl.blocked = Some(found);
        self.fail(url, &Error::Blocked(found));
        if self.block_streak < BLOCK_LIMIT {
            self.runtime.pause(COOLDOWN * self.block_streak).await;
        }
    }

    async fn fetch(&mut self, step: &Step, url: &Url) -> Option<Fetched> {
        self.control.beat();
        if self.crawl.requests > 0 {
            self.runtime
                .pause(Duration::from_millis(u64::from(
                    self.collector.source.delay_ms,
                )))
                .await;
        }
        self.budget -= 1;
        self.crawl.requests += 1;
        (self.on_progress)(Progress {
            requests: self.crawl.requests,
            max_requests: self
                .collector
                .source
                .max_requests
                .min(self.limits.max_requests),
            records: u32::try_from(self.crawl.records.len()).unwrap_or(u32::MAX),
        });
        let fetched = match &step.render {
            Some(render) => self
                .runtime
                .render(url, render.wait_for.as_deref(), render.timeout_ms)
                .await
                .and_then(|page| match block::detect_page(&page.body) {
                    Some(found) => Err(Error::Blocked(found.rendered())),
                    None => Ok(page),
                }),
            None => self.runtime.get(url).await,
        };
        self.control.beat();
        match fetched {
            Ok(page) if self.host_allowed(&page.url) => {
                self.block_streak = 0;
                self.silence_streak = 0;
                Some(page)
            }
            Ok(page) => {
                let error = Error::Collector(format!(
                    "redirected to {}, which is not in source.hosts",
                    page.url.host_str().unwrap_or("another host")
                ));
                self.fail(url, &error);
                None
            }
            Err(Error::Blocked(found)) => {
                let found = if step.render.is_some() {
                    found.rendered()
                } else {
                    found
                };
                self.turned_away(url, found).await;
                None
            }
            Err(error) => {
                if matches!(error, Error::Unreachable(_)) {
                    self.silence_streak += 1;
                } else {
                    self.silence_streak = 0;
                }
                self.fail(url, &error);
                None
            }
        }
    }
}

/// `url` with `?name=value` set, replacing an existing value.
fn with_param(url: &Url, name: &str, value: u32) -> Url {
    let mut out = url.clone();
    let others: Vec<(String, String)> = url
        .query_pairs()
        .filter(|(key, _)| key != name)
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    {
        let mut pairs = out.query_pairs_mut();
        pairs.clear();
        for (key, val) in &others {
            pairs.append_pair(key, val);
        }
        pairs.append_pair(name, &value.to_string());
    }
    out
}

fn short(url: &Url) -> String {
    let path = url.path();
    match url.query() {
        Some(query) => format!("{path}?{query}"),
        None => path.to_owned(),
    }
}
