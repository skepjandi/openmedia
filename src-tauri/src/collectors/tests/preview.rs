use super::{Fake, block_on, listing, minimal_json};
use crate::collectors::dashboard::{Ctx, PanelResult, page};
use crate::collectors::preview::{Preview, Previews, test_run};
use crate::collectors::schema::Collector;

const LIST: &str = "https://shop.example.com/list";

#[test]
fn a_test_run_reads_a_few_pages_and_builds_a_throwaway_dashboard() {
    let collector = Collector::parse(&minimal_json("local.price-board")).unwrap();
    let fake = Fake::at(1_800_000_000);
    fake.set(
        LIST,
        &listing(&[("1", "Mouse", "1,400"), ("2", "Pad", "500")], None),
    );
    let (preview, run, crawl) = block_on(test_run(&collector, &fake)).unwrap();
    assert!(run.ok, "{run:?}");
    assert_eq!((run.records, run.requests, run.partial), (2, 1, false));
    assert_eq!(crawl.records.len(), 2);
    let preview = preview.unwrap();
    let ctx = Ctx {
        store: &preview.store,
        collector: &preview.collector,
        state: &preview.state,
        now: 1_800_000_060,
    };
    let overview = page(&ctx, None).unwrap();
    let PanelResult::Stat { value, .. } = &overview.panels[0].result else {
        panic!("stat")
    };
    assert_eq!(value.as_deref(), Some("2"));
}

#[test]
fn a_test_run_that_reads_nothing_explains_why_and_keeps_no_preview() {
    let collector = Collector::parse(&minimal_json("local.price-board")).unwrap();
    let fake = Fake::at(1_800_000_000);
    let (preview, run, _) = block_on(test_run(&collector, &fake)).unwrap();
    assert!(preview.is_none());
    assert!(!run.ok);
    assert_eq!(run.error.as_deref(), Some("the site could not be reached"));
    fake.set(LIST, "<p>nothing here</p>");
    let (_, run, _) = block_on(test_run(&collector, &fake)).unwrap();
    assert!(run.error.unwrap().contains("check the selectors"));
}

#[test]
fn only_the_newest_previews_are_kept() {
    let collector = Collector::parse(&minimal_json("local.price-board")).unwrap();
    let fake = Fake::at(1_800_000_000);
    fake.set(LIST, &listing(&[("1", "Mouse", "10")], None));
    let previews = Previews::default();
    let mut ids = Vec::new();
    for _ in 0..10 {
        let (preview, ..) = block_on(test_run(&collector, &fake)).unwrap();
        let Preview {
            collector,
            store,
            state,
        } = preview.unwrap();
        ids.push(previews.insert(Preview {
            collector,
            store,
            state,
        }));
    }
    assert!(previews.get(ids[0]).is_none());
    assert!(previews.get(ids[1]).is_none());
    assert!(previews.get(ids[2]).is_some());
    assert!(previews.remove(ids[9]).is_some());
    assert!(previews.get(ids[9]).is_none());
}
