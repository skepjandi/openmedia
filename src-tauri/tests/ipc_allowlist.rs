//! The IPC allowlist. App commands (`vault_*`, `ai_set_key`, ...) are reachable only from the `main`
//! webview. Site views are child webviews that must never receive a capability, so these files are
//! the whole boundary: a capability that names another webview, grants `remote`, or hands the
//! plugin's page-facing commands to the shell breaks it.

use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};

const CAPABILITY_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/capabilities");
const SITEVIEW_DEFAULT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/plugins/tauri-plugin-siteview/permissions/default.toml"
);

/// Siteview commands the shell's default set must never grant. `open` would skip the recipe script
/// the app attaches; the rest take page-supplied scripts or arbitrary URLs.
const SITE_ONLY_COMMANDS: &[&str] = &[
    "open",
    "set-document-start-script",
    "set-content-rule-lists",
    "fetch-favicon",
];

fn capabilities() -> Vec<(PathBuf, Value)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(CAPABILITY_DIR).expect("capabilities directory is readable") {
        let path = entry.expect("capabilities entry is readable").path();
        if path.extension().is_some_and(|ext| ext == "json") {
            let text = fs::read_to_string(&path).expect("capability file is readable");
            let value = serde_json::from_str(&text).expect("capability file is JSON");
            found.push((path, value));
        }
    }
    assert!(!found.is_empty(), "no capability files found");
    found
}

fn strings<'a>(value: &'a Value, key: &str) -> Vec<&'a str> {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

#[test]
fn capabilities_name_only_the_main_webview() {
    for (path, capability) in capabilities() {
        assert_eq!(
            capability.get("webviews"),
            Some(&json!(["main"])),
            "{} must target only the main webview",
            path.display()
        );
        assert!(
            capability.get("remote").is_none(),
            "{} must not grant remote origins",
            path.display()
        );
        assert!(
            !strings(&capability, "windows").contains(&"*"),
            "{} must not apply to every window",
            path.display()
        );
    }
}

#[test]
fn siteview_default_set_omits_page_facing_commands() {
    let text =
        fs::read_to_string(SITEVIEW_DEFAULT).expect("siteview default permissions are readable");
    let manifest: toml::Table =
        toml::from_str(&text).expect("siteview default permissions are TOML");
    let granted = manifest["default"]["permissions"]
        .as_array()
        .expect("siteview default set lists permissions");
    for command in SITE_ONLY_COMMANDS {
        let identifier = format!("allow-{command}");
        assert!(
            !granted
                .iter()
                .any(|item| item.as_str() == Some(identifier.as_str())),
            "siteview:default must not grant {identifier}"
        );
    }
}

#[test]
fn capabilities_do_not_grant_page_facing_siteview_commands() {
    for (path, capability) in capabilities() {
        for permission in strings(&capability, "permissions") {
            let Some(name) = permission.strip_prefix("siteview:") else {
                continue;
            };
            let forbidden = SITE_ONLY_COMMANDS
                .iter()
                .any(|command| name == *command || name == format!("allow-{command}"));
            assert!(!forbidden, "{} grants {permission}", path.display());
        }
    }
}
