//! Converts bounded, local `.user.js` source into a personal recipe for explicit review.
use serde::Serialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::schema::{Recipe, SCHEMA_VERSION, current_platform_tag};

const MAX_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Kept,
    Dropped,
    Warning,
}

#[derive(Debug, Clone, Serialize)]
pub struct Line {
    pub status: Status,
    pub text: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversion {
    pub import_id: Uuid,
    pub recipe: Option<Value>,
    pub report: Vec<Line>,
    pub findings: Vec<super::script_policy::Finding>,
}

fn entry(report: &mut Vec<Line>, status: Status, text: impl Into<String>) {
    report.push(Line {
        status,
        text: text.into(),
    });
}

pub fn convert(source: &str, is_taken: impl Fn(&str) -> bool) -> Conversion {
    if source.len() > MAX_BYTES {
        let mut report = Vec::new();
        entry(
            &mut report,
            Status::Dropped,
            "Script exceeds the 256 KB import limit.",
        );
        return Conversion {
            import_id: Uuid::new_v4(),
            recipe: None,
            report,
            findings: Vec::new(),
        };
    }
    let mut report = Vec::new();
    match build(source, &is_taken, &mut report) {
        Ok((recipe, code)) => Conversion {
            import_id: Uuid::new_v4(),
            recipe: Some(recipe),
            report,
            findings: super::script_policy::scan(&code),
        },
        Err(reason) => {
            entry(&mut report, Status::Dropped, reason);
            Conversion {
                import_id: Uuid::new_v4(),
                recipe: None,
                report,
                findings: Vec::new(),
            }
        }
    }
}

fn build(
    source: &str,
    is_taken: &dyn Fn(&str) -> bool,
    report: &mut Vec<Line>,
) -> Result<(Value, String), String> {
    let start = source
        .find("==UserScript==")
        .ok_or("Missing ==UserScript== metadata block.")?;
    let end = source[start + 14..]
        .find("==/UserScript==")
        .map(|i| start + 14 + i)
        .ok_or("Unclosed ==UserScript== metadata block.")?;
    let header = &source[start + 14..end];
    let mut name = None;
    let mut version = None;
    let mut description = None;
    let mut matches = Vec::new();
    let mut has_exclude = false;
    let mut grants = Vec::new();
    for raw in header.lines() {
        let line = raw
            .trim()
            .trim_start_matches("//")
            .trim()
            .trim_start_matches('*')
            .trim();
        let Some((key, value)) = line
            .strip_prefix('@')
            .and_then(|s| s.split_once(char::is_whitespace))
        else {
            continue;
        };
        let value = value.trim();
        match key {
            "name" => name = Some(value.to_owned()),
            "version" => version = Some(value.to_owned()),
            "description" => description = Some(value.to_owned()),
            "match" | "include" => matches.push(map_pattern(value)?),
            "exclude" => has_exclude = true,
            "require" | "updateURL" | "downloadURL" | "connect" | "resource" => {
                return Err(format!(
                    "@{key} is unsupported because it could fetch remote code or communicate outside the page."
                ));
            }
            "grant" => grants.push(value.to_owned()),
            "run-at" => {
                if value != "document-end" && value != "document-idle" {
                    return Err(format!(
                        "Unsupported @run-at {value}; this reader runs scripts after DOMContentLoaded."
                    ));
                }
            }
            _ => entry(
                report,
                Status::Dropped,
                format!("Unsupported metadata @{key} was ignored."),
            ),
        }
    }
    let name = name
        .filter(|s| !s.is_empty())
        .ok_or("Metadata is missing @name.")?;
    if matches.is_empty() {
        return Err("Metadata needs at least one supported @match or @include.".into());
    }
    if has_exclude {
        return Err("@exclude cannot be represented safely; import refused rather than broaden the script scope.".into());
    }
    if grants.iter().any(|grant| grant != "none") {
        return Err("Only @grant none is supported; privileged grants are refused.".into());
    }
    if grants.iter().filter(|g| g.as_str() == "none").count() > 1 {
        entry(
            report,
            Status::Dropped,
            "Duplicate @grant none entries were collapsed.",
        );
    }
    if source
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .any(|word| word == "unsafeWindow")
    {
        return Err(
            "unsafeWindow use is refused because it escapes the isolated page-script boundary."
                .into(),
        );
    }
    for needle in ["GM_xmlhttpRequest", "GM.xmlHttpRequest", "GM_openInTab"] {
        if source.contains(needle) {
            return Err(format!(
                "Use of {needle} is not supported and the import was refused."
            ));
        }
    }
    matches.sort();
    matches.dedup();
    let slug = name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>();
    let slug = slug
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let base = format!(
        "custom.{}",
        if slug.is_empty() { "userscript" } else { &slug }
    );
    let mut id = base.clone();
    let mut suffix = 2;
    while is_taken(&id) {
        id = format!("{base}-{suffix}");
        suffix += 1;
    }
    let script = source.split("==/UserScript==").nth(1).unwrap_or("").trim();
    if script.is_empty() {
        return Err("The userscript has no code after its metadata block.".into());
    }
    let rule = json!({ "id":"userscript", "label":name, "type":"script", "code":script });
    let mut recipe = json!({ "schema":SCHEMA_VERSION, "id":id, "name":name, "version":version.unwrap_or_else(|| "1.0.0".into()), "origin":"user", "tags":[current_platform_tag()], "match":matches, "rules":[rule] });
    if let Some(description) = description {
        recipe["meta"] = json!({"summary": description.chars().take(140).collect::<String>()});
    }
    Recipe::parse(&recipe.to_string())
        .map_err(|e| format!("Recipe validation refused the script: {e}"))?;
    entry(
        report,
        Status::Kept,
        format!(
            "{}: personal script; review its complete code and powers before saving.",
            name
        ),
    );
    entry(
        report,
        Status::Warning,
        "The script is not run or sent to an assistant during import; saving accepts this personal code.",
    );
    Ok((recipe, script.to_owned()))
}

fn map_pattern(value: &str) -> Result<String, String> {
    if value.contains("/")
        && !(value.starts_with("http://")
            || value.starts_with("https://")
            || value.starts_with("*://"))
    {
        return Err(format!(
            "Regex or unsupported @include pattern '{value}' cannot be mapped safely."
        ));
    }
    let pattern = match value {
        "*" => return Err("A global userscript pattern is too broad to import.".into()),
        _ => value.to_owned(),
    };
    super::matcher::Matcher::parse(&pattern)
        .map_err(|_| format!("Unsupported or unsafe userscript URL pattern '{value}'."))?;
    Ok(pattern)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maps_match_and_include_and_builds_one_personal_script() {
        let src = "// ==UserScript==\n// @name Sample\n// @match https://example.com/*\n// @include https://sub.example.com/*\n// @grant none\n// ==/UserScript==\nconst x = 1;";
        let result = convert(src, |_| false);
        let recipe = result
            .recipe
            .unwrap_or_else(|| panic!("{:?}", result.report));
        assert_eq!(recipe["origin"], "user");
        assert_eq!(recipe["rules"].as_array().unwrap().len(), 1);
        assert_eq!(recipe["match"].as_array().unwrap().len(), 2);
    }
    #[test]
    fn refuses_exclusions_grants_regex_includes_and_unsafe_window() {
        for (metadata, code) in [
            ("@exclude https://example.com/*", "x"),
            ("@grant GM_xmlhttpRequest", "x"),
            ("@include /example/", "x"),
            ("@grant none", "unsafeWindow.document"),
        ] {
            let src = format!(
                "// ==UserScript==\n// @name Test\n// @match https://example.com/*\n// {metadata}\n// ==/UserScript==\n{code}"
            );
            assert!(
                convert(&src, |_| false).recipe.is_none(),
                "{metadata} {code}"
            );
        }
    }

    #[test]
    fn refuses_oversized_source_with_a_report() {
        let result = convert(&"x".repeat(MAX_BYTES + 1), |_| false);
        assert!(result.recipe.is_none());
        assert!(result.report[0].text.contains("256 KB"));
    }
}
