//! The element picker: the reader taps an element on the page and gets a `hide` rule for it,
//! with no assistant and no key.
//!
//! Nothing runs until the reader asks. The scripts go through the plugin's Rust-only `evaluate`,
//! so the page is handed no channel, command or capability: Rust reads the choice back the same
//! way. What the page reports is hostile data. [`parse_page_state`] bounds it, [`vet`] puts the
//! selector through the recipe validator, and the number of matches is counted by Rust on the
//! page; the rule that is saved is built here from a selector Rust itself vetted, never taken
//! from the shell's message.

use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use serde_json::Value;
use url::Url;

use crate::ai::agent::Page;
use crate::ai::patch::{self, Patch, PatchRule};
use crate::ai::snapshot;
use crate::error::{Error, Result};
use crate::library::{BlockedAccount, MAX_BLOCK_KEY_CHARS, MAX_BLOCK_LABEL_CHARS};
use crate::recipes::{
    OptionGroup, Origin, Recipe, Recipes, is_selector_list, targets_page_root, validate_selector,
};

/// Draws the picking layer. Replaces one that is already up.
pub const START_SCRIPT: &str = include_str!("picker.js");

const SLOT: &str = "window[Symbol.for('openmedia.picker')]";

/// What the layer holds now: its status and the candidate.
pub const READ_SCRIPT: &str =
    "(function(){var s=window[Symbol.for('openmedia.picker')];return s&&s.read?s.read():null})()";

/// Moves the choice to the element around it.
pub const WIDEN_SCRIPT: &str = "(function(){var s=window[Symbol.for('openmedia.picker')];if(!s||!s.read)return null;s.widen();return s.read()})()";

/// Moves the choice to the element inside it that was tapped.
pub const NARROW_SCRIPT: &str = "(function(){var s=window[Symbol.for('openmedia.picker')];if(!s||!s.read)return null;s.narrow();return s.read()})()";

/// Takes the layer down and forgets the candidate.
pub const CANCEL_SCRIPT: &str =
    "(function(){var s=window[Symbol.for('openmedia.picker')];if(s&&s.stop)s.stop();return 1})()";

/// A selector that finds more elements than this is allowed, with a warning in the preview.
const BROAD_MATCHES: i64 = 30;
const MAX_CANDIDATE_CHARS: usize = 300;
const MAX_EXCERPT_CHARS: usize = 80;
const MAX_TAG_CHARS: usize = 32;
const MAX_LABEL_EXCERPT_CHARS: usize = 36;
const MAX_DESCRIPTION_SELECTOR_CHARS: usize = 100;
const MAX_ID_CHARS: usize = 120;

fn preview_toggle_script(on: bool) -> String {
    format!("(function(){{var s={SLOT};if(s&&s.preview)s.preview({on});return 1}})()")
}

/// What the page reported, after bounding. The selector is still unvetted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageState {
    /// No layer on the page: never started, or the page navigated away.
    Idle,
    Waiting,
    Cancelled,
    Selected(PageChoice),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageChoice {
    pub selector: Option<String>,
    pub tag: String,
    pub excerpt: String,
    pub can_widen: bool,
    pub can_narrow: bool,
    pub account: Option<PickedAccount>,
}

/// The account an item on the page belongs to, as a `blockList` rule reads it: the recipe and
/// rule that read it, the key, a label for the reader, and how many items on the page share it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PickedAccount {
    pub recipe_id: String,
    pub rule_id: String,
    pub key: String,
    pub label: String,
    pub matches: i64,
}

fn clean_text(text: &str, limit: usize) -> String {
    let words: Vec<String> = text
        .split_whitespace()
        .map(|word| word.chars().filter(|c| !c.is_control()).collect::<String>())
        .filter(|word| !word.is_empty())
        .collect();
    words.join(" ").chars().take(limit).collect()
}

/// The account the page reported, bounded. Anything malformed means no account.
fn clean_account(account: &Value) -> Option<PickedAccount> {
    let text = |key: &str| account.get(key).and_then(Value::as_str);
    let id = |value: Option<&str>| {
        value
            .filter(|id| !id.is_empty() && id.chars().count() <= MAX_ID_CHARS)
            .map(str::to_owned)
    };
    let key = text("key")
        .filter(|key| {
            !key.is_empty()
                && key.chars().count() <= MAX_BLOCK_KEY_CHARS
                && !key.chars().any(char::is_control)
        })
        .map(str::to_owned)?;
    let label = clean_text(text("label").unwrap_or_default(), MAX_BLOCK_LABEL_CHARS);
    Some(PickedAccount {
        recipe_id: id(text("recipe"))?,
        rule_id: id(text("rule"))?,
        label: if label.is_empty() { key.clone() } else { label },
        key,
        matches: account
            .get("matches")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .max(0),
    })
}

fn clean_tag(tag: &str) -> String {
    let valid = !tag.is_empty()
        && tag.chars().count() <= MAX_TAG_CHARS
        && tag
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if valid { tag } else { "element" }.to_owned()
}

