//! The rule editor: a selector and declarations the user writes by hand, saved as a rule in the
//! user's own recipe for the site. It makes the same `custom.` recipes the picker does, so the
//! recipe's switches and undo work the same way. No AI and no script.

use std::collections::BTreeMap;

use serde::Deserialize;
use tauri::{AppHandle, State};
use tauri_plugin_siteview::site::registrable_domain;
use url::Url;

use crate::ai::patch::{self, MAX_DESCRIPTION_CHARS, MAX_LABEL_CHARS, Patch, PatchRule};
use crate::commands::reload_script;
use crate::error::Result;
use crate::library::Library;
use crate::recipes::{
    DeclarationFault, OptionGroup, Origin, Recipes, Rule, SelectorFault, Target, declaration_fault,
    hides_content, selector_fault, targets_page_root,
};

/// Why the editor refused a rule. Serializes as `code()`, which the settings screen maps to a
/// message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RuleEditorError {
    #[error("the rule needs a name of 1-60 characters")]
    LabelInvalid,
    #[error("the selector is empty")]
    SelectorEmpty,
    #[error("the selector is longer than 300 characters")]
    SelectorTooLong,
    #[error("the selector contains a character a rule cannot use")]
    SelectorCharacters,
    #[error("the selector's brackets, parentheses or quotes do not close")]
    SelectorBrackets,
    #[error("the selector joins too many parts or uses too many :has()")]
    SelectorComplex,
    #[error("a rule that targets the whole page cannot hide it")]
    PageHidden,
    #[error("the rule needs at least one property and value")]
    DeclarationsEmpty,
    #[error("the property is not one the editor allows")]
    PropertyUnknown,
    #[error("the same property is given more than once")]
    PropertyRepeated,
    #[error("the value is not allowed")]
    ValueInvalid,
    #[error("the site has no registrable domain to save the rule under")]
    SiteUnnamed,
    #[error("the site's recipe does not cover this address")]
    RecipeMismatch,
    #[error("only a rule written in your own recipe can be edited here")]
    NotEditable,
    #[error("no such rule")]
    RuleNotFound,
}

impl RuleEditorError {
    pub fn code(self) -> &'static str {
        match self {
            Self::LabelInvalid => "rule-label-invalid",
            Self::SelectorEmpty => "rule-selector-empty",
            Self::SelectorTooLong => "rule-selector-too-long",
            Self::SelectorCharacters => "rule-selector-characters",
            Self::SelectorBrackets => "rule-selector-brackets",
            Self::SelectorComplex => "rule-selector-complex",
            Self::PageHidden => "rule-page-hidden",
            Self::DeclarationsEmpty => "rule-declarations-empty",
            Self::PropertyUnknown => "rule-property-unknown",
            Self::PropertyRepeated => "rule-property-repeated",
            Self::ValueInvalid => "rule-value-invalid",
            Self::SiteUnnamed => "rule-site-unnamed",
            Self::RecipeMismatch => "rule-recipe-mismatch",
            Self::NotEditable => "rule-not-editable",
            Self::RuleNotFound => "rule-not-found",
        }
    }
}

/// A rule as the editor sends it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Draft {
    pub label: String,
    pub selector: String,
    pub declarations: Vec<Declaration>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Declaration {
    pub property: String,
    pub value: String,
}

/// A draft that passed every check, with the property names normalized.
struct Checked {
    label: String,
    selector: String,
    declarations: BTreeMap<String, String>,
}

fn check(draft: &Draft) -> std::result::Result<Checked, RuleEditorError> {
    let label = draft.label.trim();
    if label.is_empty() || label.chars().count() > MAX_LABEL_CHARS {
        return Err(RuleEditorError::LabelInvalid);
    }
    let selector = draft.selector.trim();
    if let Some(fault) = selector_fault(selector) {
        return Err(match fault {
            SelectorFault::Empty => RuleEditorError::SelectorEmpty,
            SelectorFault::TooLong => RuleEditorError::SelectorTooLong,
            SelectorFault::Characters => RuleEditorError::SelectorCharacters,
            SelectorFault::Brackets => RuleEditorError::SelectorBrackets,
            SelectorFault::Complex => RuleEditorError::SelectorComplex,
        });
    }
    let mut declarations = BTreeMap::new();
    for declaration in &draft.declarations {
        let property = declaration.property.trim().to_ascii_lowercase();
        let value = declaration.value.trim().to_owned();
        if declarations.insert(property, value).is_some() {
            return Err(RuleEditorError::PropertyRepeated);
        }
    }
    if let Some(fault) = declaration_fault(&declarations) {
        return Err(match fault {
            DeclarationFault::Empty => RuleEditorError::DeclarationsEmpty,
            DeclarationFault::Property(_) => RuleEditorError::PropertyUnknown,
            DeclarationFault::Value(_) => RuleEditorError::ValueInvalid,
        });
    }
    if targets_page_root(selector) && hides_content(&declarations) {
        return Err(RuleEditorError::PageHidden);
    }
    Ok(Checked {
        label: label.to_owned(),
        selector: selector.to_owned(),
        declarations,
    })
}

