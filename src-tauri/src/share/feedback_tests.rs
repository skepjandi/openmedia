//! The feedback client against the canned server of the share tests.

use super::feedback::{
    FeedbackError, ItemKind, count_download, delete_review, mine, report, reviews, save_review,
    sign_in, totals, vote,
};
use super::tests::{SHARE_ID, Server, created, routes, run, silent};
use super::*;
use crate::secrets::MemoryStore;

const YOUTUBE: &str = "market.official.youtube";
const NANOTEK: &str = "market.official.nanotek-lk";
const TOKEN: &str = "abcdefghijabcdefghijabcdefghijabcdefghijabc";
const REVIEW: &str = "0123456789012345678901";

fn signed_in() -> MemoryStore {
    let store = MemoryStore::default();
    store
        .set(REMEMBERED_SECRET, &format!("ada:{TOKEN}"))
        .unwrap();
    store
}

fn totals_json(kind: &str, id: &str, downloads: u32, likes: u32) -> String {
    format!(
        r#"{{"kind":"{kind}","id":"{id}","downloads":{downloads},"likes":{likes},"dislikes":0,"reviews":0}}"#
    )
}

fn is(result: Result<impl std::fmt::Debug>, wanted: FeedbackError) -> bool {
    matches!(result, Err(Error::Feedback(found)) if found == wanted)
}

#[test]
fn totals_keep_only_items_that_ship_and_are_asked_for_once() {
    let body = format!(
        r#"{{"items":[{},{},{},{{"kind":"theme","id":"x"}}]}}"#,
        totals_json("recipe", YOUTUBE, 7, 2),
        totals_json("collector", NANOTEK, 3, 0),
        totals_json("recipe", "market.gone", 99, 0),
    );
    let server = Server::start(routes(&[("GET /v1/library/stats", 200, body)]));
    let shares = server.shares();
    let items = run(totals(&shares)).unwrap();
    assert_eq!(
        items
            .iter()
            .map(|item| (item.kind, item.downloads))
            .collect::<Vec<_>>(),
        [(ItemKind::Recipe, 7), (ItemKind::Collector, 3)]
    );
    run(totals(&shares)).unwrap();
    assert_eq!(server.hits().len(), 1);
    assert!(!server.hits()[0].contains("x-remember-token"));
}