/// Reads the JSON the page answered with. Anything unexpected is [`PageState::Idle`].
pub fn parse_page_state(json: &str) -> PageState {
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(json) else {
        return PageState::Idle;
    };
    let text = |key: &str| map.get(key).and_then(Value::as_str);
    let flag = |key: &str| map.get(key).and_then(Value::as_bool).unwrap_or(false);
    match text("status") {
        Some("waiting") => PageState::Waiting,
        Some("cancelled") => PageState::Cancelled,
        Some("selected") => PageState::Selected(PageChoice {
            selector: text("selector")
                .filter(|selector| selector.chars().count() <= MAX_CANDIDATE_CHARS)
                .map(str::to_owned),
            tag: clean_tag(text("tag").unwrap_or_default()),
            excerpt: clean_text(text("text").unwrap_or_default(), MAX_EXCERPT_CHARS),
            can_widen: flag("canWiden"),
            can_narrow: flag("canNarrow"),
            account: map.get("account").and_then(clean_account),
        }),
        _ => PageState::Idle,
    }
}

/// Why a candidate cannot become a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Unusable {
    /// The page offered no selector made of stable parts.
    NoStableSelector,
    /// It is not a selector a recipe may hold.
    Invalid,
    /// It would hide the page itself or a whole kind of element.
    TooBroad,
    /// It finds nothing on the page.
    NotOnPage,
}

/// The candidate as a recipe would hold it, or why not. A rule that hides the page root, a comma
/// list, or a bare tag name is refused: a tap on a page must never become "hide everything".
pub fn vet(candidate: Option<&str>) -> std::result::Result<String, Unusable> {
    let selector = candidate
        .map(str::trim)
        .filter(|selector| !selector.is_empty())
        .ok_or(Unusable::NoStableSelector)?;
    validate_selector(selector).map_err(|_| Unusable::Invalid)?;
    if is_selector_list(selector) {
        return Err(Unusable::Invalid);
    }
    let anchored = selector.contains(['#', '.', '[', ':']);
    if targets_page_root(selector) || !anchored {
        return Err(Unusable::TooBroad);
    }
    Ok(selector.to_owned())
}

/// What the shell is shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum Reading {
    Idle,
    Waiting,
    Cancelled,
    #[serde(rename_all = "camelCase")]
    Selected {
        selector: String,
        tag: String,
        excerpt: String,
        matches: i64,
        broad: bool,
        can_widen: bool,
        can_narrow: bool,
        account: Option<PickedAccount>,
    },
    #[serde(rename_all = "camelCase")]
    Unusable {
        reason: Unusable,
        tag: String,
        excerpt: String,
        can_widen: bool,
        can_narrow: bool,
        account: Option<PickedAccount>,
    },
}

/// A choice Rust vetted and counted.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Chosen {
    selector: String,
    tag: String,
    excerpt: String,
}

/// The page a pick was started on.
#[derive(Debug, Clone)]
struct Started {
    session: String,
    url: String,
    domain: String,
}

/// What undoing the last rule restores: the user's recipe before it, or nothing when the rule
/// created it.
#[derive(Debug, Clone)]
struct Undo {
    recipe_id: String,
    previous: Option<Recipe>,
}

#[derive(Default)]
struct State {
    started: Option<Started>,
    chosen: Option<Chosen>,
    /// The account the page reported for the element, whether or not its selector is usable.
    account: Option<PickedAccount>,
    previewing: bool,
    undo: Option<Undo>,
}

/// The pick in progress, and the last rule it added.
#[derive(Default)]
pub struct Picker(Mutex<State>);

/// The page in front a pick runs on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub session: String,
    pub url: String,
    pub domain: String,
}

/// What was saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Added {
    pub recipe_id: String,
    pub option_id: String,
    pub label: String,
}

impl Picker {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Starts a pick on `target`, forgetting an earlier one (and its undo).
    pub fn begin(&self, target: Target) {
        *self.state() = State {
            started: Some(Started {
                session: target.session,
                url: target.url,
                domain: target.domain,
            }),
            ..State::default()
        };
    }

    /// The session a pick is running on.
    pub fn session(&self) -> Result<String> {
        self.state()
            .started
            .as_ref()
            .map(|started| started.session.clone())
            .ok_or_else(no_pick)
    }

    /// Ends the pick. The page's layer and preview are the caller's to take down.
    pub fn finish(&self) {
        *self.state() = State::default();
    }

