//! Test runs and previews: a collector the assistant wrote is run against the real site with a small
//! budget, its records go into a throwaway in-memory store, and the shell draws the dashboard from
//! that store with the same renderer it uses for real data. Nothing is saved or scheduled.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use uuid::Uuid;

use super::engine::{self, Control, Crawl, Limits};
use super::schema::Collector;
use super::store::{RunInput, RunStatus, State, Store};
use super::{Runtime, now};
use crate::error::Result;

/// A collector with throwaway test data, kept in memory until accepted or discarded.
pub struct Preview {
    pub collector: Collector,
    pub store: Arc<Store>,
    pub state: State,
}

/// Previews held at once; the oldest goes when a new one arrives over the cap.
const MAX_PREVIEWS: usize = 8;

#[derive(Default)]
struct Held {
    order: VecDeque<Uuid>,
    previews: HashMap<Uuid, Arc<Preview>>,
}

#[derive(Default)]
pub struct Previews(Mutex<Held>);

impl Previews {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn insert(&self, preview: Preview) -> Uuid {
        let id = Uuid::new_v4();
        let mut held = self.held();
        while held.order.len() >= MAX_PREVIEWS {
            if let Some(oldest) = held.order.pop_front() {
                held.previews.remove(&oldest);
            }
        }
        held.order.push_back(id);
        held.previews.insert(id, Arc::new(preview));
        id
    }

    pub fn get(&self, id: Uuid) -> Option<Arc<Preview>> {
        self.held().previews.get(&id).cloned()
    }

    pub fn remove(&self, id: Uuid) -> Option<Arc<Preview>> {
        let mut held = self.held();
        held.order.retain(|held_id| *held_id != id);
        held.previews.remove(&id)
    }
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestRun {
    pub ok: bool,
    pub requests: u32,
    pub records: u32,
    pub skipped: u32,
    pub partial: bool,
    pub notes: Vec<String>,
    pub error: Option<String>,
}

/// Runs the collector with the test budget. The preview exists only when something was read.
pub async fn test_run<R: Runtime>(
    collector: &Collector,
    runtime: &R,
) -> Result<(Option<Preview>, TestRun, Crawl)> {
    let crawl = engine::crawl(collector, runtime, Limits::test(), &Control::new(), &|_| {}).await?;
    let records = u32::try_from(crawl.records.len()).unwrap_or(u32::MAX);
    let failure = if let Some(block) = crawl.blocked.filter(|_| records == 0) {
        Some(block.to_string())
    } else if crawl.unreachable() {
        Some("the site could not be reached".to_owned())
    } else if records == 0 && crawl.genuinely_empty() {
        Some(
            "the page shows its empty marker, so there is nothing to read right now; the fields cannot be tested until it lists items"
                .to_owned(),
        )
    } else if records == 0 {
        Some("no items were read; check the selectors".to_owned())
    } else if crawl.layout_suspect() {
        Some(format!(
            "{} of {} matching elements could not be read",
            crawl.skipped,
            u64::from(crawl.skipped) + u64::from(records)
        ))
    } else {
        None
    };
    let run = TestRun {
        ok: failure.is_none(),
        requests: crawl.requests,
        records,
        skipped: crawl.skipped,
        partial: !crawl.complete,
        notes: crawl.notes.clone(),
        error: failure,
    };
    if records == 0 {
        return Ok((None, run, crawl));
    }
    let store = Arc::new(Store::in_memory()?);
    let at = runtime.now().max(now());
    let interval = collector.schedule.every_minutes;
    store.apply_run(
        collector,
        &crawl.records,
        &RunInput {
            started: at,
            finished: at,
            status: if crawl.complete {
                RunStatus::Ok
            } else {
                RunStatus::Partial
            },
            requests: crawl.requests,
            skipped: crawl.skipped,
            complete: false,
            interval_minutes: interval,
            retention_days: collector.retention.days,
        },
    )?;
    let state = store.state(&collector.id)?;
    let state = State {
        enabled: true,
        ..state
    };
    Ok((
        Some(Preview {
            collector: collector.clone(),
            store,
            state,
        }),
        run,
        crawl,
    ))
}
