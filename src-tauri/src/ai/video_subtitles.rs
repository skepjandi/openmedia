//! Bounded subtitle-cue translation through the shared page-translation provider contract.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

use super::{
    agent::Model,
    page_translation::{self, MAX_BATCH_CHARS, MAX_BATCH_ITEMS, MAX_PAGE_CHARS, MAX_UNIT_CHARS},
    redact,
};

pub const MAX_CUES: usize = 2_000;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

pub fn plan(cues: &[Cue]) -> Result<Vec<Vec<Cue>>> {
    if cues.len() > MAX_CUES {
        return Err(Error::Connection(
            "The subtitle track is too large to translate.".into(),
        ));
    }
    let mut batches: Vec<Vec<Cue>> = Vec::new();
    let mut batch = Vec::new();
    let mut batch_chars: usize = 0;
    let mut total_chars: usize = 0;
    for cue in cues {
        let text = cue.text.trim();
        let chars = text.chars().count();
        if !cue.start.is_finite()
            || !cue.end.is_finite()
            || cue.start < 0.0
            || cue.end <= cue.start
            || text.is_empty()
            || chars > MAX_UNIT_CHARS
            || redact::scrub_text(text) != text
            || total_chars.saturating_add(chars) > MAX_PAGE_CHARS
        {
            continue;
        }
        if !batch.is_empty()
            && (batch.len() >= MAX_BATCH_ITEMS || batch_chars + chars > MAX_BATCH_CHARS)
        {
            batches.push(std::mem::take(&mut batch));
            batch_chars = 0;
        }
        batch.push(Cue {
            text: text.to_owned(),
            ..cue.clone()
        });
        batch_chars += chars;
        total_chars += chars;
    }
    if !batch.is_empty() {
        batches.push(batch);
    }
    Ok(batches)
}

pub async fn translate(
    model: &impl Model,
    target_language: &str,
    batches: &[Vec<Cue>],
) -> Result<Vec<(Cue, String)>> {
    let text_batches: Vec<Vec<String>> = batches
        .iter()
        .map(|batch| batch.iter().map(|cue| cue.text.clone()).collect())
        .collect();
    let pairs = page_translation::translate(model, target_language, &text_batches).await?;
    let mut cues = batches.iter().flatten();
    pairs
        .into_iter()
        .map(|(original, translation)| {
            let cue = cues.find(|cue| cue.text == original).ok_or_else(|| {
                Error::Connection("The subtitle reply could not be matched to its cue.".into())
            })?;
            Ok((cue.clone(), translation))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_cues_batches_and_redacts_sensitive_text_before_provider_use() {
        let batches = plan(&[
            Cue {
                start: 0.0,
                end: 1.0,
                text: "hello".into(),
            },
            Cue {
                start: 1.0,
                end: 2.0,
                text: "mail me at user@example.com".into(),
            },
            Cue {
                start: 2.0,
                end: 3.0,
                text: "world".into(),
            },
        ])
        .unwrap();
        assert_eq!(
            batches
                .iter()
                .flatten()
                .map(|cue| cue.text.as_str())
                .collect::<Vec<_>>(),
            ["hello", "world"]
        );
    }
}