/// Adds the rule as a new option of the user's recipe for the site, creating that recipe when
/// there is none. Returns the recipe's id.
pub fn add(recipes: &Recipes, site_url: &str, draft: &Draft, pro: bool) -> Result<String> {
    let rule = check(draft)?;
    let url = Url::parse(site_url).map_err(|_| RuleEditorError::SiteUnnamed)?;
    let domain = url
        .host_str()
        .and_then(registrable_domain)
        .ok_or(RuleEditorError::SiteUnnamed)?;
    let base = recipes
        .covering(&url)
        .into_iter()
        .find(patch::is_made)
        .or_else(|| recipes.get(&format!("custom.{domain}")));
    if base.as_ref().is_some_and(|base| !base.covers(&url)) {
        return Err(RuleEditorError::RecipeMismatch.into());
    }
    let Checked {
        label,
        selector,
        declarations,
    } = rule;
    let description: String = format!("Written by hand: {selector}")
        .chars()
        .take(MAX_DESCRIPTION_CHARS)
        .collect();
    let patch = Patch::NewOption {
        summary: label.clone(),
        label: label.clone(),
        description,
        group: OptionGroup::Annoyance,
        rules: vec![PatchRule::Style {
            label,
            selector,
            declarations: Some(declarations),
        }],
    };
    let mut recipe = patch::apply_patch(base.as_ref(), &domain, &patch)?;
    recipe.origin = base.as_ref().map_or(Origin::User, |base| base.origin);
    if base.is_none()
        && let Some(meta) = recipe.meta.as_mut()
    {
        meta.notes = Some("Written in the rule editor.".to_owned());
    }
    Ok(recipes.install_made(&recipe, pro)?.id)
}

/// Replaces the css rule `rule_id` of the user's recipe `recipe_id` with the draft. The rule keeps
/// its id and its switch, so the recipe's toggles still apply to it.
pub fn update(recipes: &Recipes, recipe_id: &str, rule_id: &str, draft: &Draft) -> Result<String> {
    let rule = check(draft)?;
    let recipe = recipes
        .get(recipe_id)
        .ok_or(RuleEditorError::RuleNotFound)?;
    if !patch::is_made(&recipe) {
        return Err(RuleEditorError::NotEditable.into());
    }
    let existing = recipe
        .rules
        .iter()
        .find(|existing| existing.id() == rule_id)
        .ok_or(RuleEditorError::RuleNotFound)?;
    let Rule::Css {
        option,
        choice,
        on,
        expect,
        reveal,
        target,
        ..
    } = existing
    else {
        return Err(RuleEditorError::NotEditable.into());
    };
    if target.has_semantics() {
        return Err(RuleEditorError::NotEditable.into());
    }
    let edited = Rule::Css {
        id: rule_id.to_owned(),
        label: rule.label,
        option: option.clone(),
        choice: choice.clone(),
        on: on.clone(),
        expect: *expect,
        reveal: *reveal,
        target: Target {
            css: rule.selector,
            aria_label: None,
            role: None,
            href: None,
            text: None,
            closest: None,
            has: None,
            any_of: Vec::new(),
        },
        declarations: rule.declarations,
    };
    Ok(recipes.update_made_rule(recipe_id, edited)?.id)
}

#[tauri::command]
pub async fn rule_editor_add(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    entitlement: State<'_, crate::entitlement::Entitlement>,
    site_url: String,
    draft: Draft,
) -> Result<String> {
    let recipe_id = add(&recipes, &site_url, &draft, entitlement.is_pro())?;
    reload_script(&app, &library, &recipes)?;
    Ok(recipe_id)
}

#[tauri::command]
pub async fn rule_editor_update(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    recipe_id: String,
    rule_id: String,
    draft: Draft,
) -> Result<String> {
    let recipe_id = update(&recipes, &recipe_id, &rule_id, &draft)?;
    reload_script(&app, &library, &recipes)?;
    Ok(recipe_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(selector: &str, declarations: &[(&str, &str)]) -> Draft {
        Draft {
            label: "Quieter header".to_owned(),
            selector: selector.to_owned(),
            declarations: declarations
                .iter()
                .map(|(property, value)| Declaration {
                    property: (*property).to_owned(),
                    value: (*value).to_owned(),
                })
                .collect(),
        }
    }

    #[test]
    fn a_valid_draft_normalizes_property_names_and_values() {
        let checked = check(&draft(" .header ", &[(" Opacity ", " 0.5 ")])).expect("valid");
        assert_eq!(checked.selector, ".header");
        assert_eq!(
            checked.declarations.get("opacity").map(String::as_str),
            Some("0.5")
        );
    }

    #[test]
    fn a_property_given_twice_is_refused() {
        let error = check(&draft(".a", &[("display", "none"), ("Display", "block")]));
        assert_eq!(error.err(), Some(RuleEditorError::PropertyRepeated));
    }

    #[test]
    fn a_rule_that_hides_the_whole_page_is_refused() {
        let error = check(&draft("body", &[("display", "none")]));
        assert_eq!(error.err(), Some(RuleEditorError::PageHidden));
    }

    #[test]
    fn restyling_the_whole_page_is_allowed() {
        assert!(check(&draft("body", &[("opacity", "0.9")])).is_ok());
    }

    #[test]
    fn an_unknown_property_is_refused() {
        let error = check(&draft(".a", &[("background-image", "none")]));
        assert_eq!(error.err(), Some(RuleEditorError::PropertyUnknown));
    }

    #[test]
    fn a_url_in_a_value_is_refused() {
        let error = check(&draft(".a", &[("filter", "url(x)")]));
        assert_eq!(error.err(), Some(RuleEditorError::ValueInvalid));
    }
}
