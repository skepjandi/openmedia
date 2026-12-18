//! Optional bundled filter categories and the protected adult-category switch.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

const ADULT: &str = include_str!("../../blocklists/openmedia-adult.txt");
const GAMBLING: &str = include_str!("../../blocklists/openmedia-gambling.txt");
const SOCIAL_WIDGETS: &str = include_str!("../../blocklists/openmedia-social-widgets.txt");

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BlockCategory {
    Adult,
    Gambling,
    SocialWidgets,
}

impl BlockCategory {
    pub const ALL: [Self; 3] = [Self::Adult, Self::Gambling, Self::SocialWidgets];
}

pub fn rules(category: BlockCategory) -> &'static str {
    match category {
        BlockCategory::Adult => ADULT,
        BlockCategory::Gambling => GAMBLING,
        BlockCategory::SocialWidgets => SOCIAL_WIDGETS,
    }
}

pub fn key(category: BlockCategory) -> &'static str {
    match category {
        BlockCategory::Adult => "adult",
        BlockCategory::Gambling => "gambling",
        BlockCategory::SocialWidgets => "socialWidgets",
    }
}

/// Resolve the optional groups in their stable UI/data order.
pub fn resolve_categories(enabled: &BTreeSet<BlockCategory>) -> Vec<BlockCategory> {
    BlockCategory::ALL
        .into_iter()
        .filter(|category| enabled.contains(category))
        .collect()
}

/// Turning the adult list off is the only category change that loosens protection.
pub fn requires_owner_check(category: BlockCategory, enabled: bool, next: bool) -> bool {
    category == BlockCategory::Adult && enabled && !next
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_resolution_is_stable_and_ignores_unknown_values() {
        let enabled = [BlockCategory::SocialWidgets, BlockCategory::Adult]
            .into_iter()
            .collect();
        assert_eq!(
            resolve_categories(&enabled),
            [BlockCategory::Adult, BlockCategory::SocialWidgets]
        );
    }

    #[test]
    fn only_disabling_an_enabled_adult_category_needs_owner_check() {
        assert!(requires_owner_check(BlockCategory::Adult, true, false));
        assert!(!requires_owner_check(BlockCategory::Adult, false, true));
        assert!(!requires_owner_check(BlockCategory::Gambling, true, false));
        assert!(!requires_owner_check(
            BlockCategory::SocialWidgets,
            true,
            false
        ));
    }
}
