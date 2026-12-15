//! Local collector alert rules; a match returns only a signal, never the matched value.

use serde::{Deserialize, Serialize};

pub const MIN_FREQUENCY_MINUTES: u32 = 15;
pub const MAX_FREQUENCY_MINUTES: u32 = 43_200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Comparison {
    Below,
    AtOrBelow,
    Above,
    AtOrAbove,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AlertRule {
    pub field: String,
    pub comparison: Comparison,
    pub threshold: f64,
    pub frequency_minutes: u32,
    pub enabled: bool,
}

impl AlertRule {
    pub fn validate(&self, fields: &[super::schema::FieldDef]) -> Result<(), &'static str> {
        if !self.threshold.is_finite() {
            return Err("threshold must be finite");
        }
        if !(MIN_FREQUENCY_MINUTES..=MAX_FREQUENCY_MINUTES).contains(&self.frequency_minutes) {
            return Err("frequency is outside the allowed range");
        }
        let Some(field) = fields.iter().find(|field| field.name == self.field) else {
            return Err("field does not exist");
        };
        if field.kind != super::schema::FieldType::Number || field.sensitive {
            return Err("alerts require a non-sensitive number field");
        }
        Ok(())
    }

    pub fn matches(&self, values: &[f64]) -> bool {
        values.iter().any(|value| match self.comparison {
            Comparison::Below => *value < self.threshold,
            Comparison::AtOrBelow => *value <= self.threshold,
            Comparison::Above => *value > self.threshold,
            Comparison::AtOrAbove => *value >= self.threshold,
        })
    }
}

/// Whether this run should notify. A missing value is `false`, so it clears duplicate suppression;
/// a still-matching condition can notify again after the configured interval.
pub fn should_notify(
    matched: bool,
    previous_match: bool,
    last_notified: Option<i64>,
    now: i64,
    frequency_minutes: u32,
) -> bool {
    matched
        && (!previous_match
            || last_notified
                .is_none_or(|last| now.saturating_sub(last) >= i64::from(frequency_minutes) * 60))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threshold_checks_any_current_value_and_ignores_missing_values() {
        let rule = AlertRule {
            field: "price".into(),
            comparison: Comparison::Below,
            threshold: 10.0,
            frequency_minutes: 60,
            enabled: true,
        };
        assert!(rule.matches(&[9.5]));
        assert!(!rule.matches(&[10.0]));
        assert!(!rule.matches(&[]));
    }

    #[test]
    fn suppresses_duplicates_until_frequency_expires_or_condition_clears() {
        let every = 60;
        assert!(should_notify(true, false, Some(0), 1_000, every));
        assert!(!should_notify(true, true, Some(1_000), 1_001, every));
        assert!(should_notify(true, true, Some(1_000), 4_600, every));
        assert!(!should_notify(false, true, Some(1_000), 4_600, every));
        assert!(should_notify(true, false, None, 4_600, every));
    }
}
