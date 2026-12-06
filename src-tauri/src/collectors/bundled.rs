//! The collectors that ship inside the app: the maintainers' official ones (`collectors/official/`)
//! and the community ones that were reviewed and merged (`collectors/community/`). `build.rs`
//! embeds the files; each is parsed once. Nothing here touches the network or the disk at run time.

use std::collections::HashSet;
use std::sync::LazyLock;

use super::schema::{Collector, MARKET_ID_PREFIX, OFFICIAL_ID_PREFIX};
use crate::error::{Error, Result};

include!(concat!(env!("OUT_DIR"), "/bundled_collectors.rs"));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Official,
    #[allow(dead_code)] // Generated bundle lists construct this when community files are present.
    Community,
}

impl Channel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Official => "official",
            Self::Community => "community",
        }
    }
}

pub struct File {
    pub channel: Channel,
    pub name: &'static str,
    pub text: &'static str,
}

#[derive(Debug, Clone)]
pub struct Bundled {
    pub collector: Collector,
    pub channel: Channel,
}

fn problem(name: &str, message: &str) -> Error {
    Error::Collector(format!("bundled collector {name}: {message}"))
}

pub(super) fn parse_all(files: &[File]) -> Vec<Result<Bundled>> {
    let mut seen = HashSet::new();
    files
        .iter()
        .map(|file| {
            let collector = Collector::parse(file.text)
                .map_err(|error| problem(file.name, &error.to_string()))?;
            let official_id = collector.id.starts_with(OFFICIAL_ID_PREFIX);
            if official_id != (file.channel == Channel::Official) {
                return Err(problem(
                    file.name,
                    "only a collector in collectors/official has a market.official. id",
                ));
            }
            if !collector.id.starts_with(MARKET_ID_PREFIX) {
                return Err(problem(file.name, "a bundled collector needs a market. id"));
            }
            let expected = file.name.trim_end_matches(".json");
            if !collector.id.ends_with(expected) {
                return Err(problem(
                    file.name,
                    "the file name must be the last part of the id",
                ));
            }
            if !seen.insert(collector.id.clone()) {
                return Err(problem(
                    file.name,
                    "its id is already used by another collector",
                ));
            }
            Ok(Bundled {
                collector,
                channel: file.channel,
            })
        })
        .collect()
}

static BUNDLED: LazyLock<Vec<Bundled>> = LazyLock::new(|| {
    parse_all(FILES)
        .into_iter()
        .filter_map(|parsed| match parsed {
            Ok(bundled) => Some(bundled),
            Err(error) => {
                eprintln!("{error}");
                None
            }
        })
        .collect()
});

pub fn all() -> &'static [Bundled] {
    &BUNDLED
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bundled_collector_is_valid() {
        let errors: Vec<String> = parse_all(FILES)
            .into_iter()
            .filter_map(|parsed| parsed.err().map(|error| error.to_string()))
            .collect();
        assert!(errors.is_empty(), "{errors:?}");
    }
}