    /// Turns what the page said into what the shell sees, counting the matches on the page and
    /// ending a preview that no longer belongs to the choice.
    pub fn settle(&self, page: &impl Page, state: PageState) -> Result<Reading> {
        let PageState::Selected(choice) = state else {
            self.drop_choice(page, None);
            return Ok(match state {
                PageState::Waiting => Reading::Waiting,
                PageState::Cancelled => Reading::Cancelled,
                _ => Reading::Idle,
            });
        };
        let PageChoice {
            selector,
            tag,
            excerpt,
            can_widen,
            can_narrow,
            account,
        } = choice;
        let unusable = |reason, account: Option<PickedAccount>| Reading::Unusable {
            reason,
            tag: tag.clone(),
            excerpt: excerpt.clone(),
            can_widen,
            can_narrow,
            account,
        };
        let selector = match vet(selector.as_deref()) {
            Ok(selector) => selector,
            Err(reason) => {
                self.drop_choice(page, account.clone());
                return Ok(unusable(reason, account));
            }
        };
        let matches = count_matches(page, &selector)?;
        if matches == 0 {
            self.drop_choice(page, account.clone());
            return Ok(unusable(Unusable::NotOnPage, account));
        }
        let chosen = Chosen {
            selector: selector.clone(),
            tag: tag.clone(),
            excerpt: excerpt.clone(),
        };
        let stale_preview = {
            let mut state = self.state();
            let changed = state.chosen.as_ref() != Some(&chosen);
            state.chosen = Some(chosen);
            state.account = account.clone();
            changed && std::mem::take(&mut state.previewing)
        };
        if stale_preview {
            clear_preview(page);
        }
        Ok(Reading::Selected {
            selector,
            tag,
            excerpt,
            matches,
            broad: matches > BROAD_MATCHES,
            can_widen,
            can_narrow,
            account,
        })
    }

    /// Forgets the choice and keeps `account` as the account the page reported, if any.
    fn drop_choice(&self, page: &impl Page, account: Option<PickedAccount>) {
        let had_preview = {
            let mut state = self.state();
            state.chosen = None;
            state.account = account;
            std::mem::take(&mut state.previewing)
        };
        if had_preview {
            clear_preview(page);
        }
    }

    /// Shows the rule's effect on the page, or takes it off again. Only a choice Rust vetted can
    /// be previewed.
    pub fn preview(&self, page: &impl Page, on: bool) -> Result<()> {
        let selector = {
            let mut state = self.state();
            let selector = state
                .chosen
                .as_ref()
                .map(|chosen| chosen.selector.clone())
                .ok_or_else(no_choice)?;
            state.previewing = on;
            selector
        };
        if on {
            page.evaluate(snapshot::preview_script(&hide_css(&selector)))?;
        } else {
            page.evaluate(snapshot::clear_preview_script())?;
        }
        page.evaluate(preview_toggle_script(on))?;
        Ok(())
    }

    /// Saves the choice as a switchable rule in the user's own recipe for the site. `seen` is the
    /// selector the reader was shown: a choice that changed since is refused. The page's layer
    /// and preview, and reloading the page script, are the caller's.
    pub fn accept(&self, recipes: &Recipes, seen: &str, pro: bool) -> Result<Added> {
        let (chosen, started) = {
            let state = self.state();
            let chosen = state.chosen.clone().ok_or_else(no_choice)?;
            let started = state.started.clone().ok_or_else(no_pick)?;
            (chosen, started)
        };
        if chosen.selector != seen {
            return Err(Error::Recipe(
                "the selection changed; look at it again before adding the rule".into(),
            ));
        }
        vet(Some(&chosen.selector))
            .map_err(|_| Error::Recipe("that selector cannot become a rule".into()))?;
        let url = Url::parse(&started.url)
            .map_err(|_| Error::Recipe("the page has no address to save a rule under".into()))?;
        let base = own_recipe(recipes, &url, &started.domain);
        if let Some(base) = base.as_ref()
            && !base.covers(&url)
        {
            return Err(Error::Recipe(
                "your recipe for this site does not cover this page".into(),
            ));
        }
        let (recipe, added) = rule_recipe(base.as_ref(), &started.domain, &chosen)?;
        let saved = recipes.install_made(&recipe, pro)?;
        self.state().undo = Some(Undo {
            recipe_id: saved.id,
            previous: base,
        });
        Ok(added)
    }

    /// The free plan's recipe limit when a rule picked on this page would need one recipe more
    /// than it allows; `None` when the rule can be added, including to an existing recipe.
    pub fn recipe_limit(&self, recipes: &Recipes, pro: bool) -> Option<usize> {
        let started = self.state().started.clone()?;
        let url = Url::parse(&started.url).ok()?;
        let id = own_recipe(recipes, &url, &started.domain)
            .map_or_else(|| format!("custom.{}", started.domain), |recipe| recipe.id);
        recipes.limit_reached(&id, pro)
    }

