//! Audits of what the official recipes' fixtures prove. They look at the fixtures and at what the
//! page runtime is handed, never at a live site: a fixture shows that a rule reaches the structure
//! it was written for, not that today's site still serves it (`docs/wiki/recipe-library.md`,
//! "Keeping recipes fresh").

use std::{fs, path::Path};

use scraper::{Html, Selector};
use serde_json::{Value, json};
use url::Url;

use super::schema::Rule;
use super::*;

const OFFICIAL_PREFIX: &str = "market.official.";
const YOUTUBE: &str = "market.official.youtube";

/// How many hide and css rules of each official recipe only a fixture that says it is synthetic,
/// hand-written or a reconstruction reaches. Such a fixture shows a selector is well-formed and
/// leaves protected content alone; it does not show the site serves the element. Lower a number
/// when a captured fixture takes rules over; a recipe not listed here must have none. A `-reveal`
/// rule copies its blur rule's target, so the blur rules a reconstruction reaches set its count.
const ONLY_RECONSTRUCTED: &[(&str, usize)] = &[
    ("apple-music", 20),
    ("discord", 9),
    ("facebook", 11),
    ("gmail", 1),
    ("google-chat", 1),
    ("google-meet", 1),
    ("instagram", 1),
    ("linkedin", 7),
    ("miruro", 35),
    ("movy", 32),
    ("netflix", 13),
    ("outlook-web", 1),
    ("slack", 1),
    ("spotify", 13),
    ("teams", 1),
    ("telegram", 2),
    ("twitch", 8),
    ("twitter", 17),
    ("whatsapp", 9),
    ("youtube-music", 22),
    ("youtube", 16),
];

fn fixtures_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../recipes/fixtures")
}

fn site_of(recipe: &Recipe) -> &str {
    recipe.id.strip_prefix(OFFICIAL_PREFIX).unwrap()
}

fn fixtures_of(recipe: &Recipe) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = fs::read_dir(fixtures_root().join(site_of(recipe)))
        .unwrap_or_else(|_| panic!("recipe {} has no fixtures", recipe.id))
        .map(|entry| {
            let path = entry.unwrap().path();
            (
                path.file_name().unwrap().to_string_lossy().into_owned(),
                fs::read_to_string(&path).unwrap(),
            )
        })
        .collect();
    found.sort();
    found
}

/// A fixture states its own provenance in its header comment or title.
fn says_it_is_reconstructed(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    ["synthetic", "hand-written", "reconstruction"]
        .iter()
        .any(|word| lower.contains(word))
}

fn fixture_url(page: &Html) -> Option<Url> {
    let meta = Selector::parse("meta[name=\"openmedia-fixture-url\"]").unwrap();
    Url::parse(page.select(&meta).next()?.value().attr("content")?).ok()
}

#[test]
fn rules_reached_only_by_reconstructed_fixtures_do_not_grow() {
    let mut over = Vec::new();
    for recipe in official_recipes() {
        let (reconstructed, captured): (Vec<_>, Vec<_>) = if recipe.rules.is_empty() {
            continue;
        } else {
            fixtures_of(&recipe)
                .into_iter()
                .map(|(_, text)| (says_it_is_reconstructed(&text), Html::parse_document(&text)))
                .partition(|(flag, _)| *flag)
        };
        let only = recipe
            .rules
            .iter()
            .filter_map(|rule| match rule {
                Rule::Hide { target, .. } | Rule::Css { target, .. } => {
                    Some(Selector::parse(&target.css).unwrap())
                }
                _ => None,
            })
            .filter(|selector| {
                let reaches = |(_, page): &(bool, Html)| page.select(selector).next().is_some();
                !captured.iter().any(reaches) && reconstructed.iter().any(reaches)
            })
            .count();
        let allowed = ONLY_RECONSTRUCTED
            .iter()
            .find(|(site, _)| *site == site_of(&recipe))
            .map_or(0, |(_, count)| *count);
        if only > allowed {
            over.push(format!(
                "{}: {only} rules only a reconstructed fixture reaches, {allowed} allowed",
                recipe.id
            ));
        }
    }
    assert!(
        over.is_empty(),
        "add a captured, scrubbed fixture for the new rules, or say why not here:\n{}",
        over.join("\n")
    );
}

/// An empty page is only a fixture when it stands for an address (a rule that acts on the URL).
#[test]
fn a_fixture_with_an_empty_body_declares_an_address_the_recipe_covers() {
    let body = Selector::parse("body").unwrap();
    for recipe in official_recipes() {
        if recipe.rules.is_empty() {
            continue;
        }
        for (name, text) in fixtures_of(&recipe) {
            let page = Html::parse_document(&text);
            let empty = page.select(&body).next().is_some_and(|body| {
                body.children()
                    .all(|node| node.value().as_element().is_none())
            });
            if !empty {
                continue;
            }
            let url = fixture_url(&page);
            assert!(
                url.as_ref().is_some_and(|url| recipe.covers(url)),
                "{}: {name} has an empty body and no openmedia-fixture-url the recipe covers",
                recipe.id
            );
        }
    }
}

