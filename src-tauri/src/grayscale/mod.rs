//! The grayscale look for the pages the user opens. It is separate from dark mode's grayscale
//! slider, and it is either on for every page or only for the sites the user chose. The script
//! runs at document start in every frame, and only the top frame gets the look.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::dark_mode::{DarkSchedule, SiteDarkMode};
use crate::error::Result;

const PAGE_SCRIPT: &str = include_str!("page.js");

/// The look for pages that have no choice of their own.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Grayscale {
    /// Off until the user switches it on.
    pub enabled: bool,
    /// When the look applies; the same schedule dark mode uses.
    pub schedule: DarkSchedule,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PageConfig<'a> {
    enabled: bool,
    schedule: &'a DarkSchedule,
    sites: &'a BTreeMap<String, SiteDarkMode>,
}

impl Grayscale {
    /// Rejects a schedule whose times are not `HH:MM`.
    pub fn validate(&self) -> Result<()> {
        self.schedule.validate()
    }

    /// The script for every page. With the look off it still runs, so that a page already open
    /// loses a look an earlier run put on it.
    pub fn page_script(&self, sites: &BTreeMap<String, SiteDarkMode>) -> String {
        let config = serde_json::to_string(&PageConfig {
            enabled: self.enabled,
            schedule: &self.schedule,
            sites,
        })
        .unwrap_or_else(|_| "{}".into());
        format!("({PAGE_SCRIPT})({config});")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dark_mode::ScheduleKind;

    #[test]
    fn a_schedule_with_times_that_are_not_clock_times_is_refused() {
        let look = Grayscale {
            enabled: true,
            schedule: DarkSchedule {
                kind: ScheduleKind::Time,
                from: "9pm".into(),
                to: "07:00".into(),
            },
        };
        assert!(look.validate().is_err());
    }
}
