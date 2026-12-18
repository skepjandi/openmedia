//! Bounded subtitle-cue translation through the shared page-translation provider contract.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

use super::{
    agent::Model,
    page_translation::{self, MAX_BATCH_CHARS, MAX_BATCH_ITEMS, MAX_PAGE_CHARS, MAX_UNIT_CHARS},
    prompt, redact,
};

use std::sync::{Mutex, PoisonError};
use uuid::Uuid;

use super::ProviderConfig;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub id: Uuid,
    pub provider_name: String,
    pub model: Option<String>,
    pub cues: usize,
    pub chars: usize,
    pub redacted: usize,
    pub payload: String,
}

#[derive(Debug, Clone)]
pub struct Pending {
    pub id: Uuid,
    pub url: String,
    pub session_id: String,
    pub provider: ProviderConfig,
    pub target_language: String,
    pub batches: Vec<Vec<Cue>>,
}

#[derive(Debug, Clone)]
pub struct Session {
    pub url: String,
    pub session_id: String,
    pub provider: ProviderConfig,
    pub target_language: String,
    pub cue_count: usize,
    pub sent: usize,
    pub seen: std::collections::BTreeSet<String>,
}

#[derive(Default)]
struct State {
    pending: Option<Pending>,
    session: Option<Session>,
}

#[derive(Default)]
pub struct PreparedSubtitles(Mutex<State>);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CueScan {
    pub url: String,
    pub session_id: String,
    pub cues: Vec<Cue>,
}

impl PreparedSubtitles {
    pub fn prepare(
        &self,
        url: &str,
        session_id: &str,
        provider: ProviderConfig,
        target_language: &str,
        cues: &[Cue],
    ) -> Result<Preview> {
        let target_language = super::translation::checked_language(target_language)?;
        let batches = plan(cues)?;
        if batches.is_empty() {
            return Err(Error::Connection(
                "There are no safe subtitle cues to translate.".into(),
            ));
        }
        let count: usize = batches.iter().map(Vec::len).sum();
        let chars: usize = batches
            .iter()
            .flatten()
            .map(|cue| cue.text.chars().count())
            .sum();
        let redacted = cues.len().saturating_sub(count);
        let payload = batches
            .iter()
            .enumerate()
            .map(|(index, batch)| {
                let items: Vec<String> = batch.iter().map(|cue| cue.text.clone()).collect();
                prompt::payload_preview(&page_translation::batch_prompt(
                    target_language,
                    &items,
                    index,
                    batches.len(),
                ))
            })
            .collect::<Vec<_>>()
            .join("\n\n---\n\n");
        let id = Uuid::new_v4();
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        state.pending = Some(Pending {
            id,
            url: url.to_owned(),
            session_id: session_id.to_owned(),
            provider: provider.clone(),
            target_language: target_language.to_owned(),
            batches,
        });
        Ok(Preview {
            id,
            provider_name: provider.name,
            model: provider.model,
            cues: count,
            chars,
            redacted,
            payload,
        })
    }

    pub fn take(&self, id: Uuid) -> Result<Pending> {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if !state
            .pending
            .as_ref()
            .is_some_and(|pending| pending.id == id)
        {
            return Err(Error::Connection(
                "That subtitle preview expired. Prepare it again.".into(),
            ));
        }
        state.pending.take().ok_or_else(|| {
            Error::Connection("That subtitle preview expired. Prepare it again.".into())
        })
    }

    pub fn cancel(&self, id: Uuid) {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if state.pending.as_ref().is_some_and(|value| value.id == id) {
            state.pending = None;
        }
    }

    pub fn start_session(&self, pending: Pending) {
        let cues: Vec<_> = pending.batches.iter().flatten().collect();
        let seen = cues.iter().map(|cue| cue_key(cue)).collect();
        let cue_count = cues.len();
        let sent = cues.iter().map(|cue| cue.text.chars().count()).sum();
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .session = Some(Session {
            url: pending.url,
            session_id: pending.session_id,
            provider: pending.provider,
            target_language: pending.target_language,
            cue_count,
            sent,
            seen,
        });
    }

    pub fn session(&self) -> Option<Session> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .session
            .clone()
    }

    pub fn unseen(&self, url: &str, session_id: &str, cues: &[Cue]) -> Vec<Cue> {
        let state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(session) = state
            .session
            .as_ref()
            .filter(|session| session.url == url && session.session_id == session_id)
        else {
            return Vec::new();
        };
        cues.iter()
            .filter(|cue| !session.seen.contains(&cue_key(cue)))
            .take(MAX_CUES.saturating_sub(session.cue_count))
            .cloned()
            .collect()
    }

    pub fn mark_seen(&self, cues: &[Cue]) {
        if let Some(session) = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .session
            .as_mut()
        {
            session.seen.extend(cues.iter().map(cue_key));
            session.sent = session.sent.saturating_add(
                cues.iter()
                    .map(|cue| cue.text.chars().count())
                    .sum::<usize>(),
            );
            session.cue_count = session.cue_count.saturating_add(cues.len());
        }
    }
    pub fn end(&self) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .session = None;
    }
}

