//! Local rule health: for a selector rule that declares `expect: "match"`, how many eligible page
//! loads in a row found nothing. The state is counts only (no URL, text, selector result or
//! page fingerprint), lives in one small file in the profile's recipe folder and never leaves the
//! device. Zero matches are a hint, not proof: a rule may match nothing on a page that has not
//! shown its content yet, so one observation per [`MIN_GAP_SECS`] counts and the signal needs
//! [`STALE_AFTER`] in a row.

use std::{collections::BTreeSet, fs, path::PathBuf};

use serde::{Deserialize, Serialize};
use url::Url;

use super::{OptionChoices, Recipe, Rule, matcher::Matcher};
use crate::{error::Result, library::write_atomically};

pub(super) const FILE_NAME: &str = "rule-health.json";
/// Records kept; the least recently observed go first.
const MAX_RECORDS: usize = 512;
/// Rules disabled from a stale warning; kept small because only the user adds to it.
const MAX_DISABLED: usize = 512;
const MAX_FILE_BYTES: u64 = 256 * 1024;
/// Replaced rules kept so a repair can be undone; the oldest go first.
const MAX_PREVIOUS: usize = 32;
/// Selectors counted on one page load.
pub(crate) const MAX_PROBES: usize = 64;
/// Consecutive counted zeros that make a rule likely stale.
pub(crate) const STALE_AFTER: u8 = 3;
/// A reload a moment later says nothing new, so a zero within this long of the last one is not
/// counted again.
const MIN_GAP_SECS: u64 = 10 * 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    recipe_id: String,
    recipe_version: String,
    rule_id: String,
    /// Index into the recipe's `match` patterns.
    scope: usize,
    zeroes: u8,
    /// When the last zero was counted, in seconds since the epoch; 0 when none is pending.
    last_zero_at: u64,
    dismissed: bool,
}

/// What Settings shows for one rule and the page scope it was counted in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub rule_id: String,
    pub rule_label: String,
    /// The recipe `match` pattern the count belongs to.
    pub scope: String,
    pub scope_index: usize,
    pub zeroes: u8,
    pub stale: bool,
    pub dismissed: bool,
    pub disabled: bool,
}

/// One selector to count on a page: a rule, with the recipe scopes the page is eligible in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Probe {
    pub recipe_id: String,
    pub recipe_version: String,
    pub rule_id: String,
    pub scopes: Vec<usize>,
    pub selector: String,
}

/// The rules of `recipes` worth counting on `url`: they expect a match, are not disabled, apply
/// under the user's current options, and the page is inside the scope the recipe (and the rule's
/// `on`) declares. Everything else is not counted, so a rule is never blamed for a page it was
/// not written for.
pub(crate) fn probes(
    recipes: &[Recipe],
    url: &Url,
    choices: &OptionChoices,
    store: &Store,
) -> Vec<Probe> {
    let mut probes = Vec::new();
    for recipe in recipes {
        for rule in &recipe.rules {
            let Some(selector) = rule.health_selector() else {
                continue;
            };
            if store.is_disabled(&recipe.id, rule.id())
                || !recipe.rule_applies(rule, choices.get(&recipe.id))
            {
                continue;
            }
            let scopes = eligible_scopes(recipe, rule, url);
            if scopes.is_empty() {
                continue;
            }
            probes.push(Probe {
                recipe_id: recipe.id.clone(),
                recipe_version: recipe.version.clone(),
                rule_id: rule.id().to_owned(),
                scopes,
                selector: selector.to_owned(),
            });
            if probes.len() == MAX_PROBES {
                return probes;
            }
        }
    }
    probes
}

/// The indexes of the recipe's `match` patterns that cover `url` and that the rule applies to.
pub(crate) fn eligible_scopes(recipe: &Recipe, rule: &Rule, url: &Url) -> Vec<usize> {
    recipe
        .matches
        .iter()
        .enumerate()
        .filter(|(_, pattern)| {
            Matcher::parse(pattern).is_ok_and(|matcher| matcher.matches(url))
                && rule
                    .on()
                    .is_none_or(|on| on.iter().any(|allowed| allowed == *pattern))
        })
        .map(|(index, _)| index)
        .collect()
}

/// A rule a repair replaced.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Previous {
    recipe_id: String,
    rule: Rule,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Store {
    records: Vec<Record>,
    disabled: BTreeSet<String>,
    #[serde(default)]
    previous: Vec<Previous>,
    #[serde(skip)]
    path: Option<PathBuf>,
}

