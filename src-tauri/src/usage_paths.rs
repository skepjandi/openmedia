//! Non-blocking pauses for a path section of a site, such as `/reels/**` or `/shorts/**`.
//!
//! A user gives a path glob a daily allowance of foreground seconds. When the allowance is used up
//! the shell covers that section's pages only (never the whole site) and offers a way out to a
//! page of the same site. Nothing here is specific to a site: the glob is the user's, the grammar
//! is the one a recipe's `redirect` rule uses (`recipes/route.rs`), and the shell decides which
//! page is in which section from the address it already reports.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::recipes::route::{RouteGlob, validate_target};
use crate::usage_lock::limit_relaxed;

/// How many sections one site may carry.
pub const MAX_PATH_SECTIONS: usize = 10;
/// The largest allowance a section may set: a whole day.
pub const MAX_PATH_ALLOWANCE_SECONDS: u32 = 86_400;

/// A path section the user gave an allowance to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathSection {
    /// A path glob, lowercased: `/reels/**` is `/reels` and everything under it, never `/reelsome`.
    pub glob: String,
    /// Seconds of foreground time in the section per local day before it is paused.
    pub allowance_seconds: u32,
    /// A path of the same site to leave to; `None` is the site's root.
    #[serde(default)]
    pub exit: Option<String>,
}

/// A section as the shell sees it: the glob compiled to the regular expression it tests lowercased
/// paths against, so Rust and the shell cannot disagree about what matches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathSectionView {
    pub glob: String,
    pub allowance_seconds: u32,
    pub exit: Option<String>,
    pub matcher: String,
}

/// Every site's sections, keyed by host.
pub type PathSections = BTreeMap<String, Vec<PathSection>>;

/// Seconds counted per local day, host and glob.
pub type PathSeconds = BTreeMap<String, BTreeMap<String, u64>>;

impl PathSection {
    /// Checks the section and returns it normalised (glob lowercased).
    pub fn checked(self) -> Result<Self> {
        let glob = self.glob.to_lowercase();
        let parsed = RouteGlob::parse(&glob)?;
        if parsed.negate {
            return Err(Error::InvalidUsage("a section cannot be a negated path"));
        }
        if self.allowance_seconds == 0 || self.allowance_seconds > MAX_PATH_ALLOWANCE_SECONDS {
            return Err(Error::InvalidUsage(
                "a section allowance must be between 1 and 86400 seconds",
            ));
        }
        if let Some(exit) = &self.exit {
            validate_target(exit, &parsed)?;
        }
        Ok(Self { glob, ..self })
    }

    pub fn view(&self) -> Option<PathSectionView> {
        let parsed = RouteGlob::parse(&self.glob).ok()?;
        Some(PathSectionView {
            glob: self.glob.clone(),
            allowance_seconds: self.allowance_seconds,
            exit: self.exit.clone(),
            matcher: parsed.regex,
        })
    }

    /// True when `new` lets the section run longer than `self` did.
    pub fn relaxed_by(&self, new: &PathSection) -> bool {
        limit_relaxed(Some(self.allowance_seconds), Some(new.allowance_seconds))
    }
}

/// The sections of every site in the form the shell reads.
pub fn views(sections: &PathSections) -> BTreeMap<String, Vec<PathSectionView>> {
    sections
        .iter()
        .map(|(host, list)| {
            (
                host.clone(),
                list.iter().filter_map(PathSection::view).collect(),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section(glob: &str, seconds: u32, exit: Option<&str>) -> PathSection {
        PathSection {
            glob: glob.to_owned(),
            allowance_seconds: seconds,
            exit: exit.map(str::to_owned),
        }
    }

    #[test]
    fn a_section_is_checked_and_its_glob_lowercased() {
        let checked = section("/Reels/**", 600, Some("/home")).checked().unwrap();
        assert_eq!(checked.glob, "/reels/**");
        assert!(section("/shorts/**", 1, None).checked().is_ok());
        assert!(section("/shorts/**", 86_400, None).checked().is_ok());
    }

    #[test]
    fn bad_sections_are_refused() {
        for bad in [
            section("/reels/**", 0, None),
            section("/reels/**", 86_401, None),
            section("reels/**", 60, None),
            section("!/reels/**", 60, None),
            section("/reels/**?x=1", 60, None),
            section("/reels/**", 60, Some("//evil.example/")),
            section("/reels/**", 60, Some("https://evil.example/")),
            section("/reels/**", 60, Some("/reels/other")),
            section("/reels/**", 60, Some("/reels")),
        ] {
            assert!(bad.clone().checked().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_compiled_matcher_is_boundary_correct() {
        let view = section("/reels/**", 60, None)
            .checked()
            .unwrap()
            .view()
            .unwrap();
        assert_eq!(view.matcher, "^/reels(?:/.*)?$");
        let matcher = regex::Regex::new(&view.matcher).unwrap();
        for path in ["/reels", "/reels/", "/reels/abc", "/reels/a/b/c"] {
            assert!(matcher.is_match(path), "{path}");
        }
        for path in ["/reelsome", "/reels2", "/x/reels", "/", "/reel"] {
            assert!(!matcher.is_match(path), "{path}");
        }
    }

    #[test]
    fn a_longer_allowance_relaxes_and_a_shorter_one_does_not() {
        let old = section("/reels/**", 600, None);
        assert!(old.relaxed_by(&section("/reels/**", 601, None)));
        assert!(!old.relaxed_by(&section("/reels/**", 600, Some("/home"))));
        assert!(!old.relaxed_by(&section("/reels/**", 599, None)));
    }
}