fn cue_key(cue: &Cue) -> String {
    format!("{}:{}:{}", cue.start, cue.end, cue.text.trim())
}

pub fn collect_script() -> String {
    "(function(){var s=window[Symbol.for('openmedia.videoSubtitles')];return JSON.stringify({url:location.href,sessionId:s&&s.sessionId||'',cues:s&&s.collect?s.collect():[]});})()".into()
}

pub const MAX_SCAN_BYTES: usize = 10 * 1024 * 1024;

pub fn parse_scan(raw: &str) -> Result<CueScan> {
    if raw.len() > MAX_SCAN_BYTES {
        return Err(Error::Connection(
            "The subtitle track is too large to translate.".into(),
        ));
    }
    serde_json::from_str(raw)
        .map_err(|_| Error::Connection("The subtitle track could not be read.".into()))
}

pub fn apply_script(url: &str, session_id: &str, items: &[(Cue, String)]) -> String {
    let payload: Vec<_> = items
        .iter()
        .map(|(cue, translation)| {
            serde_json::json!({
                "start": cue.start,
                "end": cue.end,
                "text": cue.text,
                "translation": translation,
            })
        })
        .collect();
    format!(
        "(function(url,sessionId,items){{if(location.href!==url)return JSON.stringify(false);var s=window[Symbol.for('openmedia.videoSubtitles')];if(!s||s.sessionId!==sessionId||!s.apply)return JSON.stringify(false);s.apply(items);return JSON.stringify(true);}})({}, {}, {})",
        serde_json::to_string(url).unwrap_or_else(|_| "\"\"".into()),
        serde_json::to_string(session_id).unwrap_or_else(|_| "\"\"".into()),
        serde_json::to_string(&payload).unwrap_or_else(|_| "[]".into())
    )
}
pub const MAX_CUES: usize = 2_000;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

pub fn plan(cues: &[Cue]) -> Result<Vec<Vec<Cue>>> {
    plan_with_budget(cues, MAX_PAGE_CHARS)
}

pub fn plan_with_budget(cues: &[Cue], budget: usize) -> Result<Vec<Vec<Cue>>> {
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
            || total_chars.saturating_add(chars) > budget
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

    use crate::ai::ProviderKind;

    fn provider() -> ProviderConfig {
        ProviderConfig {
            id: Uuid::nil(),
            name: "Reader's provider".into(),
            kind: ProviderKind::OpenAiCompatible,
            base_url: "https://example.com/v1".into(),
            model: Some("model".into()),
        }
    }

    fn cue(start: f64, text: &str) -> Cue {
        Cue {
            start,
            end: start + 1.0,
            text: text.into(),
        }
    }

    #[test]
    fn consent_preview_is_exact_and_only_its_prepared_id_can_send() {
        let store = PreparedSubtitles::default();
        let preview = store
            .prepare(
                "https://media.example/watch",
                "page-1",
                provider(),
                "French",
                &[cue(0.0, "hello"), cue(1.0, "user@example.com")],
            )
            .unwrap();
        assert_eq!((preview.cues, preview.chars, preview.redacted), (1, 5, 1));
        assert!(preview.payload.contains(r#""items":["hello"]"#));
        assert!(store.take(Uuid::new_v4()).is_err());
        assert_eq!(
            store.take(preview.id).unwrap().url,
            "https://media.example/watch"
        );
    }

    #[test]
    fn one_approved_page_session_tracks_new_cues_within_the_remaining_budgets() {
        let store = PreparedSubtitles::default();
        let preview = store
            .prepare(
                "https://media.example/watch",
                "page-1",
                provider(),
                "French",
                &[cue(0.0, "first")],
            )
            .unwrap();
        let pending = store.take(preview.id).unwrap();
        store.start_session(pending);
        assert_eq!(
            store.unseen("https://other.example/", "page-1", &[cue(1.0, "later")]),
            []
        );
        assert_eq!(
            store.unseen(
                "https://media.example/watch",
                "wrong-page",
                &[cue(1.0, "later")]
            ),
            []
        );
        assert_eq!(
            store.unseen(
                "https://media.example/watch",
                "page-1",
                &[cue(1.0, "later")]
            ),
            [cue(1.0, "later")]
        );
        store.mark_seen(&[cue(1.0, "later")]);
        assert!(
            store
                .unseen(
                    "https://media.example/watch",
                    "page-1",
                    &[cue(1.0, "later")]
                )
                .is_empty()
        );
        assert!(
            store
                .unseen(
                    "https://media.example/watch",
                    "page-1",
                    &[cue(1.0, "later")]
                )
                .is_empty()
        );
    }

    #[test]
    fn translation_reply_requires_exact_plain_text_item_count() {
        assert!(page_translation::parse_batch(r#"{"translations":["only one"]}"#, 2).is_err());
        assert!(page_translation::parse_batch(r#"{"translations":["<b>markup</b>"]}"#, 1).is_err());
    }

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