impl Store {
    pub fn load(path: PathBuf) -> Self {
        let mut store = fs::metadata(&path)
            .ok()
            .filter(|metadata| metadata.len() <= MAX_FILE_BYTES)
            .and_then(|_| fs::read(&path).ok())
            .and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok())
            .unwrap_or_default();
        store.records.truncate(MAX_RECORDS);
        store.disabled = store.disabled.into_iter().take(MAX_DISABLED).collect();
        store.previous.truncate(MAX_PREVIOUS);
        store.path = Some(path);
        store
    }

    /// The rules of `recipe` that have been observed zero at least once, in rule order.
    pub fn statuses(&self, recipe: &Recipe) -> Vec<Status> {
        recipe
            .rules
            .iter()
            .flat_map(|rule| {
                self.records
                    .iter()
                    .filter(move |record| {
                        record.recipe_id == recipe.id
                            && record.recipe_version == recipe.version
                            && record.rule_id == rule.id()
                    })
                    .filter_map(move |record| {
                        Some(Status {
                            rule_id: record.rule_id.clone(),
                            rule_label: rule.label().to_owned(),
                            scope: recipe.matches.get(record.scope)?.clone(),
                            scope_index: record.scope,
                            zeroes: record.zeroes,
                            stale: record.zeroes >= STALE_AFTER,
                            dismissed: record.dismissed,
                            disabled: self.is_disabled(&recipe.id, &record.rule_id),
                        })
                    })
            })
            .filter(|status| status.zeroes > 0 || status.disabled)
            .collect()
    }

    pub fn is_disabled(&self, recipe_id: &str, rule_id: &str) -> bool {
        self.disabled.contains(&key(recipe_id, rule_id))
    }

    /// Counts one page load: `counts[i]` is how many elements `probes[i]` matched, negative when
    /// the page could not parse the selector (not counted either way).
    pub fn observe(&mut self, probes: &[Probe], counts: &[i64], now: u64) -> Result<()> {
        for (probe, count) in probes.iter().zip(counts) {
            if *count < 0 {
                continue;
            }
            for scope in &probe.scopes {
                self.observe_one(probe, *scope, *count > 0, now);
            }
        }
        self.save()
    }

    fn observe_one(&mut self, probe: &Probe, scope: usize, matched: bool, now: u64) {
        let record = self.touch(probe, scope);
        if matched {
            record.zeroes = 0;
            record.last_zero_at = 0;
            record.dismissed = false;
        } else if record.last_zero_at == 0
            || now.saturating_sub(record.last_zero_at) >= MIN_GAP_SECS
        {
            record.zeroes = record.zeroes.saturating_add(1).min(STALE_AFTER);
            record.last_zero_at = now;
        }
    }

    /// The record for this rule and scope, moved to the most recent end; a new one evicts the
    /// least recent when the file is full.
    fn touch(&mut self, probe: &Probe, scope: usize) -> &mut Record {
        let found = self.records.iter().position(|record| {
            record.recipe_id == probe.recipe_id
                && record.recipe_version == probe.recipe_version
                && record.rule_id == probe.rule_id
                && record.scope == scope
        });
        let record = match found {
            Some(index) => self.records.remove(index),
            None => {
                if self.records.len() >= MAX_RECORDS {
                    self.records.remove(0);
                }
                Record {
                    recipe_id: probe.recipe_id.clone(),
                    recipe_version: probe.recipe_version.clone(),
                    rule_id: probe.rule_id.clone(),
                    scope,
                    zeroes: 0,
                    last_zero_at: 0,
                    dismissed: false,
                }
            }
        };
        self.records.push(record);
        let last = self.records.len() - 1;
        &mut self.records[last]
    }

    pub fn dismiss(&mut self, recipe_id: &str, rule_id: &str, scope: usize) -> Result<()> {
        for record in self.records.iter_mut().filter(|record| {
            record.recipe_id == recipe_id && record.rule_id == rule_id && record.scope == scope
        }) {
            record.dismissed = true;
        }
        self.save()
    }

    pub fn disable(&mut self, recipe_id: &str, rule_id: &str) -> Result<()> {
        if self.disabled.len() >= MAX_DISABLED
            && !self.is_disabled(recipe_id, rule_id)
            && let Some(first) = self.disabled.iter().next().cloned()
        {
            self.disabled.remove(&first);
        }
        self.disabled.insert(key(recipe_id, rule_id));
        self.save()
    }

    pub fn enable(&mut self, recipe_id: &str, rule_id: &str) -> Result<()> {
        self.disabled.remove(&key(recipe_id, rule_id));
        self.save()
    }

    /// Forgets everything about a rule that was replaced: its counts belong to the old selector,
    /// and the replacement starts enabled.
    pub fn forget_rule(&mut self, recipe_id: &str, rule_id: &str) -> Result<()> {
        self.records
            .retain(|record| !(record.recipe_id == recipe_id && record.rule_id == rule_id));
        self.disabled.remove(&key(recipe_id, rule_id));
        self.save()
    }

    /// Remembers `rule`, which a repair just replaced, and forgets its counts.
    pub fn replaced(&mut self, recipe_id: &str, rule: Rule) -> Result<()> {
        let before = self.clone();
        self.records
            .retain(|record| !(record.recipe_id == recipe_id && record.rule_id == rule.id()));
        self.disabled.remove(&key(recipe_id, rule.id()));
        self.previous
            .retain(|kept| !(kept.recipe_id == recipe_id && kept.rule.id() == rule.id()));
        if self.previous.len() >= MAX_PREVIOUS {
            self.previous.remove(0);
        }
        self.previous.push(Previous {
            recipe_id: recipe_id.to_owned(),
            rule,
        });
        if let Err(error) = self.save() {
            *self = before;
            return Err(error);
        }
        Ok(())
    }

    /// The rule the last repair replaced, if it can still be put back.
    pub fn previous(&self, recipe_id: &str, rule_id: &str) -> Option<Rule> {
        self.previous
            .iter()
            .find(|kept| kept.recipe_id == recipe_id && kept.rule.id() == rule_id)
            .map(|kept| kept.rule.clone())
    }

    pub fn repaired(&self, recipe_id: &str) -> Vec<String> {
        self.previous
            .iter()
            .filter(|kept| kept.recipe_id == recipe_id)
            .map(|kept| kept.rule.id().to_owned())
            .collect()
    }

    /// The old rule is back: forget it and the counts of the rule it replaces.
    pub fn undone(&mut self, recipe_id: &str, rule_id: &str) -> Result<()> {
        let before = self.clone();
        self.previous
            .retain(|kept| !(kept.recipe_id == recipe_id && kept.rule.id() == rule_id));
        self.records
            .retain(|record| !(record.recipe_id == recipe_id && record.rule_id == rule_id));
        if let Err(error) = self.save() {
            *self = before;
            return Err(error);
        }
        Ok(())
    }

    /// Forgets everything about a recipe that was removed.
    pub fn forget_recipe(&mut self, recipe_id: &str) -> Result<()> {
        self.previous.retain(|kept| kept.recipe_id != recipe_id);
        self.records.retain(|record| record.recipe_id != recipe_id);
        let prefix = key(recipe_id, "");
        self.disabled.retain(|entry| !entry.starts_with(&prefix));
        self.save()
    }

    fn save(&self) -> Result<()> {
        if let Some(path) = &self.path {
            write_atomically(path, &serde_json::to_vec(self)?)?;
        }
        Ok(())
    }
}

