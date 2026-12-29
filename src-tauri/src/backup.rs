//! Versioned, local-only backup archive validation. The archive carries only user-owned data;
//! runtime state, credentials and webview storage are never part of this format.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;
use uuid::Uuid;

use crate::{
    collectors::Collectors,
    error::{Error, Result},
    library::Library,
    profiles::Profiles,
    recipes::Recipes,
};

pub const FORMAT_VERSION: u32 = 1;
pub const MAX_ARCHIVE_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    Library,
    Recipes,
    Collectors,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Archive {
    pub format_version: u32,
    pub schema_version: u32,
    pub profile_scope: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipes: Option<Vec<Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collectors: Option<Vec<Value>>,
}

impl Archive {
    pub fn parse(text: &str) -> Result<Self> {
        if text.len() > MAX_ARCHIVE_BYTES {
            return Err(invalid("archive exceeds the 16 MiB size limit"));
        }
        let archive: Self =
            serde_json::from_str(text).map_err(|_| invalid("archive is not valid backup JSON"))?;
        if archive.format_version != FORMAT_VERSION || archive.schema_version != FORMAT_VERSION {
            return Err(invalid("archive format or schema version is not supported"));
        }
        if archive.library.is_none() && archive.recipes.is_none() && archive.collectors.is_none() {
            return Err(invalid("archive contains no selected data categories"));
        }
        if let Some(value) = &archive.library {
            Library::validate_backup(value)
                .map_err(|_| invalid("library settings failed validation"))?;
        }
        if let Some(recipes) = &archive.recipes {
            validate_ids(recipes, "recipe")?;
            for recipe in recipes {
                reject_private_fields(recipe)?;
                let parsed = crate::recipes::parse_backup(&recipe.to_string())
                    .map_err(|_| invalid("a recipe failed validation"))?;
                if parsed.id != recipe["id"].as_str().unwrap_or_default() {
                    return Err(invalid("a recipe id does not match its validated contents"));
                }
            }
        }
        if let Some(collectors) = &archive.collectors {
            validate_ids(collectors, "collector")?;
            for collector in collectors {
                reject_private_fields(collector)?;
                let parsed = crate::collectors::schema::Collector::parse(&collector.to_string())
                    .map_err(|_| invalid("a collector failed validation"))?;
                if !parsed.is_local() {
                    return Err(invalid("only local collectors can be restored"));
                }
            }
        }
        Ok(archive)
    }