    /// The rule and account a reader asked to block, as the pick last showed them. The ids and key
    /// name the account the reader was shown; an account that changed since is refused. The recipe
    /// must declare that block list and cover the page the pick runs on.
    pub fn account_to_block(
        &self,
        recipes: &Recipes,
        recipe_id: &str,
        rule_id: &str,
        key: &str,
    ) -> Result<(String, String, BlockedAccount)> {
        let (account, started) = {
            let state = self.state();
            let account = state.account.clone().ok_or_else(no_choice)?;
            let started = state.started.clone().ok_or_else(no_pick)?;
            (account, started)
        };
        if account.recipe_id != recipe_id || account.rule_id != rule_id || account.key != key {
            return Err(Error::Recipe(
                "the selection changed; look at it again before blocking the account".into(),
            ));
        }
        crate::commands::require_block_list(recipes, &account.recipe_id, &account.rule_id)?;
        let url = Url::parse(&started.url)
            .map_err(|_| Error::Recipe("the page has no address to block an account on".into()))?;
        let recipe = recipes
            .get(&account.recipe_id)
            .ok_or(Error::UnknownOption)?;
        if !recipe.covers(&url) {
            return Err(Error::Recipe("that recipe does not cover this page".into()));
        }
        Ok((
            account.recipe_id,
            account.rule_id,
            BlockedAccount {
                key: account.key,
                label: account.label,
            },
        ))
    }

    /// Puts the user's recipe back as it was before the last rule, or removes it when that rule
    /// created it.
    pub fn undo(&self, recipes: &Recipes) -> Result<()> {
        let undo = self.state().undo.take().ok_or_else(no_pick)?;
        match undo.previous {
            Some(previous) => recipes.save_made(&previous).map(|_| ()),
            None => recipes.remove_made(&undo.recipe_id),
        }
    }
}

/// The user's own recipe a picked rule is added to, when there is one.
fn own_recipe(recipes: &Recipes, url: &Url, domain: &str) -> Option<Recipe> {
    recipes
        .covering(url)
        .into_iter()
        .find(patch::is_made)
        .or_else(|| recipes.get(&format!("custom.{domain}")))
}

fn no_pick() -> Error {
    Error::Recipe("no pick is in progress".into())
}

fn no_choice() -> Error {
    Error::Recipe("nothing is selected".into())
}

fn hide_css(selector: &str) -> String {
    patch::preview_css(&hide_patch(selector, "Hide element"))
}

fn hide_patch(selector: &str, label: &str) -> Patch {
    Patch::NewOption {
        summary: label.to_owned(),
        label: label.to_owned(),
        description: String::new(),
        group: OptionGroup::Annoyance,
        rules: vec![PatchRule::Style {
            label: label.to_owned(),
            selector: selector.to_owned(),
            declarations: None,
        }],
    }
}

fn clear_preview(page: &impl Page) {
    let _ = page.evaluate(snapshot::clear_preview_script());
}

/// How many elements the page has for `selector`. Anything but a count is an unreadable page.
fn count_matches(page: &impl Page, selector: &str) -> Result<i64> {
    let json = page.evaluate(snapshot::count_script(&[selector.to_owned()]))?;
    serde_json::from_str::<Vec<i64>>(&json)
        .ok()
        .and_then(|counts| counts.first().copied())
        .map(|count| count.max(0))
        .ok_or_else(|| Error::Connection("The page could not be read.".to_owned()))
}

fn label_for(chosen: &Chosen) -> String {
    let kept: String = chosen
        .excerpt
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace() || ".,:!?'-_()&%+/".contains(*c))
        .collect();
    let text = clean_text(&kept, MAX_LABEL_EXCERPT_CHARS);
    if text.is_empty() {
        format!("Hide {}", chosen.tag)
    } else {
        format!("Hide “{text}”")
    }
}

