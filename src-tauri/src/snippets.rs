//! Text snippets. The page script expands typed triggers in the top frame of pages the user allowed;
//! `snippet_insert` puts one snippet into the focused (or last focused) field from Page tools. Both run `snippets.js`,
//! and the site never receives the snippet list: triggers are compiled into the document-start
//! script as a closure argument, and insertion is a one-off evaluation that checks the page origin.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use tauri_plugin_siteview::{EvaluateRequest, SiteviewExt};

use crate::error::{Error, Result};
use crate::fill;
use crate::library::{Library, Snippet};
use crate::recipes::Recipes;

const SNIPPET_SCRIPT: &str = include_str!("snippets.js");

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TriggerEntry<'a> {
    trigger: &'a str,
    text: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PageConfig<'a> {
    triggers: Vec<TriggerEntry<'a>>,
    sites: &'a BTreeMap<String, bool>,
    global: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InsertConfig<'a> {
    mode: &'static str,
    origin: &'a str,
    text: &'a str,
}

/// What came of an insert, so the shell can tell the reader what would help.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SnippetInsert {
    Inserted,
    /// No eligible field is focused, or was focused last.
    NoField,
    /// Not an https page of a normal site: nothing is ever inserted here.
    UnsupportedPage,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct InsertAnswer {
    inserted: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnippetSettings {
    pub snippets: Vec<Snippet>,
    pub triggers: bool,
    pub trigger_sites: BTreeMap<String, bool>,
}

/// The document-start script that expands typed triggers. Snippets without a trigger never reach
/// the page. An empty script when the configuration cannot be encoded, so the other parts of the
/// composed page script still run.
pub(crate) fn page_script(
    snippets: &[Snippet],
    global: bool,
    sites: &BTreeMap<String, bool>,
) -> String {
    let triggers = snippets
        .iter()
        .filter_map(|snippet| {
            snippet.trigger.as_deref().map(|trigger| TriggerEntry {
                trigger,
                text: &snippet.text,
            })
        })
        .collect();
    let config = PageConfig {
        triggers,
        sites,
        global,
    };
    serde_json::to_string(&config)
        .map(|config| format!("({SNIPPET_SCRIPT})({config});"))
        .unwrap_or_default()
}

fn insert_script(origin: &str, text: &str) -> Result<String> {
    let config = serde_json::to_string(&InsertConfig {
        mode: "insert",
        origin,
        text,
    })
    .map_err(|_| Error::InvalidSnippet("the snippet could not be encoded"))?;
    Ok(format!("({SNIPPET_SCRIPT})({config});"))
}

#[tauri::command]
pub fn snippet_settings(library: State<'_, Library>) -> Result<SnippetSettings> {
    Ok(SnippetSettings {
        snippets: library.snippets()?,
        triggers: library.snippet_triggers()?,
        trigger_sites: library.snippet_trigger_sites()?,
    })
}

#[tauri::command(async)]
pub fn snippet_save(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    snippet: Snippet,
) -> Result<Snippet> {
    let saved = library.save_snippet(snippet)?;
    crate::commands::reload_script(&app, &library, &recipes)?;
    Ok(saved)
}

#[tauri::command(async)]
pub fn snippet_delete(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    id: String,
) -> Result<()> {
    library.delete_snippet(&id)?;
    crate::commands::reload_script(&app, &library, &recipes)
}

#[tauri::command(async)]
pub fn snippet_set_triggers(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    enabled: bool,
) -> Result<()> {
    library.set_snippet_triggers(enabled)?;
    crate::commands::reload_script(&app, &library, &recipes)
}

#[tauri::command(async)]
pub fn snippet_set_trigger_site(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    site: String,
    enabled: Option<bool>,
) -> Result<()> {
    library.set_snippet_trigger_site(&site, enabled)?;
    crate::commands::reload_script(&app, &library, &recipes)
}

/// Inserts a snippet into the focused field of the page at `url`, or into the one focused last;
/// the page's own script decides the field.
#[tauri::command]
pub async fn snippet_insert(
    app: AppHandle,
    library: State<'_, Library>,
    url: String,
    id: String,
) -> Result<SnippetInsert> {
    let Some(page) = fill::page_origin(&url) else {
        return Ok(SnippetInsert::UnsupportedPage);
    };
    let snippet = library
        .snippets()?
        .into_iter()
        .find(|snippet| snippet.id == id)
        .ok_or(Error::UnknownSnippet)?;
    let script = insert_script(&page.origin, &snippet.text)?;
    let json = app.siteview().evaluate(EvaluateRequest {
        script,
        page_world: false,
    })?;
    let inserted = serde_json::from_str::<InsertAnswer>(&json).is_ok_and(|answer| answer.inserted);
    Ok(if inserted {
        SnippetInsert::Inserted
    } else {
        SnippetInsert::NoField
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snippet(name: &str, trigger: Option<&str>, text: &str) -> Snippet {
        Snippet {
            id: name.to_owned(),
            name: name.to_owned(),
            trigger: trigger.map(str::to_owned),
            text: text.to_owned(),
        }
    }

    #[test]
    fn page_script_leaves_out_snippets_without_a_trigger() {
        let snippets = [
            snippet("Sign-off", Some(";sig"), "Thanks, Ana"),
            snippet("Address", None, "221B Example Street"),
        ];
        let script = page_script(&snippets, true, &BTreeMap::new());
        assert!(script.contains("Thanks, Ana"));
        assert!(!script.contains("221B Example Street"));
    }

    #[test]
    fn insert_script_keeps_text_as_one_json_string() {
        let script = insert_script("https://example.com", "a\"); alert(1); (\"").unwrap();
        assert!(script.contains(r#""text":"a\"); alert(1); (\"""#));
    }
}