    pub fn categories(&self) -> Vec<Category> {
        let mut categories = Vec::with_capacity(3);
        if self.library.is_some() {
            categories.push(Category::Library);
        }
        if self.recipes.is_some() {
            categories.push(Category::Recipes);
        }
        if self.collectors.is_some() {
            categories.push(Category::Collectors);
        }
        categories
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub categories: Vec<Category>,
    pub library_settings_conflict: bool,
    pub recipe_conflicts: Vec<String>,
    pub collector_conflicts: Vec<String>,
}

#[tauri::command]
pub fn data_backup_export(
    categories: Vec<Category>,
    profiles: State<'_, Profiles>,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    collectors: State<'_, Collectors>,
) -> Result<String> {
    let selected: HashSet<_> = categories.into_iter().collect();

    if selected.is_empty() {
        return Err(invalid("select at least one data category"));
    }
    let archive = Archive {
        format_version: FORMAT_VERSION,
        schema_version: FORMAT_VERSION,
        profile_scope: profiles.active()?,
        library: selected
            .contains(&Category::Library)
            .then(|| library.backup_data())
            .transpose()?,
        recipes: selected
            .contains(&Category::Recipes)
            .then(|| {
                recipes
                    .all()
                    .iter()
                    .map(serde_json::to_value)
                    .collect::<std::result::Result<Vec<_>, _>>()
            })
            .transpose()?,
        collectors: selected
            .contains(&Category::Collectors)
            .then(|| {
                collectors
                    .store()
                    .defs()?
                    .iter()
                    .map(|definition| serde_json::from_str(definition).map_err(Error::from))
                    .collect::<Result<Vec<_>>>()
            })
            .transpose()?,
    };
    let json = serde_json::to_string_pretty(&archive)?;
    if json.len() > MAX_ARCHIVE_BYTES {
        return Err(invalid("selected data exceeds the 16 MiB backup limit"));
    }
    Archive::parse(&json)?;
    Ok(json)
}

#[tauri::command]
pub fn data_backup_preview(
    text: String,
    recipes: State<'_, Recipes>,
    collectors: State<'_, Collectors>,
) -> Result<Preview> {
    let archive = Archive::parse(&text)?;
    let recipe_ids: HashSet<_> = recipes.all().into_iter().map(|recipe| recipe.id).collect();
    let collector_ids: HashSet<_> = collectors
        .store()
        .defs()?
        .iter()
        .filter_map(|definition| {
            serde_json::from_str::<Value>(definition)
                .ok()?
                .get("id")?
                .as_str()
                .map(str::to_owned)
        })
        .collect();
    Ok(preview(&archive, &recipe_ids, &collector_ids))
}

fn preview(
    archive: &Archive,
    recipe_ids: &HashSet<String>,
    collector_ids: &HashSet<String>,
) -> Preview {
    Preview {
        library_settings_conflict: archive.library.is_some(),
        categories: archive.categories(),
        recipe_conflicts: archive
            .recipes
            .as_deref()
            .unwrap_or_default()
            .iter()
            .filter_map(|recipe| recipe.get("id")?.as_str())
            .filter(|id| recipe_ids.contains(*id))
            .map(str::to_owned)
            .collect(),
        collector_conflicts: archive
            .collectors
            .as_deref()
            .unwrap_or_default()
            .iter()
            .filter_map(|collector| collector.get("id")?.as_str())
            .filter(|id| collector_ids.contains(*id))
            .map(str::to_owned)
            .collect(),
    }
}
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConflictAction {
    Replace,
    KeepBoth,
    Skip,
    Abort,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictResolution {
    pub category: Category,
    pub id: String,
    pub action: ConflictAction,
}

#[tauri::command]
pub fn data_backup_restore(
    text: String,
    resolutions: Vec<ConflictResolution>,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    collectors: State<'_, Collectors>,
    entitlement: State<'_, crate::entitlement::Entitlement>,
) -> Result<()> {
    let archive = Archive::parse(&text)?;
    let pro = entitlement.is_pro();
    let has_collector_data = archive.collectors.is_some();
    let choices: std::collections::HashMap<_, _> = resolutions
        .into_iter()
        .map(|choice| ((choice.category, choice.id.clone()), choice.action))
        .collect();
    let original_library = library.backup_data()?;
    let original_recipes = recipes.all();
    let original_collector_defs = collectors.store().defs()?;

    let mut used_recipe_ids = recipe_ids(&original_recipes);
    let archived_recipe_ids = value_ids(archive.recipes.as_deref());
    let archived_collector_ids = value_ids(archive.collectors.as_deref());
    let mut incoming_recipes = Vec::new();
    for value in archive.recipes.unwrap_or_default() {
        let mut recipe = crate::recipes::parse_backup(&value.to_string())
            .map_err(|_| invalid("a recipe failed validation"))?;
        if used_recipe_ids.contains(&recipe.id) {
            match resolution(&choices, Category::Recipes, &recipe.id)? {
                ConflictAction::Replace => {}
                ConflictAction::Skip => continue,
                ConflictAction::Abort => return Err(invalid("restore was canceled")),
                ConflictAction::KeepBoth => {
                    recipe.id = unique_id(&recipe.id, "-backup-", |id| {
                        used_recipe_ids.contains(id) || archived_recipe_ids.contains(id)
                    });
                    recipe = crate::recipes::parse_backup(&serde_json::to_string(&recipe)?)
                        .map_err(|_| invalid("a recipe id could not be made unique"))?;
                }
            }
        }
        used_recipe_ids.insert(recipe.id.clone());
        incoming_recipes.push(recipe);
    }

    let mut collector_defs: std::collections::BTreeMap<String, String> = original_collector_defs
        .iter()
        .filter_map(|json| {
            let value: Value = serde_json::from_str(json).ok()?;
            Some((value.get("id")?.as_str()?.to_owned(), json.clone()))
        })
        .collect();
    for value in archive.collectors.unwrap_or_default() {
        let mut collector = crate::collectors::schema::Collector::parse(&value.to_string())
            .map_err(|_| invalid("a collector failed validation"))?;
        if collector_defs.contains_key(&collector.id) {
            match resolution(&choices, Category::Collectors, &collector.id)? {
                ConflictAction::Replace => {}
                ConflictAction::Skip => continue,
                ConflictAction::Abort => return Err(invalid("restore was canceled")),
                ConflictAction::KeepBoth => {
                    collector.id = unique_id(&collector.id, "-backup-", |id| {
                        collector_defs.contains_key(id) || archived_collector_ids.contains(id)
                    });
                    collector = crate::collectors::schema::Collector::parse(
                        &serde_json::to_string(&collector)?,
                    )
                    .map_err(|_| invalid("a collector id could not be made unique"))?;
                }
            }
        }
        collector_defs.insert(collector.id.clone(), serde_json::to_string(&collector)?);
    }
    let mut restore_library = false;
    if archive.library.is_some() {
        match resolution(&choices, Category::Library, "library-settings")? {
            ConflictAction::Replace => restore_library = true,
            ConflictAction::Skip => {}
            ConflictAction::Abort => return Err(invalid("restore was canceled")),
            ConflictAction::KeepBoth => {
                return Err(invalid("library settings cannot be kept twice"));
            }
        }
    }

    let apply = (|| {
        recipes.install_backup(&incoming_recipes, pro)?;
        if restore_library && let Some(value) = &archive.library {
            library.restore_backup(value)?;
        }
        if has_collector_data {
            collectors.replace_backup_defs(
                &collector_defs
                    .into_iter()
                    .collect::<Vec<(String, String)>>(),
            )?;
        }
        Ok(())
    })();
    if let Err(error) = apply {
        let mut rollback_errors = Vec::new();
        if restore_library && let Err(rollback) = library.restore_backup(&original_library) {
            rollback_errors.push(rollback.to_string());
        }
        if has_collector_data {
            let definitions = original_collector_defs
                .iter()
                .filter_map(|json| {
                    let value: Value = serde_json::from_str(json).ok()?;
                    Some((value.get("id")?.as_str()?.to_owned(), json.clone()))
                })
                .collect::<Vec<_>>();
            if let Err(rollback) = collectors.replace_backup_defs(&definitions) {
                rollback_errors.push(rollback.to_string());
            }
        }
        if !incoming_recipes.is_empty()
            && let Err(rollback) = restore_recipes(&recipes, &original_recipes)
        {
            rollback_errors.push(rollback.to_string());
        }
        if rollback_errors.is_empty() {
            return Err(error);
        }
        return Err(invalid(&format!(
            "restore failed and rollback was incomplete: {}",
            rollback_errors.join("; ")
        )));
    }
    Ok(())
}

fn resolution(
    choices: &std::collections::HashMap<(Category, String), ConflictAction>,
    category: Category,
    id: &str,
) -> Result<ConflictAction> {
    choices
        .get(&(category, id.to_owned()))
        .copied()
        .ok_or_else(|| {
            invalid(&format!(
                "choose how to resolve the {category:?} conflict for {id}"
            ))
        })
}

fn recipe_ids(recipes: &[crate::recipes::Recipe]) -> HashSet<String> {
    recipes.iter().map(|recipe| recipe.id.clone()).collect()
}

fn value_ids(values: Option<&[Value]>) -> HashSet<String> {
    values
        .unwrap_or_default()
        .iter()
        .filter_map(|value| value.get("id")?.as_str())
        .map(str::to_owned)
        .collect()
}

/// A free name for a second copy of `id`. An id later in the same archive is taken too, or its
/// turn would raise a conflict the preview never showed.
fn unique_id(id: &str, suffix: &str, taken: impl Fn(&str) -> bool) -> String {
    (1..)
        .map(|number| format!("{id}{suffix}{number}"))
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| format!("{id}{suffix}copy"))
}

fn restore_recipes(recipes: &Recipes, original: &[crate::recipes::Recipe]) -> Result<()> {
    let originals = recipe_ids(original);
    for recipe in recipes.all() {
        if !originals.contains(&recipe.id) {
            recipes.remove_backup(&recipe.id)?;
        }
    }
    for recipe in original {
        recipes.restore_original(recipe)?;
    }
    Ok(())
}

fn validate_ids(entries: &[Value], kind: &str) -> Result<()> {
    let mut ids = HashSet::with_capacity(entries.len());
    for entry in entries {
        let id = entry
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
            .ok_or_else(|| invalid(&format!("every {kind} must have a non-empty id")))?;
        if !ids.insert(id) {
            return Err(invalid(&format!("duplicate {kind} id: {id}")));
        }
    }
    Ok(())
}

const USER_KEYED_FIELDS: &[&str] = &["context", "extract", "declarations"];
const PRIVATE_KEY_PARTS: &[&str] = &[
    "password",
    "vault",
    "apikey",
    "secret",
    "cookie",
    "sitedata",
    "sitestorage",
    "webviewstorage",
    "purchase",
    "usage",
    "settingslock",
    "sink",
    "outbox",
];

fn reject_private_fields(value: &Value) -> Result<()> {
    match value {
        Value::Object(object) => {
            for (key, nested) in object {
                if USER_KEYED_FIELDS.contains(&key.as_str())
                    && let Value::Object(entries) = nested
                {
                    for entry in entries.values() {
                        reject_private_fields(entry)?;
                    }
                    continue;
                }
                if is_private_key(key) {
                    return Err(invalid(&format!(
                        "archive contains excluded private or device-wide data: {key}"
                    )));
                }
                reject_private_fields(nested)?;
            }
        }
        Value::Array(values) => {
            for nested in values {
                reject_private_fields(nested)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn is_private_key(key: &str) -> bool {
    let normalized = key
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect::<String>();
    PRIVATE_KEY_PARTS
        .iter()
        .any(|private| normalized.contains(private))
}

fn invalid(message: &str) -> Error {
    Error::Import(message.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn archive(recipes: &str) -> String {
        format!(
            r#"{{"formatVersion":1,"schemaVersion":1,"profileScope":"{}","recipes":{recipes}}}"#,
            Uuid::nil()
        )
    }

    #[test]
    fn parses_selected_categories_and_metadata() {
        let parsed = Archive::parse(&archive("[]")).unwrap();
        assert_eq!(parsed.profile_scope, Uuid::nil());
        let encoded = serde_json::to_string(&parsed).unwrap();
        let decoded = Archive::parse(&encoded).unwrap();
        assert_eq!(decoded.profile_scope, parsed.profile_scope);
        assert_eq!(decoded.categories(), parsed.categories());
    }

    #[test]
    fn rejects_duplicate_and_missing_ids() {
        assert!(Archive::parse(&archive(r#"[{"id":"custom.a"},{"id":"custom.a"}]"#)).is_err());
        assert!(Archive::parse(&archive(r#"[{}]"#)).is_err());
    }

    #[test]
    fn a_second_copy_never_takes_the_id_of_another_archived_entry() {
        let archived = value_ids(Some(&[
            serde_json::json!({"id": "custom.a"}),
            serde_json::json!({"id": "custom.a-backup-1"}),
        ]));
        assert_eq!(
            unique_id("custom.a", "-backup-", |id| archived.contains(id)),
            "custom.a-backup-2"
        );
    }

    #[test]
    fn preview_lists_conflicts_and_requires_explicit_resolution() {
        let archive = Archive {
            format_version: FORMAT_VERSION,
            schema_version: FORMAT_VERSION,
            profile_scope: Uuid::nil(),
            library: Some(serde_json::json!({})),
            recipes: Some(vec![serde_json::json!({"id": "custom.same"})]),
            collectors: Some(vec![serde_json::json!({"id": "local.same"})]),
        };
        let existing_recipes = HashSet::from(["custom.same".to_owned()]);
        let existing_collectors = HashSet::from(["local.same".to_owned()]);
        let preview = preview(&archive, &existing_recipes, &existing_collectors);
        assert!(preview.library_settings_conflict);
        assert_eq!(preview.recipe_conflicts, vec!["custom.same"]);
        assert_eq!(preview.collector_conflicts, vec!["local.same"]);

        let choices = std::collections::HashMap::new();
        assert!(resolution(&choices, Category::Recipes, "custom.same").is_err());
    }

    #[test]
    fn rejects_invalid_recipe_and_collector_payloads() {
        assert!(Archive::parse(&archive(r#"[{"id":"custom.bad"}]"#)).is_err());
        let invalid_collector = format!(
            r#"{{"formatVersion":1,"schemaVersion":1,"profileScope":"{}","collectors":[{{"id":"local.bad"}}]}}"#,
            Uuid::nil()
        );
        assert!(Archive::parse(&invalid_collector).is_err());
    }

    #[test]
    fn rejects_malformed_and_unsupported_archives() {
        assert!(Archive::parse("not json").is_err());
        assert!(
            Archive::parse(&archive("[]").replace("\"schemaVersion\":1", "\"schemaVersion\":9"))
                .is_err()
        );
        assert!(Archive::parse(&format!("{{\"formatVersion\":2,\"schemaVersion\":1,\"profileScope\":\"{}\",\"recipes\":[]}}", Uuid::nil())).is_err());
    }

    #[test]
    fn rejects_credentials_cookies_and_device_usage_state() {
        for field in [
            "apiKey",
            "passwordsVault",
            "cookies",
            "siteStorage",
            "purchases",
            "usageLock",
        ] {
            let value = format!(
                "{{\"formatVersion\":1,\"schemaVersion\":1,\"profileScope\":\"{}\",\"library\":{{\"{field}\":\"never\"}}}}",
                Uuid::nil()
            );
            assert!(Archive::parse(&value).is_err(), "{field}");
        }
    }

    #[test]
    fn accepts_library_keys_and_domains_that_contain_private_words() {
        let value = format!(
            r#"{{"formatVersion":1,"schemaVersion":1,"profileScope":"{}","library":{{"cookieNotices":false,"pageZooms":{{"1password.com":100}}}}}}"#,
            Uuid::nil()
        );
        assert!(Archive::parse(&value).is_ok());
    }

    #[test]
    fn reads_user_keyed_map_entries_without_scanning_their_names() {
        assert!(reject_private_fields(&serde_json::json!({"extract": {"disk_usage": {}}})).is_ok());
        assert!(
            reject_private_fields(&serde_json::json!({"extract": {"price": {"cookies": 1}}}))
                .is_err()
        );
    }

    #[test]
    fn rejects_oversized_archives() {
        assert!(Archive::parse(&" ".repeat(MAX_ARCHIVE_BYTES + 1)).is_err());
    }
}