#[test]
fn a_download_names_only_the_item_and_shows_at_once() {
    let body = format!(r#"{{"items":[{}]}}"#, totals_json("recipe", YOUTUBE, 7, 2));
    let server = Server::start(routes(&[
        ("GET /v1/library/stats", 200, body),
        (
            &format!("POST /v1/library/recipes/{YOUTUBE}/downloads"),
            204,
            String::new(),
        ),
        (
            &format!("POST /v1/library/collectors/{NANOTEK}/downloads"),
            204,
            String::new(),
        ),
    ]));
    let shares = server.shares();
    run(totals(&shares)).unwrap();
    run(count_download(&shares, ItemKind::Recipe, YOUTUBE));
    run(count_download(&shares, ItemKind::Collector, NANOTEK));
    let downloads: Vec<u32> = run(totals(&shares))
        .unwrap()
        .iter()
        .map(|item| item.downloads)
        .collect();
    assert_eq!(downloads, [8, 1]);
    let request = &server.hits()[1];
    assert!(request.ends_with("\r\n\r\n"), "{request}");
    assert!(!request.contains("x-remember-token") && !request.contains("cookie"));
}

#[test]
fn an_item_that_does_not_ship_is_never_sent() {
    let server = silent();
    let shares = server.shares();
    let store = signed_in();
    for id in ["custom.mine", "market.official.youtube/../x", ""] {
        run(count_download(&shares, ItemKind::Recipe, id));
        assert!(is(
            run(vote(&shares, &store, ItemKind::Recipe, id, 1)),
            FeedbackError::Refused
        ));
        assert!(is(
            run(reviews(&shares, ItemKind::Recipe, id, None)),
            FeedbackError::Refused
        ));
    }
    // A recipe's id is not a collector's.
    run(count_download(&shares, ItemKind::Collector, YOUTUBE));
    assert!(is(
        run(report(&shares, &store, "../stats")),
        FeedbackError::Refused
    ));
    assert!(server.hits().is_empty());
}

#[test]
fn votes_and_reviews_go_out_as_the_signed_in_account() {
    let answer = totals_json("recipe", YOUTUBE, 1, 1);
    let item = format!("/v1/library/recipes/{YOUTUBE}");
    let server = Server::start(routes(&[
        (&format!("PUT {item}/vote"), 200, answer.clone()),
        (&format!("PUT {item}/review"), 200, answer.clone()),
        (&format!("DELETE {item}/review"), 200, answer),
        (
            &format!("POST /v1/library/reviews/{REVIEW}/report"),
            204,
            String::new(),
        ),
    ]));
    let (shares, store) = (server.shares(), signed_in());
    let kind = ItemKind::Recipe;
    assert_eq!(
        run(vote(&shares, &store, kind, YOUTUBE, -1)).unwrap().likes,
        1
    );
    run(save_review(
        &shares,
        &store,
        kind,
        YOUTUBE,
        "Works \"well\"",
    ))
    .unwrap();
    run(delete_review(&shares, &store, kind, YOUTUBE)).unwrap();
    run(report(&shares, &store, REVIEW)).unwrap();
    let hits = server.hits();
    assert_eq!(hits.len(), 4);
    assert!(
        hits.iter()
            .all(|hit| hit.contains(&format!("x-remember-token: {TOKEN}")))
    );
    assert!(hits[0].ends_with(r#"{"value":-1}"#));
    assert!(hits[1].ends_with(r#"{"text":"Works \"well\""}"#));
}

#[test]
fn nothing_is_sent_without_a_sign_in_and_an_expired_one_is_forgotten() {
    let server = Server::start(routes(&[
        ("GET /v1/library/mine", 401, "{}".into()),
        (
            &format!("PUT /v1/library/recipes/{YOUTUBE}/vote"),
            401,
            "{}".into(),
        ),
    ]));
    let shares = server.shares();
    let nobody = MemoryStore::default();
    assert!(is(
        run(vote(&shares, &nobody, ItemKind::Recipe, YOUTUBE, 1)),
        FeedbackError::SignIn
    ));
    assert_eq!(run(mine(&shares, &nobody)).unwrap(), None);
    assert!(server.hits().is_empty());

    let expired = signed_in();
    assert!(is(
        run(vote(&shares, &expired, ItemKind::Recipe, YOUTUBE, 1)),
        FeedbackError::SignIn
    ));
    assert_eq!(account(&expired), None);
    let expired = signed_in();
    assert_eq!(run(mine(&shares, &expired)).unwrap(), None);
    assert_eq!(account(&expired), None);
}

#[test]
fn what_the_service_says_is_checked_before_it_is_shown() {
    let review = |id: &str, login: &str, text: &str| serde_json::json!({ "id": id, "login": login, "text": text, "createdAt": 5, "vote": 1 });
    let page = serde_json::json!({
        "reviews": [
            review(REVIEW, "ada", "Works well"),
            review("short", "ada", "bad id"),
            review(REVIEW, "a<b>", "bad login"),
            review(REVIEW, "ada", "turned \u{202e} around"),
            review(REVIEW, "ada", &"x".repeat(501)),
            { "id": 1 },
        ],
        "next": "javascript:1",
    });
    let mine_json = serde_json::json!({
        "login": "ada",
        "votes": [
            { "kind": "recipe", "id": YOUTUBE, "value": 1 },
            { "kind": "recipe", "id": YOUTUBE, "value": 9 },
        ],
        "reviews": [{ "kind": "recipe", "id": YOUTUBE, "text": "Mine", "hidden": true }],
    });
    let path = format!("/v1/library/recipes/{YOUTUBE}/reviews");
    let server = Server::start(routes(&[
        (&format!("GET {path}"), 200, page.to_string()),
        (
            &format!("GET {path}?before=12.{REVIEW}"),
            200,
            r#"{"reviews":[],"next":null}"#.into(),
        ),
        ("GET /v1/library/mine", 200, mine_json.to_string()),
    ]));
    let shares = server.shares();
    let first = run(reviews(&shares, ItemKind::Recipe, YOUTUBE, None)).unwrap();
    assert_eq!(first.reviews.len(), 1);
    assert_eq!(first.reviews[0].text, "Works well");
    assert_eq!(first.next, None);
    let cursor = format!("12.{REVIEW}");
    run(reviews(&shares, ItemKind::Recipe, YOUTUBE, Some(&cursor))).unwrap();
    assert!(is(
        run(reviews(&shares, ItemKind::Recipe, YOUTUBE, Some("1&x=2"))),
        FeedbackError::Refused
    ));
    let own = run(mine(&shares, &signed_in())).unwrap().unwrap();
    assert_eq!((own.votes.len(), own.reviews[0].hidden), (1, true));
}

#[test]
fn every_refusal_has_its_own_code() {
    for (status, wanted) in [
        (400, FeedbackError::Refused),
        (403, FeedbackError::Blocked),
        (404, FeedbackError::Unavailable),
        (429, FeedbackError::Busy),
        (500, FeedbackError::Unavailable),
    ] {
        let path = format!("PUT /v1/library/recipes/{YOUTUBE}/vote");
        let server = Server::start(routes(&[(&path, status, "{\"error\":\"secret\"}".into())]));
        let result = run(vote(
            &server.shares(),
            &signed_in(),
            ItemKind::Recipe,
            YOUTUBE,
            1,
        ));
        assert!(is(result, wanted), "{status}");
    }
    let gone = Shares::new(Some(Worker::new("http://127.0.0.1:1").unwrap()));
    assert!(is(run(totals(&gone)), FeedbackError::Offline));
    assert!(is(
        run(totals(&Shares::new(None))),
        FeedbackError::Unavailable
    ));
    assert_eq!(
        serde_json::to_string(&Error::from(FeedbackError::SignIn)).unwrap(),
        r#""feedback-sign-in""#
    );
}

#[test]
fn signing_in_opens_the_browser_and_sends_no_document() {
    let server = Server::start_with(|port| routes(&[("POST /v1/signins", 201, created(port))]));
    let shares = server.shares();
    let mut opened = Vec::new();
    let id = run(sign_in(&shares, |url| {
        opened.push(url.to_owned());
        Ok(())
    }))
    .unwrap();
    assert_eq!(id, SHARE_ID);
    assert_eq!(
        opened,
        [format!("{}/v1/shares/{SHARE_ID}/login", server.url())]
    );
    assert!(server.hits()[0].ends_with("\r\n\r\n"));
}
