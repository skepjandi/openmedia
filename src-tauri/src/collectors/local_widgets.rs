//! Definitions for widgets whose values do not come from a collector.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

const SCHEMA: u32 = 1;
const MAX_NAME: usize = 40;
const MAX_LABEL: usize = 60;
const MAX_ITEMS: usize = 8;
const MAX_COUNTERS: usize = 3;
const MAX_COUNTER_STEP: i64 = 1_000_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResetEvery {
    #[default]
    Never,
    Day,
    Week,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum LocalWidget {
    Countdown {
        schema: u32,
        id: String,
        name: String,
        label: String,
        target: String,
        #[serde(default = "yes")]
        show_days: bool,
        #[serde(default)]
        show_time: bool,
    },
    Counter {
        schema: u32,
        id: String,
        name: String,
        counters: Vec<Counter>,
        #[serde(default)]
        reset_every: ResetEvery,
        /// Buttons on the home-screen widget; off makes it display-only.
        #[serde(default = "yes")]
        interactive: bool,
    },
    Checklist {
        schema: u32,
        id: String,
        name: String,
        items: Vec<ChecklistItem>,
        #[serde(default)]
        reset_every: ResetEvery,
        #[serde(default = "yes")]
        interactive: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Counter {
    pub id: String,
    pub label: String,
    #[serde(default = "one")]
    pub step: i64,
    pub goal: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChecklistItem {
    pub id: String,
    pub label: String,
}

impl LocalWidget {
    pub fn parse(json: &str) -> Result<Self> {
        let widget: Self = serde_json::from_str(json)
            .map_err(|error| Error::Collector(format!("invalid local widget: {error}")))?;
        widget.validate()?;
        Ok(widget)
    }

    pub fn validate(&self) -> Result<()> {
        let (schema, id, name) = match self {
            Self::Countdown {
                schema, id, name, ..
            }
            | Self::Counter {
                schema, id, name, ..
            }
            | Self::Checklist {
                schema, id, name, ..
            } => (*schema, id, name),
        };
        if schema != SCHEMA {
            return Err(invalid("schema", "unsupported local widget schema"));
        }
        if id.len() > 64
            || id.is_empty()
            || !id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        {
            return Err(invalid(
                "id",
                "must be 1 to 64 ASCII letters, digits or hyphens",
            ));
        }
        text(name, "name", MAX_NAME)?;
        match self {
            Self::Countdown {
                label,
                target,
                show_days,
                show_time,
                ..
            } => {
                text(label, "label", MAX_LABEL)?;
                if !*show_days && !*show_time {
                    return Err(invalid(
                        "showDays",
                        "at least one display choice is required",
                    ));
                }
                if !valid_target(target) {
                    return Err(invalid(
                        "target",
                        "must be a valid ISO date or RFC 3339 date-time",
                    ));
                }
            }
            Self::Counter { counters, .. } => {
                if counters.is_empty() || counters.len() > MAX_COUNTERS {
                    return Err(invalid("counters", "must contain 1 to 3 counters"));
                }
                let mut ids = Vec::with_capacity(counters.len());
                for counter in counters {
                    if !valid_id(&counter.id) || ids.contains(&counter.id.as_str()) {
                        return Err(invalid(
                            "counters.id",
                            "must be unique lowercase identifiers",
                        ));
                    }
                    ids.push(counter.id.as_str());
                    text(&counter.label, "counters.label", MAX_LABEL)?;
                    if counter.step <= 0 || counter.step > MAX_COUNTER_STEP {
                        return Err(invalid("counters.step", "must be between 1 and 1000000"));
                    }
                }
            }
            Self::Checklist { items, .. } => {
                if items.is_empty() || items.len() > MAX_ITEMS {
                    return Err(invalid("items", "must contain 1 to 8 items"));
                }
                let mut ids = Vec::with_capacity(items.len());
                for item in items {
                    if !valid_id(&item.id) || ids.contains(&item.id.as_str()) {
                        return Err(invalid("items.id", "must be unique lowercase identifiers"));
                    }
                    ids.push(item.id.as_str());
                    text(&item.label, "items.label", MAX_LABEL)?;
                }
            }
        }
        Ok(())
    }
}

impl LocalWidget {
    pub fn id(&self) -> &str {
        match self {
            Self::Countdown { id, .. } | Self::Counter { id, .. } | Self::Checklist { id, .. } => {
                id
            }
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Countdown { name, .. }
            | Self::Counter { name, .. }
            | Self::Checklist { name, .. } => name,
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Self::Countdown { .. } => "countdown",
            Self::Counter { .. } => "counter",
            Self::Checklist { .. } => "checklist",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WidgetsState {
    pub schema: u32,
    #[serde(default)]
    pub widgets: std::collections::BTreeMap<String, LocalWidgetState>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LocalWidgetState {
    #[serde(default)]
    pub counters: std::collections::BTreeMap<String, i64>,
    #[serde(default)]
    pub checked: std::collections::BTreeSet<String>,
    #[serde(default)]
    pub period_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
// Used by the native widget action bridge once platform-owned state is wired.
#[allow(dead_code)]
pub enum LocalWidgetAction {
    Increment { counter_id: String },
    Decrement { counter_id: String },
    Toggle { item_id: String },
    Reset,
}

impl WidgetsState {
    // Native state persistence is a later part of #620; keep its parser ready for that boundary.
    #[allow(dead_code)]
    pub fn parse(json: Option<&str>) -> Result<Self> {
        let Some(json) = json else {
            return Ok(Self::default());
        };
        let state: Self = serde_json::from_str(json)
            .map_err(|error| invalid("widgetsState", &error.to_string()))?;
        if state.schema != 1 {
            return Ok(Self::default());
        }
        Ok(state)
    }

    // Native state persistence is a later part of #620; keep its reducer ready for that boundary.
    #[allow(dead_code)]
    pub fn apply(
        &mut self,
        widget: &LocalWidget,
        action: LocalWidgetAction,
        now: i64,
    ) -> Result<()> {
        let state = self.widgets.entry(widget.id().to_owned()).or_default();
        let reset_every = match widget {
            LocalWidget::Counter { reset_every, .. }
            | LocalWidget::Checklist { reset_every, .. } => *reset_every,
            LocalWidget::Countdown { .. } => {
                return Err(invalid("action", "countdowns do not have editable state"));
            }
        };
        let current_key = reset_key(reset_every, now);
        if reset_every != ResetEvery::Never && state.period_key.as_deref() != Some(&current_key) {
            state.counters.clear();
            state.checked.clear();
            state.period_key = Some(current_key.clone());
        }
        match (widget, action) {
            (
                LocalWidget::Counter { counters, .. },
                action
                @ (LocalWidgetAction::Increment { .. } | LocalWidgetAction::Decrement { .. }),
            ) => {
                let (counter_id, sign) = match action {
                    LocalWidgetAction::Increment { counter_id } => (counter_id, 1),
                    LocalWidgetAction::Decrement { counter_id } => (counter_id, -1),
                    _ => return Err(invalid("action", "does not match this widget kind")),
                };
                let counter = counters
                    .iter()
                    .find(|counter| counter.id == counter_id)
                    .ok_or_else(|| invalid("counterId", "does not belong to this widget"))?;
                let value = state.counters.entry(counter_id).or_default();
                *value = value.saturating_add(counter.step.saturating_mul(sign));
            }
            (LocalWidget::Checklist { items, .. }, LocalWidgetAction::Toggle { item_id }) => {
                if !items.iter().any(|item| item.id == item_id) {
                    return Err(invalid("itemId", "does not belong to this widget"));
                }
                if !state.checked.remove(&item_id) {
                    state.checked.insert(item_id);
                }
            }
            (
                LocalWidget::Counter { .. } | LocalWidget::Checklist { .. },
                LocalWidgetAction::Reset,
            ) => {
                state.counters.clear();
                state.checked.clear();
                state.period_key = Some(current_key);
            }
            _ => return Err(invalid("action", "does not match this widget kind")),
        }
        self.schema = 1;
        Ok(())
    }

    pub fn for_widget(&self, widget: &LocalWidget, now: i64) -> LocalWidgetState {
        let state = self.widgets.get(widget.id()).cloned().unwrap_or_default();
        let reset_every = match widget {
            LocalWidget::Counter { reset_every, .. }
            | LocalWidget::Checklist { reset_every, .. } => *reset_every,
            LocalWidget::Countdown { .. } => ResetEvery::Never,
        };
        if reset_every != ResetEvery::Never
            && state.period_key.as_deref() != Some(&reset_key(reset_every, now))
        {
            LocalWidgetState::default()
        } else {
            state
        }
    }
}

/// The key of the period `now` is in, in seconds of local wall-clock time (`local_seconds`).
fn reset_key(reset_every: ResetEvery, now: i64) -> String {
    let day = now.div_euclid(86_400);
    match reset_every {
        ResetEvery::Never => String::new(),
        ResetEvery::Day => format!("day:{day}"),
        ResetEvery::Week => format!("week:{}", (day + 3).div_euclid(7)),
    }
}

fn invalid(path: &str, message: &str) -> Error {
    Error::Collector(format!("{path}: {message}"))
}

fn text(value: &str, path: &str, max: usize) -> Result<()> {
    if value.trim().is_empty() || value.chars().count() > max || value.chars().any(char::is_control)
    {
        return Err(invalid(
            path,
            "must be non-empty plain text within the length limit",
        ));
    }
    Ok(())
}

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 32
        && value.as_bytes()[0].is_ascii_lowercase()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn valid_target(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() == 10 {
        return valid_date(bytes);
    }
    if bytes.len() < 16 || !valid_date(&bytes[..10]) || bytes[10] != b'T' || bytes[13] != b':' {
        return false;
    }
    let Some(hour) = digits(&bytes[11..13]) else {
        return false;
    };
    let Some(minute) = digits(&bytes[14..16]) else {
        return false;
    };
    if hour > 23 || minute > 59 {
        return false;
    }
    let mut offset = 16;
    if bytes.get(offset) == Some(&b':') {
        if bytes
            .get(offset + 1..offset + 3)
            .and_then(digits)
            .is_none_or(|second| second > 59)
        {
            return false;
        }
        offset += 3;
        if bytes.get(offset) == Some(&b'.') {
            offset += 1;
            let start = offset;
            while bytes.get(offset).is_some_and(u8::is_ascii_digit) {
                offset += 1;
            }
            if offset == start {
                return false;
            }
        }
    }
    match bytes.get(offset..) {
        Some([]) | Some([b'Z']) => true,
        Some([sign @ (b'+' | b'-'), hh0, hh1, b':', mm0, mm1]) => {
            let Some(hours) = digits(&[*hh0, *hh1]) else {
                return false;
            };
            let Some(minutes) = digits(&[*mm0, *mm1]) else {
                return false;
            };
            (*sign == b'+' || *sign == b'-') && hours <= 23 && minutes <= 59
        }
        _ => false,
    }
}

fn valid_date(bytes: &[u8]) -> bool {
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let Some(year) = digits(&bytes[..4]) else {
        return false;
    };
    let Some(month) = digits(&bytes[5..7]) else {
        return false;
    };
    let Some(day) = digits(&bytes[8..10]) else {
        return false;
    };
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        _ => return false,
    };
    day > 0 && day <= days
}

fn digits(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty() || !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    bytes.iter().try_fold(0_u32, |n, byte| {
        n.checked_mul(10)?.checked_add(u32::from(*byte - b'0'))
    })
}

fn yes() -> bool {
    true
}
fn one() -> i64 {
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_local_widget_shapes_and_limits() {
        let countdown = r#"{"kind":"countdown","schema":1,"id":"launch","name":"Launch","label":"Product launch","target":"2027-01-14","showDays":true}"#;
        assert!(LocalWidget::parse(countdown).is_ok());
        let counter = r#"{"kind":"counter","schema":1,"id":"score","name":"Score","counters":[{"id":"wins","label":"Wins"},{"id":"losses","label":"Losses","step":2}] }"#;
        assert!(LocalWidget::parse(counter).is_ok());
        let checklist = r#"{"kind":"checklist","schema":1,"id":"tasks","name":"Tasks","items":[{"id":"pack","label":"Pack bag"}] }"#;
        assert!(LocalWidget::parse(checklist).is_ok());
        assert!(LocalWidget::parse(&countdown.replace("2027-01-14", "2027-02-29")).is_err());
        assert!(LocalWidget::parse(&counter.replace("{\"id\":\"losses\",\"label\":\"Losses\",\"step\":2}", "{\"id\":\"losses\",\"label\":\"Losses\"},{\"id\":\"draws\",\"label\":\"Draws\"},{\"id\":\"ties\",\"label\":\"Ties\"}")).is_err());
        assert!(LocalWidget::parse(&counter.replace("\"step\":2", "\"step\":1000001")).is_err());
        assert!(
            LocalWidget::parse(&checklist.replace("\"Pack bag\"", &"x".repeat(MAX_LABEL + 1)))
                .is_err()
        );
        let mut too_many_items: serde_json::Value = serde_json::from_str(checklist).unwrap();
        too_many_items["items"] = serde_json::json!(
            (0..9)
                .map(|n| { serde_json::json!({ "id": format!("item-{n}"), "label": "Item" }) })
                .collect::<Vec<_>>()
        );
        assert!(LocalWidget::parse(&too_many_items.to_string()).is_err());
    }

    #[test]
    fn widget_state_actions_are_scoped_and_reset_by_period() {
        let widget = LocalWidget::parse(
            r#"{"kind":"counter","schema":1,"id":"score","name":"Score","counters":[{"id":"wins","label":"Wins","step":2}],"resetEvery":"day"}"#,
        )
        .unwrap();
        let mut state = WidgetsState::default();
        state
            .apply(
                &widget,
                LocalWidgetAction::Increment {
                    counter_id: "wins".into(),
                },
                86_400,
            )
            .unwrap();
        assert_eq!(state.for_widget(&widget, 86_400).counters["wins"], 2);
        assert_eq!(
            state.for_widget(&widget, 172_800).counters.get("wins"),
            None
        );
        assert!(
            state
                .apply(
                    &widget,
                    LocalWidgetAction::Increment {
                        counter_id: "missing".into()
                    },
                    86_400
                )
                .is_err()
        );
        let encoded = serde_json::to_string(&state).unwrap();
        assert_eq!(
            WidgetsState::parse(Some(&encoded)).unwrap().widgets,
            state.widgets
        );
        assert_eq!(
            WidgetsState::parse(Some(r#"{"schema":2,"widgets":{}}"#))
                .unwrap()
                .schema,
            0
        );
    }

    #[test]
    fn validates_countdown_dates_and_optional_time_zones() {
        assert!(valid_target("2028-02-29"));
        assert!(!valid_target("2027-02-29"));
        assert!(valid_target("2027-01-14T12:30"));
        assert!(valid_target("2027-01-14T12:30:45"));
        assert!(valid_target("2027-01-14T12:30:45.123Z"));
        assert!(valid_target("2027-01-14T12:30:45+05:30"));
        assert!(!valid_target("2027-01-14T24:00"));
        assert!(!valid_target("2027-01-14T12:30:99"));
        assert!(!valid_target("2027-01-14T12:30junk"));
    }
}