/// The recipe to save: `base` (the user's own, when there is one) with one more switch, on, and
/// a `hide` rule for the chosen element. With no base it is a fresh recipe for the site.
fn rule_recipe(base: Option<&Recipe>, domain: &str, chosen: &Chosen) -> Result<(Recipe, Added)> {
    let label = label_for(chosen);
    let shown: String = chosen
        .selector
        .chars()
        .take(MAX_DESCRIPTION_SELECTOR_CHARS)
        .collect();
    let patch = Patch::NewOption {
        summary: label.clone(),
        label: label.clone(),
        description: format!("Picked on the page: {shown}"),
        group: OptionGroup::Annoyance,
        rules: vec![PatchRule::Style {
            label: label.clone(),
            selector: chosen.selector.clone(),
            declarations: None,
        }],
    };
    let mut recipe = patch::apply_patch(base, domain, &patch)?;
    recipe.origin = base.map_or(Origin::User, |base| base.origin);
    if base.is_none()
        && let Some(meta) = recipe.meta.as_mut()
    {
        meta.notes = Some("Created with the element picker.".to_owned());
    }
    let option_id = patch::option_id_for(&label, base);
    let added = Added {
        recipe_id: recipe.id.clone(),
        option_id,
        label,
    };
    Ok((recipe, added))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    struct FakePage {
        counts: RefCell<Vec<&'static str>>,
        log: RefCell<Vec<String>>,
    }

    impl FakePage {
        fn counting(counts: &[&'static str]) -> Self {
            Self {
                counts: RefCell::new(counts.iter().rev().copied().collect()),
                log: RefCell::new(Vec::new()),
            }
        }

        fn preview_scripts(&self) -> Vec<String> {
            self.log
                .borrow()
                .iter()
                .filter(|script| script.contains("openmedia-ai-preview"))
                .cloned()
                .collect()
        }
    }

    impl Page for FakePage {
        fn evaluate(&self, script: String) -> Result<String> {
            self.log.borrow_mut().push(script.clone());
            if script.contains("querySelectorAll") {
                return Ok(self.counts.borrow_mut().pop().unwrap_or("[0]").to_owned());
            }
            Ok("true".to_owned())
        }
    }

    fn selected(selector: &str) -> PageState {
        PageState::Selected(PageChoice {
            selector: Some(selector.to_owned()),
            tag: "div".into(),
            excerpt: "Sign up for our newsletter".into(),
            can_widen: true,
            can_narrow: false,
            account: None,
        })
    }

    /// A pick on a post whose account the page reports, as a `blockList` rule reads it.
    fn account_pick(recipe: &str, rule: &str, key: &str) -> PageState {
        PageState::Selected(PageChoice {
            selector: Some("#post".to_owned()),
            tag: "article".into(),
            excerpt: "A post by someone".into(),
            can_widen: false,
            can_narrow: false,
            account: Some(PickedAccount {
                recipe_id: recipe.into(),
                rule_id: rule.into(),
                key: key.into(),
                label: "@someone".into(),
                matches: 4,
            }),
        })
    }

    fn target(url: &str) -> Target {
        Target {
            session: "s1".into(),
            url: url.into(),
            domain: "example.org".into(),
        }
    }

    fn recipes_in(dir: &std::path::Path) -> Recipes {
        Recipes::load(dir.to_path_buf()).unwrap()
    }

    #[test]
    fn stable_selectors_are_vetted() {
        for good in [
            "#newsletter",
            "div[aria-label=\"Subscribe\"]",
            "section.promo-banner",
            "a[href=\"/reels/\"]",
            "#feed > div[data-testid=\"ad\"]",
        ] {
            assert_eq!(vet(Some(good)).as_deref(), Ok(good), "{good}");
        }
    }

    #[test]
    fn a_hostile_candidate_never_becomes_a_rule() {
        assert_eq!(vet(None), Err(Unusable::NoStableSelector));
        assert_eq!(vet(Some("  ")), Err(Unusable::NoStableSelector));
        for invalid in [
            "div{display:none}",
            "a;b",
            "div\\9",
            "@import url(x)",
            "a, b.c",
            "div[x=\"y\"",
            "a /* x */ b",
        ] {
            assert_eq!(vet(Some(invalid)), Err(Unusable::Invalid), "{invalid}");
        }
        for broad in ["div", "body", "html > body", "*", "body *", ":root", "main"] {
            assert_eq!(vet(Some(broad)), Err(Unusable::TooBroad), "{broad}");
        }
        assert_eq!(
            vet(Some(&format!(".{}", "a".repeat(400)))),
            Err(Unusable::Invalid)
        );
    }

    #[test]
    fn what_the_page_says_is_bounded_and_cleaned() {
        let long = "word ".repeat(100);
        let json = serde_json::json!({
            "status": "selected",
            "selector": "#x",
            "tag": "DIV<script>",
            "text": format!("Hello\u{0}\n  world {long}"),
            "canWiden": true,
            "canNarrow": "yes",
        })
        .to_string();
        let PageState::Selected(choice) = parse_page_state(&json) else {
            panic!("selected");
        };
        assert_eq!(choice.tag, "element");
        assert!(choice.excerpt.starts_with("Hello world word"));
        assert!(choice.excerpt.chars().count() <= MAX_EXCERPT_CHARS);
        assert!(!choice.excerpt.contains(['\n', '\0']));
        assert!(choice.can_widen);
        assert!(!choice.can_narrow);
        let huge = serde_json::json!({"status": "selected", "selector": "a".repeat(5000)});
        let PageState::Selected(choice) = parse_page_state(&huge.to_string()) else {
            panic!("selected");
        };
        assert_eq!(choice.selector, None);
    }

    #[test]
    fn anything_unexpected_reads_as_no_pick() {
        for bad in [
            "null",
            "7",
            "\"selected\"",
            "not json",
            "{\"status\":\"done\"}",
            "[]",
        ] {
            assert_eq!(parse_page_state(bad), PageState::Idle, "{bad}");
        }
        assert_eq!(
            parse_page_state(r#"{"status":"waiting"}"#),
            PageState::Waiting
        );
        assert_eq!(
            parse_page_state(r#"{"status":"cancelled"}"#),
            PageState::Cancelled
        );
    }

    #[test]
    fn a_choice_is_counted_on_the_page_and_shown_with_its_match_count() {
        let picker = Picker::default();
        picker.begin(target("https://www.example.org/"));
        let page = FakePage::counting(&["[3]"]);
        let reading = picker.settle(&page, selected("#newsletter")).unwrap();
        assert_eq!(
            reading,
            Reading::Selected {
                selector: "#newsletter".into(),
                tag: "div".into(),
                excerpt: "Sign up for our newsletter".into(),
                matches: 3,
                broad: false,
                can_widen: true,
                can_narrow: false,
                account: None,
            }
        );
    }

    #[test]
    fn a_selector_that_finds_nothing_or_is_refused_is_unusable_and_cannot_be_added() {
        let picker = Picker::default();
        picker.begin(target("https://www.example.org/"));
        let dir = tempfile::tempdir().unwrap();
        let recipes = recipes_in(dir.path());
        let page = FakePage::counting(&["[0]"]);
        let gone = picker.settle(&page, selected("#gone")).unwrap();
        assert!(matches!(
            gone,
            Reading::Unusable {
                reason: Unusable::NotOnPage,
                ..
            }
        ));
        let refused = picker.settle(&page, selected("body")).unwrap();
        assert!(matches!(
            refused,
            Reading::Unusable {
                reason: Unusable::TooBroad,
                ..
            }
        ));
        assert!(picker.accept(&recipes, "body", true).is_err());
        assert!(recipes.all().is_empty());
    }

    #[test]
    fn the_free_limit_is_reported_only_when_the_rule_needs_a_new_recipe() {
        let picker = Picker::default();
        picker.begin(target("https://www.example.org/"));
        let dir = tempfile::tempdir().unwrap();
        let recipes = recipes_in(dir.path());
        let page = FakePage::counting(&["[1]"]);
        picker.settle(&page, selected("#newsletter")).unwrap();
        picker.accept(&recipes, "#newsletter", false).unwrap();
        for id in ["market.official.youtube", "market.official.reddit"] {
            crate::recipe_library::install(&recipes, id, false).unwrap();
        }
        assert_eq!(picker.recipe_limit(&recipes, false), None);

        picker.begin(Target {
            session: "s1".into(),
            url: "https://other.example.net/".into(),
            domain: "example.net".into(),
        });
        assert_eq!(picker.recipe_limit(&recipes, false), Some(3));
        assert_eq!(picker.recipe_limit(&recipes, true), None);
    }

    #[test]
    fn a_page_account_is_read_bounded_and_dropped_when_malformed() {
        let page = |account: &str| {
            format!(
                r##"{{"status":"selected","selector":"#post","tag":"article","text":"A post",
                "canWiden":false,"canNarrow":false,"account":{account}}}"##
            )
        };
        let good = r#"{"recipe":"custom.example.org","rule":"accounts","key":"@ann",
            "label":"  Ann\u0007  Lee ","matches":4}"#;
        let PageState::Selected(choice) = parse_page_state(&page(good)) else {
            panic!("selected");
        };
        assert_eq!(
            choice.account,
            Some(PickedAccount {
                recipe_id: "custom.example.org".into(),
                rule_id: "accounts".into(),
                key: "@ann".into(),
                label: "Ann Lee".into(),
                matches: 4,
            })
        );
        let unlabelled = r#"{"recipe":"custom.example.org","rule":"accounts","key":"@ann",
            "label":"","matches":-2}"#;
        let PageState::Selected(choice) = parse_page_state(&page(unlabelled)) else {
            panic!("selected");
        };
        let account = choice.account.unwrap();
        assert_eq!((account.label.as_str(), account.matches), ("@ann", 0));
        let long_key = format!(
            r#"{{"recipe":"custom.example.org","rule":"accounts","key":"{}","label":"x"}}"#,
            "k".repeat(MAX_BLOCK_KEY_CHARS + 1)
        );
        let control = r#"{"recipe":"custom.example.org","rule":"accounts","key":"@a\nb"}"#;
        let no_rule = r#"{"recipe":"custom.example.org","key":"@ann"}"#;
        for (index, account) in [long_key.as_str(), control, no_rule, "null", r#""@ann""#]
            .into_iter()
            .enumerate()
        {
            let PageState::Selected(choice) = parse_page_state(&page(account)) else {
                panic!("selected");
            };
            assert_eq!(choice.account, None, "refused account {index}");
        }
    }

    #[test]
    fn an_account_is_offered_even_when_its_element_cannot_become_a_rule() {
        let picker = Picker::default();
        picker.begin(target("https://www.example.org/"));
        let page = FakePage::counting(&["[1]"]);
        let mut choice = account_pick("custom.example.org", "accounts", "@ann");
        if let PageState::Selected(choice) = &mut choice {
            choice.selector = Some("body".to_owned());
        }
        let reading = picker.settle(&page, choice).unwrap();
        let Reading::Unusable { account, .. } = reading else {
            panic!("unusable");
        };
        assert_eq!(account.map(|account| account.key), Some("@ann".to_owned()));
    }

    #[test]
    fn many_matches_are_flagged_broad() {
        let picker = Picker::default();
        picker.begin(target("https://www.example.org/"));
        let page = FakePage::counting(&["[31]"]);
        let Reading::Selected { broad, matches, .. } =
            picker.settle(&page, selected("div.card")).unwrap()
        else {
            panic!("selected");
        };
        assert!(broad);
        assert_eq!(matches, 31);
    }

    #[test]
    fn accepting_adds_a_switchable_hide_rule_and_undo_removes_the_recipe() {
        let dir = tempfile::tempdir().unwrap();
        let recipes = recipes_in(dir.path());
        let picker = Picker::default();
        picker.begin(target("https://www.example.org/news"));
        let page = FakePage::counting(&["[1]"]);
        picker.settle(&page, selected("#newsletter")).unwrap();
        let added = picker.accept(&recipes, "#newsletter", true).unwrap();
        assert_eq!(added.recipe_id, "custom.example.org");
        let saved = recipes.get("custom.example.org").unwrap();
        assert_eq!(saved.origin, Origin::User);
        let option = saved.option(&added.option_id).unwrap();
        assert_eq!(option.label, added.label);
        assert_eq!(saved.rules.len(), 1);
        assert!(matches!(
            &saved.rules[0],
            crate::recipes::Rule::Hide { target, option, .. }
                if target.css == "#newsletter" && option.as_deref() == Some(added.option_id.as_str())
        ));
        assert!(picker.state().undo.is_some());
        picker.undo(&recipes).unwrap();
        assert!(recipes.get("custom.example.org").is_none());
        assert!(!dir.path().join("custom.example.org.json").exists());
        assert!(picker.undo(&recipes).is_err());
    }

    #[test]
    fn a_second_rule_joins_the_recipe_and_undo_restores_the_one_before() {
        let dir = tempfile::tempdir().unwrap();
        let recipes = recipes_in(dir.path());
        let picker = Picker::default();
        for selector in ["#newsletter", "#cookie-banner"] {
            picker.begin(target("https://www.example.org/news"));
            let page = FakePage::counting(&["[1]"]);
            picker.settle(&page, selected(selector)).unwrap();
            picker.accept(&recipes, selector, true).unwrap();
        }
        let both = recipes.get("custom.example.org").unwrap();
        assert_eq!(both.rules.len(), 2);
        assert_eq!(both.options.len(), 2);
        picker.undo(&recipes).unwrap();
        let first = recipes.get("custom.example.org").unwrap();
        assert_eq!(first.rules.len(), 1);
        assert_eq!(first.options.len(), 1);
        assert_eq!(first.origin, Origin::User);
    }

    #[test]
    fn what_the_reader_saw_must_be_what_is_saved() {
        let dir = tempfile::tempdir().unwrap();
        let recipes = recipes_in(dir.path());
        let picker = Picker::default();
        picker.begin(target("https://www.example.org/"));
        let page = FakePage::counting(&["[1]"]);
        picker.settle(&page, selected("#newsletter")).unwrap();
        assert!(picker.accept(&recipes, "#other", true).is_err());
        assert!(picker.accept(&recipes, "div", true).is_err());
        assert!(recipes.all().is_empty());
        assert!(picker.state().undo.is_none());
    }

    /// A recipe with one block list `accounts` over `article` links, covering `hosts`.
    fn block_list_recipes(dir: &std::path::Path, hosts: &str) -> Recipes {
        let recipes = recipes_in(dir);
        recipes
            .save_made(
                &crate::recipes::Recipe::parse(&format!(
                    r#"{{
                        "schema":1,"id":"custom.example.org","name":"Example","version":"1.0.0",
                        "origin":"ai","tags":["desktop"],"match":["{hosts}"],
                        "rules":[
                            {{"id":"accounts","label":"Accounts","type":"blockList",
                              "item":{{"css":"article"}},
                              "key":{{"css":"a[href]","attr":"href","segments":1}}}},
                            {{"id":"hide-one","label":"Hide one","type":"hide",
                              "target":{{"css":"aside"}}}}
                        ]
                    }}"#
                ))
                .unwrap(),
            )
            .unwrap();
        recipes
    }

    #[test]
    fn a_block_account_is_saved_only_for_the_account_the_reader_saw() {
        let dir = tempfile::tempdir().unwrap();
        let recipes = block_list_recipes(dir.path(), "https://www.example.org/*");
        let picker = Picker::default();
        picker.begin(target("https://www.example.org/feed"));
        let page = FakePage::counting(&["[1]"]);
        picker
            .settle(
                &page,
                account_pick("custom.example.org", "accounts", "@ann"),
            )
            .unwrap();
        assert!(
            picker
                .account_to_block(&recipes, "custom.example.org", "accounts", "@bob")
                .is_err()
        );
        assert!(
            picker
                .account_to_block(&recipes, "custom.example.org", "hide-one", "@ann")
                .is_err()
        );
        let (recipe, rule, account) = picker
            .account_to_block(&recipes, "custom.example.org", "accounts", "@ann")
            .unwrap();
        assert_eq!(
            (recipe.as_str(), rule.as_str()),
            ("custom.example.org", "accounts")
        );
        assert_eq!(account.key, "@ann");
        assert_eq!(account.label, "@someone");
    }

    #[test]
    fn a_block_account_needs_a_recipe_that_covers_the_page() {
        let dir = tempfile::tempdir().unwrap();
        let recipes = block_list_recipes(dir.path(), "https://example.net/*");
        let picker = Picker::default();
        picker.begin(target("https://www.example.org/feed"));
        let page = FakePage::counting(&["[1]"]);
        picker
            .settle(
                &page,
                account_pick("custom.example.org", "accounts", "@ann"),
            )
            .unwrap();
        assert!(
            picker
                .account_to_block(&recipes, "custom.example.org", "accounts", "@ann")
                .is_err()
        );
    }

    #[test]
    fn nothing_is_accepted_before_a_pick_started_or_after_it_ended() {
        let dir = tempfile::tempdir().unwrap();
        let recipes = recipes_in(dir.path());
        let picker = Picker::default();
        assert!(picker.accept(&recipes, "#x", true).is_err());
        picker.begin(target("https://www.example.org/"));
        let page = FakePage::counting(&["[1]"]);
        picker.settle(&page, selected("#x")).unwrap();
        picker.finish();
        assert!(picker.accept(&recipes, "#x", true).is_err());
        assert!(recipes.all().is_empty());
    }

    #[test]
    fn a_navigation_or_cancel_drops_the_choice_and_its_preview() {
        let picker = Picker::default();
        picker.begin(target("https://www.example.org/"));
        let page = FakePage::counting(&["[1]"]);
        picker.settle(&page, selected("#x")).unwrap();
        picker.preview(&page, true).unwrap();
        assert_eq!(page.preview_scripts().len(), 1);
        assert_eq!(
            picker.settle(&page, PageState::Idle).unwrap(),
            Reading::Idle
        );
        assert!(page.preview_scripts().last().unwrap().contains("remove()"));
        assert!(picker.preview(&page, true).is_err());
    }

    #[test]
    fn a_new_choice_ends_the_preview_of_the_old_one() {
        let picker = Picker::default();
        picker.begin(target("https://www.example.org/"));
        let page = FakePage::counting(&["[1]", "[1]", "[2]"]);
        picker.settle(&page, selected("#a")).unwrap();
        picker.preview(&page, true).unwrap();
        // The same choice read again keeps its preview.
        picker.settle(&page, selected("#a")).unwrap();
        let before = page.preview_scripts().len();
        picker.settle(&page, selected("#b")).unwrap();
        assert_eq!(page.preview_scripts().len(), before + 1);
        assert!(page.preview_scripts().last().unwrap().contains("remove()"));
    }

    #[test]
    fn the_preview_hides_only_the_vetted_selector() {
        let picker = Picker::default();
        picker.begin(target("https://www.example.org/"));
        let page = FakePage::counting(&["[1]"]);
        picker.settle(&page, selected("#newsletter")).unwrap();
        picker.preview(&page, true).unwrap();
        let shown = page.preview_scripts();
        assert!(
            shown[0].contains("#newsletter{display:none!important;}"),
            "{}",
            shown[0]
        );
    }

    #[test]
    fn a_recipe_that_does_not_cover_the_page_is_not_edited() {
        let dir = tempfile::tempdir().unwrap();
        let recipes = recipes_in(dir.path());
        let narrow = r#"{"schema":1,"id":"custom.example.org","name":"example.org","version":"1.0.0","origin":"user","tags":["mobile"],"match":["https://app.example.org/*"],"options":[],"rules":[]}"#;
        recipes.save_made(&Recipe::parse(narrow).unwrap()).unwrap();
        let picker = Picker::default();
        picker.begin(target("https://www.example.org/"));
        let page = FakePage::counting(&["[1]"]);
        picker.settle(&page, selected("#x")).unwrap();
        assert!(picker.accept(&recipes, "#x", true).is_err());
        assert!(recipes.get("custom.example.org").unwrap().rules.is_empty());
    }

    #[test]
    fn labels_are_plain_and_bounded() {
        let chosen = Chosen {
            selector: "#x".into(),
            tag: "div".into(),
            excerpt: "<b>Buy now</b> {limited} \"offer\" that goes on and on and on".into(),
        };
        let label = label_for(&chosen);
        assert!(label.starts_with("Hide “"));
        assert!(!label.contains(['<', '>', '{', '}', '"']));
        assert!(label.chars().count() <= MAX_LABEL_EXCERPT_CHARS + 8);
        let bare = Chosen {
            excerpt: String::new(),
            ..chosen
        };
        assert_eq!(label_for(&bare), "Hide div");
    }
}
