//! The collectors that ship inside the app: the maintainers' official ones (`collectors/official/`)
//! and the community ones that were reviewed and merged (`collectors/community/`). `build.rs`
//! embeds the files; each is parsed once. Nothing here touches the network or the disk at run time.

use std::collections::HashSet;
use std::sync::LazyLock;

use super::schema::{Collector, MARKET_ID_PREFIX, Trust};
use crate::error::{Error, Result};

include!(concat!(env!("OUT_DIR"), "/bundled_collectors.rs"));

/// Official ids are `market.official.<name>`, and only a file in `collectors/official` may have one.
pub const OFFICIAL_ID_PREFIX: &str = "market.official.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Official,
    #[allow(dead_code)] // Generated bundle lists construct this when community files are present.
    Community,
}

impl Channel {
    fn id_prefix(self) -> &'static str {
        match self {
            Self::Official => OFFICIAL_ID_PREFIX,
            Self::Community => MARKET_ID_PREFIX,
        }
    }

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
            let bundled = parse_text(file.channel, file.name, file.text)?;
            if seen.insert(bundled.collector.id.clone()) {
                Ok(bundled)
            } else {
                Err(problem(
                    file.name,
                    "its id is already used by another collector",
                ))
            }
        })
        .collect()
}

fn parse_text(channel: Channel, name: &str, text: &str) -> Result<Bundled> {
    let collector = Collector::parse(text, Trust::Reviewed)
        .map_err(|error| problem(name, &error.to_string()))?;
    let official_id = collector.id.starts_with(OFFICIAL_ID_PREFIX);
    if official_id != (channel == Channel::Official) {
        return Err(problem(
            name,
            "only a collector in collectors/official has a market.official. id",
        ));
    }
    let expected = collector
        .id
        .strip_prefix(channel.id_prefix())
        .map(|rest| format!("{rest}.json"));
    if expected.as_deref() != Some(name) {
        return Err(problem(
            name,
            "the file is not named after the collector id",
        ));
    }
    if collector.meta.summary.is_none() || collector.meta.homepage.is_none() {
        return Err(problem(
            name,
            "a bundled collector needs a summary and a homepage",
        ));
    }
    Ok(Bundled { collector, channel })
}

/// Every bundled collector that parses. A file that does not is skipped at run time; `cargo test`
/// fails on it.
pub fn all() -> &'static [Bundled] {
    static ALL: LazyLock<Vec<Bundled>> =
        LazyLock::new(|| parse_all(FILES).into_iter().flatten().collect());
    &ALL
}

pub fn find(id: &str) -> Option<&'static Bundled> {
    all().iter().find(|bundled| bundled.collector.id == id)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::super::extract::{Value, from_body};
    use super::super::schema::Source;
    use super::*;

    #[test]
    fn every_bundled_file_parses() {
        for outcome in parse_all(FILES) {
            if let Err(error) = outcome {
                panic!("{error}");
            }
        }
        assert_eq!(all().len(), FILES.len());
    }

    #[test]
    fn a_community_file_may_not_take_an_official_id() {
        let text = r#"{"schema":1,"id":"market.official.x","name":"X","version":"1.0.0",
            "source":{"kind":"http","url":"https://api.example.com/x","format":"json"},
            "extract":[{"name":"v","from":{"kind":"path","path":"v"},"parse":{"kind":"number"}}],
            "schedule":{"everyMinutes":30},
            "meta":{"summary":"s","homepage":"https://example.com"}}"#;
        assert!(parse_text(Channel::Community, "official.x.json", text).is_err());
    }

    #[test]
    fn a_file_must_be_named_after_its_id_and_carry_a_summary() {
        let with = |name: &str, meta: &str| {
            let text = format!(
                r#"{{"schema":1,"id":"market.official.x","name":"X","version":"1.0.0",
                "source":{{"kind":"http","url":"https://api.example.com/x","format":"json"}},
                "extract":[{{"name":"v","from":{{"kind":"path","path":"v"}},"parse":{{"kind":"number"}}}}],
                "schedule":{{"everyMinutes":30}},"meta":{meta}}}"#
            );
            parse_text(Channel::Official, name, &text)
        };
        let meta = r#"{"summary":"s","homepage":"https://example.com"}"#;
        assert!(with("x.json", meta).is_ok());
        assert!(with("y.json", meta).is_err());
        assert!(with("x.json", "{}").is_err());
    }

    #[test]
    fn every_official_http_collector_reads_its_recorded_response() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../collectors/fixtures");
        for bundled in all() {
            let collector = &bundled.collector;
            if !matches!(collector.source, Source::Http { .. }) {
                continue;
            }
            let slug = collector
                .id
                .rsplit('.')
                .next()
                .unwrap_or_default()
                .to_owned();
            let path = fixtures.join(format!("{slug}.json"));
            let body = std::fs::read_to_string(&path).unwrap_or_else(|_| {
                panic!(
                    "collector {} has no fixture {}",
                    collector.id,
                    path.display()
                )
            });
            let readings = from_body(collector, &body)
                .unwrap_or_else(|error| panic!("{}: {error}", collector.id));
            assert_eq!(readings.len(), collector.extract.len());
            assert!(
                readings
                    .iter()
                    .all(|r| matches!(r.value, Value::Number(n) if n > 0.0))
            );
        }
    }
}
