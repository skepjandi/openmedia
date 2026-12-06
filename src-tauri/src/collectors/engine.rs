//! Running a collector's crawl: follow the steps, fetch each page politely, read it, and gather the
//! records. Nothing here touches the store; the caller decides what a run's outcome means.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use url::Url;

use super::read::{self, Rec};
use super::schema::{Collector, Paginate, Step};
use super::{Fetched, Runtime};
use crate::error::{Error, Result};

const MAX_NOTES: usize = 20;

/// What a crawl may do beyond what the collector itself allows. The assistant's test runs use
/// `Limits::test()`.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_requests: u32,
    pub max_pages_per_step: u32,
}

impl Limits {
    pub const fn full() -> Self {
        Self {
            max_requests: u32::MAX,
            max_pages_per_step: u32::MAX,
        }
    }

    pub const fn test() -> Self {
        Self {
            max_requests: 12,
            max_pages_per_step: 3,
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
    /// Every requested page answered and the budget was not exhausted.
    pub complete: bool,
    pub notes: Vec<String>,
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
    budget: u32,
    visited: HashSet<String>,
    keys: HashMap<String, ()>,
    crawl: Crawl,
    on_progress: &'a (dyn Fn(Progress) + Sync),
}

pub async fn crawl<R: Runtime>(
    collector: &Collector,
    runtime: &R,
    limits: Limits,
    on_progress: &(dyn Fn(Progress) + Sync),
) -> Result<Crawl> {
    let mut state = State {
        collector,
        runtime,
        limits,
        budget: collector.source.max_requests.min(limits.max_requests),
        visited: HashSet::new(),
        keys: HashMap::new(),
        crawl: Crawl {
            complete: true,
            ..Crawl::default()
        },
        on_progress,
    };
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

    async fn run_step(&mut self, step: &Step, inputs: Vec<Url>) -> Result<Vec<Url>> {
        let mut found: Vec<Url> = Vec::new();
        let mut found_set: HashSet<String> = HashSet::new();
        let link_limit = step.links.as_ref().map_or(0, |links| links.limit as usize);
        let max_pages = step
            .paginate
            .as_ref()
            .map_or(1, |paginate| paginate.max_pages)
            .min(self.limits.max_pages_per_step);
        for input in inputs {
            let mut current = Some(input.clone());
            let mut page_number = step
                .paginate
                .as_ref()
                .and_then(|paginate| paginate.start)
                .unwrap_or(1);
            let mut pages = 0;
            while let Some(url) = current.take() {
                if pages >= max_pages {
                    break;
                }
                if !self.visited.insert(url.to_string()) {
                    break;
                }
                if self.budget == 0 {
                    self.crawl
                        .note("the request budget ended before every page was read".into());
                    self.crawl.complete = false;
                    return Ok(found);
                }
                let Some(page) = self.fetch(step, &url).await else {
                    break;
                };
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
                let had_records = !read.records.is_empty() || read.skipped > 0;
                self.take_records(read.records, read.skipped)?;
                pages += 1;
                current = match step.paginate.as_ref() {
                    None => None,
                    Some(Paginate {
                        param: Some(param), ..
                    }) if had_records => {
                        page_number += 1;
                        Some(with_param(&input, param, page_number))
                    }
                    Some(Paginate { param: Some(_), .. }) => None,
                    Some(_) => read.next.filter(|next| self.host_allowed(next)),
                };
            }
        }
        Ok(found)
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

    fn fail(&mut self, url: &Url, error: &Error) {
        self.crawl.failed_requests += 1;
        self.crawl.complete = false;
        let message = error.to_string();
        let message = message.strip_prefix("collector: ").unwrap_or(&message);
        self.crawl.note(format!("{}: {message}", short(url)));
    }

    async fn fetch(&mut self, step: &Step, url: &Url) -> Option<Fetched> {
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
            Some(render) => {
                self.runtime
                    .render(url, render.wait_for.as_deref(), render.timeout_ms)
                    .await
            }
            None => self.runtime.get(url).await,
        };
        match fetched {
            Ok(page) if self.host_allowed(&page.url) => Some(page),
            Ok(page) => {
                let error = Error::Collector(format!(
                    "redirected to {}, which is not in source.hosts",
                    page.url.host_str().unwrap_or("another host")
                ));
                self.fail(url, &error);
                None
            }
            Err(error) => {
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