#[test]
fn youtube_block_list_selectors_reach_only_synthetic_feed_items() {
    let recipe_text = include_str!("../../../recipes/official/youtube.json");
    Recipe::parse(recipe_text).unwrap();
    let rule = serde_json::from_str::<Value>(recipe_text).unwrap()["rules"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(rule["id"], "blocked-channels");
    let item_selector = Selector::parse(rule["item"]["css"].as_str().unwrap()).unwrap();
    let key_selector = Selector::parse(rule["key"]["css"].as_str().unwrap()).unwrap();
    let key_attr = rule["key"]["attr"].as_str().unwrap();
    let fixture = fixtures_root()
        .join("youtube")
        .join("block-list-synthetic.html");
    let text = fs::read_to_string(fixture).unwrap();
    assert!(says_it_is_reconstructed(&text));
    let page = Html::parse_document(&text);
    let items: Vec<_> = page.select(&item_selector).collect();
    assert_eq!(items.len(), 3);
    assert!(
        items
            .iter()
            .all(|item| item.select(&key_selector).next().is_some())
    );
    assert_eq!(
        items[0]
            .select(&key_selector)
            .next()
            .unwrap()
            .value()
            .attr(key_attr),
        Some("/@synthetic_creator")
    );
}

fn choices(options: &[&str]) -> OptionChoices {
    let saved = options
        .iter()
        .map(|option| ((*option).to_owned(), OptionValue::Toggle(true)))
        .collect();
    OptionChoices::from([(YOUTUBE.to_owned(), saved)])
}

/// The `prunes` and `crowds` the page script hands the runtimes for the official YouTube recipe.
fn youtube_page_rules(options: &[&str]) -> (Value, Value, String) {
    let youtube = official_recipes()
        .into_iter()
        .find(|recipe| recipe.id == YOUTUBE)
        .unwrap();
    let script = page_script(&[youtube], &choices(options)).unwrap();
    let start = script.find("const recipes = ").unwrap() + "const recipes = ".len();
    let json = &script[start..start + script[start..].find(";\n").unwrap()];
    let recipes: Vec<Value> = serde_json::from_str(json).unwrap();
    let gather = |key: &str| {
        Value::Array(
            recipes
                .iter()
                .flat_map(|recipe| recipe[key].as_array().cloned().unwrap_or_default())
                .collect(),
        )
    };
    (gather("prunes"), gather("crowds"), script)
}

/// `recipes/fixtures-compiled/youtube.json` is what the runtime tests in `src/shared` feed the
/// prune and crowd runtimes. This pins it to what Rust really compiles from the official recipe,
/// so a change on either side of the page boundary fails a test. Regenerate it with
/// `OPENMEDIA_BLESS_FIXTURES=1 cargo test official_youtube_rules_reach_the_page_as_the_runtime_tests_expect`.
#[test]
fn official_youtube_rules_reach_the_page_as_the_runtime_tests_expect() {
    let (prunes, crowds, _) = youtube_page_rules(&["shorts", "sponsorblock", "dislike-count"]);
    let path = fixtures_root().join("../fixtures-compiled/youtube.json");
    if std::env::var_os("OPENMEDIA_BLESS_FIXTURES").is_some() {
        let note = "What the page script hands the prune and crowd runtimes for the official YouTube recipe with shorts, sponsorblock and dislike-count on. Checked against the Rust compiler by recipes::fixture_audit; read by the runtime tests in src/shared.";
        let text = serde_json::to_string_pretty(
            &json!({ "note": note, "prunes": prunes, "crowds": crowds }),
        )
        .unwrap();
        fs::write(&path, format!("{text}\n")).unwrap();
    }
    let saved: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(saved["prunes"], prunes, "prune rules drifted");
    assert_eq!(saved["crowds"], crowds, "crowd rules drifted");
}

#[test]
fn official_youtube_prune_and_crowd_rules_leave_the_page_when_their_option_is_off() {
    let (prunes, crowds, script) = youtube_page_rules(&[]);
    assert_eq!(prunes, json!([]));
    assert_eq!(crowds, json!([]));
    assert!(script.contains("const pruneRuntime = null;"));
    assert!(script.contains("const crowdRuntime = null;"));

    let (prunes, crowds, script) = youtube_page_rules(&["shorts"]);
    assert_eq!(prunes.as_array().unwrap().len(), 2);
    assert_eq!(crowds, json!([]));
    assert!(!script.contains("const pruneRuntime = null;"));
    assert!(script.contains("const crowdRuntime = null;"));

    for (option, kind) in [
        ("sponsorblock", "sponsorBlock"),
        ("dislike-count", "dislikeCount"),
    ] {
        let (prunes, crowds, script) = youtube_page_rules(&[option]);
        assert_eq!(prunes, json!([]), "{option}");
        let kinds: Vec<_> = crowds
            .as_array()
            .unwrap()
            .iter()
            .map(|crowd| crowd["kind"].as_str().unwrap())
            .collect();
        assert_eq!(kinds, [kind], "{option}");
        assert!(script.contains("const pruneRuntime = null;"), "{option}");
        assert!(!script.contains("const crowdRuntime = null;"), "{option}");
    }
}
