use std::time::Duration;

use url::Url;

use super::{Fake, block_on, json_with, listing, minimal_json};
use crate::collectors::background::BackgroundRuntime;
use crate::collectors::schema::Collector;
use crate::collectors::{Collectors, Fetched, Runtime, Store};
use crate::error::Error;

const LIST: &str = "https://shop.example.com/list";
const NOW: i64 = 1_800_000_000;

fn collectors() -> Collectors {
    Collectors::with(Store::in_memory().unwrap())
}

fn enabled(collectors: &Collectors, json: &str) -> String {
    let collector = Collector::parse(json).unwrap();
    let id = collector.id.clone();
    collectors.save_local(&collector, true).unwrap();
    collectors.set_enabled(&id, true, true, NOW).unwrap();
    id
}

fn rendered(id: &str) -> String {
    json_with(|value| {
        value["id"] = id.into();
        value["source"]["steps"][0]["render"] =
            serde_json::json!({ "waitFor": "li.item", "timeoutMs": 10000 });
    })
}

/// A runtime that behaves like the foreground one for reads and refuses rendered ones, as the
/// background runtime does, but answers from a table so no test touches the network.
struct Background(Fake);

impl Runtime for Background {
    fn get(&self, url: &Url) -> impl Future<Output = crate::error::Result<Fetched>> + Send {
        self.0.get(url)
    }
    async fn render(
        &self,
        _url: &Url,
        _wait_for: Option<&str>,
        _timeout_ms: u32,
    ) -> crate::error::Result<Fetched> {
        Err(Error::ForegroundOnly)
    }
    async fn pause(&self, _delay: Duration) {}
    fn now(&self) -> i64 {
        self.0.now()
    }
}

fn shop() -> Background {
    let fake = Fake::at(NOW);
    fake.set(LIST, &listing(&[("1", "Mouse", "10")], None));
    Background(fake)
}

#[test]
fn a_collector_that_reads_rendered_pages_waits_for_the_app_and_does_not_fail() {
    let collectors = collectors();
    let plain = enabled(&collectors, &minimal_json("local.plain"));
    let needs_app = enabled(&collectors, &rendered("local.needs-app"));
    let runtime = shop();
    let run =
        block_on(collectors.run_due_background(&runtime, true, Duration::from_secs(60))).unwrap();
    assert_eq!(run.ran, [plain]);
    assert_eq!(run.skipped, std::slice::from_ref(&needs_app));
    let state = collectors.store().state(&needs_app).unwrap();
    assert_eq!(state.failures, 0, "a skip is not a failed run");
    assert_eq!(state.last_run, None);
    assert!(!state.paused);
    assert_eq!(runtime.0.requests(), 1, "only the plain collector read");
}

#[test]
fn no_time_left_means_nothing_runs_and_everything_stays_due() {
    let collectors = collectors();
    let id = enabled(&collectors, &minimal_json("local.plain"));
    let runtime = shop();
    let run = block_on(collectors.run_due_background(&runtime, true, Duration::ZERO)).unwrap();
    assert!(run.ran.is_empty());
    assert_eq!(runtime.0.requests(), 0);
    assert_eq!(collectors.store().due(NOW).unwrap(), [id]);
}

#[test]
fn the_background_runtime_never_reads_a_sink_credential_or_delivers_to_a_sink() {
    let runtime = BackgroundRuntime;
    let id = uuid::Uuid::new_v4();
    assert!(block_on(runtime.sink_secret(id)).is_err());
    let url = Url::parse("https://shop.example.com/").unwrap();
    assert!(matches!(
        block_on(runtime.render(&url, None, 1_000)),
        Err(Error::ForegroundOnly)
    ));
}

fn every(json: &str, minutes: u32) -> String {
    let mut value: serde_json::Value = serde_json::from_str(json).unwrap();
    value["schedule"]["everyMinutes"] = minutes.into();
    value.to_string()
}

#[test]
fn background_refresh_is_off_until_the_user_opts_in() {
    let collectors = collectors();
    enabled(&collectors, &minimal_json("local.plain"));
    assert!(!collectors.background_enabled().unwrap());
    assert_eq!(collectors.background_period(true).unwrap(), None);
    collectors.set_background_enabled(true).unwrap();
    assert!(collectors.background_enabled().unwrap());
    collectors.set_background_enabled(false).unwrap();
    assert_eq!(collectors.background_period(true).unwrap(), None);
}

#[test]
fn the_period_is_the_shortest_interval_of_what_can_run_and_never_below_the_os_floor() {
    let floor = collectors();
    let collectors = collectors();
    collectors.set_background_enabled(true).unwrap();
    assert_eq!(collectors.background_period(true).unwrap(), None);
    enabled(&collectors, &every(&minimal_json("local.hourly"), 120));
    assert_eq!(collectors.background_period(true).unwrap(), Some(120));
    enabled(&collectors, &every(&minimal_json("local.often"), 30));
    assert_eq!(collectors.background_period(true).unwrap(), Some(30));
    floor.set_background_enabled(true).unwrap();
    let fastest = every(&minimal_json("local.fast"), 15);
    enabled(&floor, &fastest);
    assert_eq!(
        floor.background_period(true).unwrap(),
        Some(crate::collectors::BACKGROUND_MIN_PERIOD_MINUTES)
    );
}

#[test]
fn rendered_opted_out_and_switched_off_collectors_do_not_set_the_period() {
    let collectors = collectors();
    collectors.set_background_enabled(true).unwrap();
    enabled(&collectors, &every(&rendered("local.rendered"), 30));
    assert_eq!(collectors.background_period(true).unwrap(), None);
    let kept = enabled(&collectors, &every(&minimal_json("local.kept"), 90));
    assert_eq!(collectors.background_period(true).unwrap(), Some(90));
    collectors.set_background_off(&kept, true).unwrap();
    assert!(collectors.background_off(&kept).unwrap());
    assert_eq!(collectors.background_period(true).unwrap(), None);
    collectors.set_background_off(&kept, false).unwrap();
    collectors.set_enabled(&kept, false, true, NOW).unwrap();
    assert_eq!(collectors.background_period(true).unwrap(), None);
}

#[test]
fn a_collector_the_user_kept_out_is_left_alone_not_even_listed_as_skipped() {
    let collectors = collectors();
    let id = enabled(&collectors, &minimal_json("local.plain"));
    collectors.set_background_off(&id, true).unwrap();
    let runtime = shop();
    let run =
        block_on(collectors.run_due_background(&runtime, true, Duration::from_secs(60))).unwrap();
    assert!(run.ran.is_empty() && run.skipped.is_empty());
    assert_eq!(runtime.0.requests(), 0);
}
