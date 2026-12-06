use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_HTML_BYTES: usize = 64 * 1024;
pub const MAX_CSS_BYTES: usize = 32 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Dashboard {
    pub schema: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    pub collectors: Vec<String>,
    pub html: String,
    pub css: String,
    #[serde(default)]
    pub meta: Meta,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Meta {
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub homepage: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Official,
    Community,
    Local,
}

impl Dashboard {
    pub fn parse(json: &str) -> crate::error::Result<Self> {
        let dashboard: Self = serde_json::from_str(json).map_err(|error| {
            crate::error::Error::Collector(format!("invalid dashboard: {error}"))
        })?;
        super::validate::validate(&dashboard)?;
        Ok(dashboard)
    }
}