fn key(recipe_id: &str, rule_id: &str) -> String {
    format!("{recipe_id}\0{rule_id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: u64 = 60;
    const LATER: u64 = 20 * MINUTE;

    const RECIPE: &str = r#"{"schema":2,"id":"custom.example","name":"Example","version":"1.0.0","origin":"user","tags":["desktop","mobile"],
        "match":["https://example.com/*","https://www.example.com/watch/*"],
        "options":[{"id":"ads","label":"Ads","description":"","group":"annoyance","default":true},
                   {"id":"nav","label":"Nav","description":"","group":"content","default":false}],
        "rules":[
          {"id":"banner","label":"Banner","type":"hide","option":"ads","expect":"match","target":{"css":".banner"}},
          {"id":"rail","label":"Rail","type":"hide","option":"ads","expect":"match","on":["https://www.example.com/watch/*"],"target":{"css":".rail"}},
          {"id":"menu","label":"Menu","type":"hide","option":"nav","expect":"match","target":{"css":".menu"}},
          {"id":"plain","label":"Plain","type":"hide","option":"ads","target":{"css":".plain"}}
        ]}"#;

    fn recipe() -> Recipe {
        Recipe::parse(RECIPE).unwrap()
    }

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    fn probe(rule: &str, scopes: &[usize]) -> Probe {
        Probe {
            recipe_id: "custom.example".into(),
            recipe_version: "1.0.0".into(),
            rule_id: rule.into(),
            scopes: scopes.to_vec(),
            selector: ".x".into(),
        }
    }

    fn zeros(store: &mut Store, rule: &str, times: u64) {
        for round in 0..times {
            store
                .observe(&[probe(rule, &[0])], &[0], 1 + round * LATER)
                .unwrap();
        }
    }

    fn only(store: &Store) -> Status {
        let mut statuses = store.statuses(&recipe());
        assert_eq!(statuses.len(), 1);
        statuses.remove(0)
    }

    #[test]
    fn only_rules_that_expect_a_match_are_counted_where_they_are_eligible() {
        let store = Store::default();
        let found = probes(
            &[recipe()],
            &url("https://example.com/feed"),
            &OptionChoices::new(),
            &store,
        );
        let rules: Vec<&str> = found.iter().map(|p| p.rule_id.as_str()).collect();
        assert_eq!(
            rules,
            ["banner"],
            "plain has no expectation, rail is for /watch, menu's option is off"
        );
        assert_eq!(found[0].scopes, [0]);

        let watch = probes(
            &[recipe()],
            &url("https://www.example.com/watch/a"),
            &OptionChoices::new(),
            &store,
        );
        let scopes: Vec<(&str, &[usize])> = watch
            .iter()
            .map(|p| (p.rule_id.as_str(), p.scopes.as_slice()))
            .collect();
        assert_eq!(
            scopes,
            [("banner", &[1][..]), ("rail", &[1][..])],
            "the www host is only in the second scope, where the rail is also allowed"
        );
    }

    #[test]
    fn a_switched_off_option_or_a_disabled_rule_is_not_counted() {
        let mut store = Store::default();
        let mut choices = OptionChoices::new();
        choices.insert(
            "custom.example".into(),
            [
                ("ads".to_owned(), crate::recipes::OptionValue::Toggle(false)),
                ("nav".to_owned(), crate::recipes::OptionValue::Toggle(true)),
            ]
            .into(),
        );
        let found = probes(&[recipe()], &url("https://example.com/"), &choices, &store);
        assert_eq!(
            found.iter().map(|p| p.rule_id.as_str()).collect::<Vec<_>>(),
            ["menu"]
        );
        store.disable("custom.example", "menu").unwrap();
        assert!(probes(&[recipe()], &url("https://example.com/"), &choices, &store).is_empty());
    }

    #[test]
    fn a_page_outside_every_scope_produces_no_probe() {
        let store = Store::default();
        assert!(
            probes(
                &[recipe()],
                &url("https://other.example.org/"),
                &OptionChoices::new(),
                &store
            )
            .is_empty()
        );
    }

    #[test]
    fn stale_needs_three_spaced_zeroes_and_one_match_clears_it() {
        let mut store = Store::default();
        zeros(&mut store, "banner", 2);
        assert!(!only(&store).stale);
        zeros(&mut store, "banner", 3);
        let status = only(&store);
        assert!(status.stale);
        assert_eq!(status.zeroes, STALE_AFTER);
        assert_eq!(status.scope, "https://example.com/*");
        store
            .observe(&[probe("banner", &[0])], &[4], 99 * LATER)
            .unwrap();
        assert!(store.statuses(&recipe()).is_empty());
    }

    #[test]
    fn reloads_within_the_gap_are_one_observation() {
        let mut store = Store::default();
        for second in 0..30 {
            store
                .observe(&[probe("banner", &[0])], &[0], 100 + second)
                .unwrap();
        }
        let status = only(&store);
        assert_eq!(status.zeroes, 1);
        assert!(!status.stale);
        store
            .observe(&[probe("banner", &[0])], &[0], 100 + MIN_GAP_SECS)
            .unwrap();
        assert_eq!(only(&store).zeroes, 2);
    }

    #[test]
    fn a_match_on_a_later_load_forgives_earlier_zeroes() {
        let mut store = Store::default();
        zeros(&mut store, "banner", 2);
        store
            .observe(&[probe("banner", &[0])], &[1], 10 * LATER)
            .unwrap();
        store
            .observe(&[probe("banner", &[0])], &[0], 11 * LATER)
            .unwrap();
        assert!(!store.statuses(&recipe()).iter().any(|status| status.stale));
    }

    #[test]
    fn an_unparseable_selector_is_neither_a_zero_nor_a_match() {
        let mut store = Store::default();
        zeros(&mut store, "banner", 2);
        store
            .observe(&[probe("banner", &[0])], &[-1], 9 * LATER)
            .unwrap();
        assert_eq!(only(&store).zeroes, 2);
    }

    #[test]
    fn scopes_count_separately() {
        let mut store = Store::default();
        store.observe(&[probe("banner", &[0, 1])], &[0], 1).unwrap();
        store.observe(&[probe("banner", &[1])], &[3], 2).unwrap();
        let status = only(&store);
        assert_eq!(status.scope_index, 0);
    }

    #[test]
    fn dismissal_survives_more_zeroes_and_ends_with_a_match() {
        let mut store = Store::default();
        zeros(&mut store, "banner", 3);
        store.dismiss("custom.example", "banner", 0).unwrap();
        assert!(only(&store).dismissed);
        zeros(&mut store, "banner", 2);
        assert!(only(&store).dismissed);
        store
            .observe(&[probe("banner", &[0])], &[1], 50 * LATER)
            .unwrap();
        store
            .observe(&[probe("banner", &[0])], &[0], 60 * LATER)
            .unwrap();
        assert!(!only(&store).dismissed);
    }

    #[test]
    fn disabling_is_per_rule_and_reversible() {
        let mut store = Store::default();
        store.disable("custom.example", "banner").unwrap();
        assert!(store.is_disabled("custom.example", "banner"));
        assert!(!store.is_disabled("custom.example", "rail"));
        assert!(!store.is_disabled("custom.other", "banner"));
        store.enable("custom.example", "banner").unwrap();
        assert!(!store.is_disabled("custom.example", "banner"));
    }

    #[test]
    fn a_new_recipe_version_starts_over() {
        let mut store = Store::default();
        zeros(&mut store, "banner", 3);
        let mut newer = recipe();
        newer.version = "1.1.0".into();
        assert!(store.statuses(&newer).is_empty());
    }

    #[test]
    fn replacing_a_rule_clears_its_counts_and_enables_it() {
        let mut store = Store::default();
        zeros(&mut store, "banner", 3);
        zeros(&mut store, "rail", 1);
        store.disable("custom.example", "banner").unwrap();
        store.forget_rule("custom.example", "banner").unwrap();
        assert!(!store.is_disabled("custom.example", "banner"));
        assert_eq!(only(&store).rule_id, "rail");
    }

    #[test]
    fn a_replaced_rule_is_kept_until_the_repair_is_undone() {
        let mut store = Store::default();
        let old = recipe().rules[0].clone();
        store.replaced("custom.example", old.clone()).unwrap();
        assert_eq!(store.repaired("custom.example"), ["banner"]);
        assert_eq!(store.previous("custom.example", "banner"), Some(old));
        store.undone("custom.example", "banner").unwrap();
        assert!(store.repaired("custom.example").is_empty());
        assert_eq!(store.previous("custom.example", "banner"), None);
    }

    #[test]
    fn removing_a_recipe_clears_its_state() {
        let mut store = Store::default();
        zeros(&mut store, "banner", 3);
        store.disable("custom.example", "rail").unwrap();
        store.forget_recipe("custom.example").unwrap();
        assert!(store.statuses(&recipe()).is_empty());
        assert!(!store.is_disabled("custom.example", "rail"));
    }

    #[test]
    fn the_record_list_is_bounded_and_drops_the_least_recent() {
        let mut store = Store::default();
        for index in 0..MAX_RECORDS + 10 {
            store
                .observe(&[probe(&format!("rule-{index}"), &[0])], &[0], 1)
                .unwrap();
        }
        assert_eq!(store.records.len(), MAX_RECORDS);
        assert_eq!(store.records[0].rule_id, "rule-10");
        store.observe(&[probe("rule-10", &[0])], &[1], 2).unwrap();
        assert_eq!(
            store.records.last().map(|r| r.rule_id.as_str()),
            Some("rule-10")
        );
    }

    #[test]
    fn the_state_survives_a_restart_and_an_oversized_or_corrupt_file_is_ignored() {
        let dir = std::env::temp_dir().join(format!("openmedia-health-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE_NAME);
        let mut store = Store::load(path.clone());
        zeros(&mut store, "banner", 3);
        store.disable("custom.example", "rail").unwrap();
        let reloaded = Store::load(path.clone());
        assert!(only(&reloaded).stale);
        assert!(reloaded.is_disabled("custom.example", "rail"));

        fs::write(
            &path,
            vec![b'x'; usize::try_from(MAX_FILE_BYTES).unwrap() + 1],
        )
        .unwrap();
        assert!(Store::load(path.clone()).statuses(&recipe()).is_empty());
        fs::write(&path, b"{not json").unwrap();
        assert!(Store::load(path).statuses(&recipe()).is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_saved_file_holds_only_counts_and_ids() {
        let mut store = Store::default();
        zeros(&mut store, "banner", 1);
        let json = serde_json::to_string(&store).unwrap();
        assert!(!json.contains(".x") && !json.contains("http"), "{json}");
    }
}
