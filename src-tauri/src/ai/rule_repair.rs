//! Repair of one stale rule. The user asks for it from a rule's warning; the shell reads the open
//! page through the same bounded, redacted snapshot a request uses and shows exactly what would
//! be sent; only then does the model answer with a replacement selector for that rule alone. The
//! answer is validated here, previewed on the page and shown as a diff of the rule, and nothing
//! is saved until the user accepts. Everything that touches the page or the provider goes through
//! [`Page`] and [`Model`], so the flow is tested with fakes.

use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    ProviderConfig,
    agent::{self, MAX_REPAIRS, MSG_BAD_ANSWER, MSG_CANCELLED, MSG_NO_JOB, Model, Page},
    patch::{self, MAX_ANSWER_BYTES, MAX_SUMMARY_CHARS},
    prompt::{self, RuleRepairInput},
    snapshot::{self, Snapshot},
};
use crate::error::{Error, Result};
use crate::recipes::{Recipe, Rule, targets_page_root, validate_selector};

const MAX_JOBS: usize = 4;

/// The repair requests waiting for the user: prepared, or proposed and not yet accepted.
#[derive(Default)]
pub struct RuleRepairs(Mutex<HashMap<Uuid, Job>>);

#[derive(Clone)]
struct Job {
    recipe_id: String,
    recipe_name: String,
    rule: Rule,
    selector: String,
    provider: ProviderConfig,
    snapshot: Snapshot,
    page_token: String,
    proposed: Option<Rule>,
    created: Instant,
}

impl RuleRepairs {
    fn jobs(&self) -> MutexGuard<'_, HashMap<Uuid, Job>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn insert(&self, job: Job) -> Uuid {
        let id = Uuid::new_v4();
        let mut jobs = self.jobs();
        if jobs.len() >= MAX_JOBS
            && let Some(oldest) = jobs
                .iter()
                .min_by_key(|(_, job)| job.created)
                .map(|(id, _)| *id)
        {
            jobs.remove(&oldest);
        }
        jobs.insert(id, job);
        id
    }

    fn get(&self, id: Uuid) -> Result<Job> {
        self.jobs()
            .get(&id)
            .cloned()
            .ok_or_else(|| Error::Connection(MSG_NO_JOB.to_owned()))
    }

    fn is_live(&self, id: Uuid) -> bool {
        self.jobs().contains_key(&id)
    }

    /// The provider the user reviewed the payload for.
    pub fn provider(&self, id: Uuid) -> Result<ProviderConfig> {
        self.get(id).map(|job| job.provider)
    }

    fn discard(&self, id: Uuid) -> Option<Job> {
        self.jobs().remove(&id)
    }
}

/// What the shell shows before anything is sent.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedRepair {
    pub id: Uuid,
    pub provider_name: String,
    pub model: Option<String>,
    pub recipe_id: String,
    pub recipe_name: String,
    pub rule_id: String,
    pub rule_label: String,
    pub payload: String,
    pub token_estimate: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DiffKind {
    Same,
    Removed,
    Added,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    pub kind: DiffKind,
    pub text: String,
}

/// The replacement waiting for the user: the rule as it is, the rule as it would become, and what
/// each selects on the page now.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepairProposal {
    pub id: Uuid,
    pub recipe_id: String,
    pub recipe_name: String,
    pub rule_id: String,
    pub rule_label: String,
    pub summary: String,
    pub before: String,
    pub after: String,
    pub before_matches: i64,
    pub after_matches: i64,
    pub diff: Vec<DiffLine>,
}

/// What accepting changes: this rule, in this recipe, in place of the one `expected`.
#[derive(Debug, Clone, PartialEq)]
pub struct Accepted {
    pub recipe_id: String,
    pub expected: Rule,
    pub replacement: Rule,
}

/// Reads the page, builds the prompt and remembers the job. Nothing leaves the device here.
pub fn prepare(
    repairs: &RuleRepairs,
    page: &impl Page,
    recipe: &Recipe,
    rule_id: &str,
    provider: ProviderConfig,
) -> Result<PreparedRepair> {
    if !recipe.id.starts_with("custom.") {
        return Err(Error::Recipe(
            "only a recipe you made can be repaired; disable the rule instead".into(),
        ));
    }
    let rule = recipe
        .rules
        .iter()
        .find(|rule| rule.id() == rule_id)
        .ok_or(Error::UnknownSite)?;
    let selector = rule.selector().ok_or(Error::UnknownSite)?.to_owned();
    let snapshot = agent::snapshot_of(page)?;
    let page_token = Uuid::new_v4().simple().to_string();
    agent::mark_page(page, &page_token)?;
    let job = Job {
        recipe_id: recipe.id.clone(),
        recipe_name: recipe.name.clone(),
        rule: rule.clone(),
        selector,
        provider,
        snapshot,
        page_token,
        proposed: None,
        created: Instant::now(),
    };
    let prompt = build_prompt(&job, None);
    let prepared = PreparedRepair {
        id: Uuid::nil(),
        provider_name: job.provider.name.clone(),
        model: job.provider.model.clone(),
        recipe_id: job.recipe_id.clone(),
        recipe_name: job.recipe_name.clone(),
        rule_id: rule.id().to_owned(),
        rule_label: rule.label().to_owned(),
        payload: prompt::payload_preview(&prompt),
        token_estimate: prompt::estimate_tokens(&prompt),
    };
    Ok(PreparedRepair {
        id: repairs.insert(job),
        ..prepared
    })
}

fn build_prompt(job: &Job, rejected: Option<(&str, &str)>) -> prompt::Prompt {
    prompt::rule_repair(&RuleRepairInput {
        recipe_name: &job.recipe_name,
        rule_label: job.rule.label(),
        selector: &job.selector,
        snapshot: &job.snapshot,
        playbook: prompt::site_section(&job.snapshot.host),
        rejected,
    })
}

/// The JSON Schema the provider is asked to follow: a summary and the new selector.
pub fn repair_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["summary", "selector"],
        "properties": {
            "summary": { "type": "string" },
            "selector": { "type": "string" }
        }
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRepair {
    summary: String,
    selector: String,
}

/// Validates the model's answer: one new selector that passes the recipe selector checks, is not
/// the page root and differs from the old one. The rule it yields is the old rule with only its
/// selector replaced.
fn parse_repair(json: &str, current: &Rule) -> Result<(String, Rule)> {
    if json.len() > MAX_ANSWER_BYTES {
        return Err(patch::reject("it is too long"));
    }
    let raw: RawRepair = patch::parse_embedded(json)
        .ok_or_else(|| patch::reject("it does not follow the schema"))?;
    let summary = patch::plain(&raw.summary, "the summary", MAX_SUMMARY_CHARS, false)?;
    let selector = raw.selector.trim();
    validate_selector(selector)?;
    if targets_page_root(selector) {
        return Err(patch::reject("the selector would target the whole page"));
    }
    if current.selector() == Some(selector) {
        return Err(patch::reject("the selector is the one that already fails"));
    }
    let replacement = current
        .retargeted(selector)
        .ok_or_else(|| patch::reject("the rule has no selector to replace"))?;
    Ok((summary, replacement))
}

/// Sends the prepared request. The reply is previewed on the page; a selector the model gets
/// wrong or one that matches nothing is retried (at most [`MAX_REPAIRS`] more rounds) with the
/// same snapshot the user reviewed, so nothing new about the page leaves the device. The preview
/// stays on the page until the user accepts or rejects.
pub async fn send(
    repairs: &RuleRepairs,
    page: &(impl Page + Sync),
    model: &impl Model,
    id: Uuid,
) -> Result<RepairProposal> {
    let job = repairs.get(id)?;
    let schema = repair_schema();
    let mut rejected: Option<(String, String)> = None;
    for round in 0..=MAX_REPAIRS {
        let prompt = build_prompt(
            &job,
            rejected
                .as_ref()
                .map(|(selector, why)| (selector.as_str(), why.as_str())),
        );
        let answer = model.complete(&prompt, &schema).await?;
        if !repairs.is_live(id) {
            return Err(Error::Connection(MSG_CANCELLED.to_owned()));
        }
        let last = round == MAX_REPAIRS;
        let (summary, replacement) = match parse_repair(&answer, &job.rule) {
            Ok(checked) => checked,
            Err(error) if !last => {
                rejected = Some(("(none)".to_owned(), error.to_string()));
                continue;
            }
            Err(_) => return Err(Error::Connection(MSG_BAD_ANSWER.to_owned())),
        };
        let after = replacement.selector().unwrap_or_default().to_owned();
        agent::ensure_same_page(page, &job.page_token)?;
        page.evaluate(snapshot::preview_script(&patch::rule_css(&replacement)))?;
        let counts = agent::counts_of(page, &[job.selector.clone(), after.clone()])?;
        if counts[1] <= 0 && !last {
            rejected = Some((after, "it matched nothing on the page".to_owned()));
            continue;
        }
        let proposal = RepairProposal {
            id,
            recipe_id: job.recipe_id.clone(),
            recipe_name: job.recipe_name.clone(),
            rule_id: job.rule.id().to_owned(),
            rule_label: job.rule.label().to_owned(),
            summary,
            before: job.selector.clone(),
            after,
            before_matches: counts[0],
            after_matches: counts[1],
            diff: diff_rules(&job.rule, &replacement)?,
        };
        if let Some(stored) = repairs.jobs().get_mut(&id) {
            stored.proposed = Some(replacement);
        }
        return Ok(proposal);
    }
    Err(Error::Connection(MSG_BAD_ANSWER.to_owned()))
}

/// The two rules as pretty JSON, compared line by line.
fn diff_rules(before: &Rule, after: &Rule) -> Result<Vec<DiffLine>> {
    let before = serde_json::to_string_pretty(before)?;
    let after = serde_json::to_string_pretty(after)?;
    Ok(diff_lines(
        &before.lines().collect::<Vec<_>>(),
        &after.lines().collect::<Vec<_>>(),
    ))
}

/// A line diff by longest common subsequence; rules are a few dozen lines at most.
fn diff_lines(before: &[&str], after: &[&str]) -> Vec<DiffLine> {
    let mut lcs = vec![vec![0usize; after.len() + 1]; before.len() + 1];
    for i in (0..before.len()).rev() {
        for j in (0..after.len()).rev() {
            lcs[i][j] = if before[i] == after[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let line = |kind, text: &str| DiffLine {
        kind,
        text: text.to_owned(),
    };
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::new();
    while i < before.len() || j < after.len() {
        if i < before.len() && j < after.len() && before[i] == after[j] {
            out.push(line(DiffKind::Same, before[i]));
            i += 1;
            j += 1;
        } else if i < before.len() && (j == after.len() || lcs[i + 1][j] >= lcs[i][j + 1]) {
            out.push(line(DiffKind::Removed, before[i]));
            i += 1;
        } else {
            out.push(line(DiffKind::Added, after[j]));
            j += 1;
        }
    }
    out
}

/// Takes the preview off the page and forgets the request. The recipe was never touched.
pub fn reject(repairs: &RuleRepairs, page: &impl Page, id: Uuid) {
    repairs.discard(id);
    let _ = page.evaluate(snapshot::clear_preview_script());
}

/// Works out what accepting means and drops the job. Saving and reloading are the caller's, so a
/// failure there leaves the recipe as it was.
pub fn accept(repairs: &RuleRepairs, page: &impl Page, id: Uuid) -> Result<Accepted> {
    let job = repairs.get(id)?;
    let replacement = job
        .proposed
        .ok_or_else(|| Error::Connection(MSG_NO_JOB.to_owned()))?;
    repairs.discard(id);
    let _ = page.evaluate(snapshot::clear_preview_script());
    Ok(Accepted {
        recipe_id: job.recipe_id,
        expected: job.rule,
        replacement,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    };

    use super::*;
    use crate::ai::ProviderKind;
    use crate::recipes::Recipe;

    const RECIPE: &str = r#"{"schema":2,"id":"custom.example.org","name":"Example","version":"1.0.0","origin":"ai","tags":["desktop","mobile"],
        "match":["https://www.example.org/*"],
        "options":[{"id":"promo","label":"Hide promo","description":"The promo box.","group":"content","default":true}],
        "rules":[{"id":"promo-box","label":"Promo box","type":"hide","option":"promo","expect":"match","target":{"css":".promo-old"}}]}"#;

    const SNAPSHOT: &str = r#"{"v":1,"host":"www.example.org","path":"/","w":390,"vw":"phone","sl":false,"tr":false,"root":{"t":"body","k":[{"t":"div","c":["promo-new"],"x":"Write to jane@example.org"},{"t":"a","x":"Contact","h":"/contact?token=abcdef0123456789abcdef"}]}}"#;

    fn recipe() -> Recipe {
        Recipe::parse(RECIPE).unwrap()
    }

    fn provider() -> ProviderConfig {
        ProviderConfig {
            id: Uuid::new_v4(),
            name: "Test".into(),
            kind: ProviderKind::OpenAiCompatible,
            base_url: "https://example.test/v1".into(),
            model: Some("m".into()),
        }
    }

    struct FakePage {
        counts: Mutex<Vec<Vec<i64>>>,
        log: Mutex<Vec<String>>,
        moved: AtomicBool,
    }

    impl FakePage {
        fn new(counts: Vec<Vec<i64>>) -> Self {
            Self {
                counts: Mutex::new(counts),
                log: Mutex::new(Vec::new()),
                moved: AtomicBool::new(false),
            }
        }

        fn previews(&self) -> Vec<String> {
            self.log
                .lock()
                .unwrap()
                .iter()
                .filter(|script| script.contains("s.textContent="))
                .cloned()
                .collect()
        }

        fn cleared(&self) -> bool {
            self.log
                .lock()
                .unwrap()
                .last()
                .is_some_and(|script| *script == snapshot::clear_preview_script())
        }
    }

    impl Page for FakePage {
        fn evaluate(&self, script: String) -> Result<String> {
            self.log.lock().unwrap().push(script.clone());
            if script == snapshot::SNAPSHOT_SCRIPT {
                Ok(SNAPSHOT.to_owned())
            } else if script.starts_with(agent::PAGE_CHECK_PREFIX) {
                Ok((!self.moved.load(Ordering::SeqCst)).to_string())
            } else if script.starts_with(snapshot::COUNT_SCRIPT_PREFIX) {
                Ok(serde_json::to_string(&self.counts.lock().unwrap().remove(0)).unwrap())
            } else {
                Ok("null".to_owned())
            }
        }
    }

    struct FakeModel {
        answers: Mutex<Vec<String>>,
        prompts: Mutex<Vec<String>>,
    }

    impl FakeModel {
        fn new(answers: &[&str]) -> Self {
            Self {
                answers: Mutex::new(answers.iter().map(|a| (*a).to_owned()).collect()),
                prompts: Mutex::new(Vec::new()),
            }
        }
    }

    impl Model for FakeModel {
        async fn complete(&self, prompt: &prompt::Prompt, _schema: &Value) -> Result<String> {
            self.prompts.lock().unwrap().push(prompt.user.clone());
            Ok(self.answers.lock().unwrap().remove(0))
        }
    }

    fn answer(selector: &str) -> String {
        json!({"summary": "The promo box now has a new class.", "selector": selector}).to_string()
    }

    fn run<F: Future>(future: F) -> F::Output {
        tauri::async_runtime::block_on(future)
    }

    fn prepared(repairs: &RuleRepairs, page: &FakePage) -> PreparedRepair {
        prepare(repairs, page, &recipe(), "promo-box", provider()).unwrap()
    }

    #[test]
    fn preparing_sends_nothing_and_shows_the_redacted_snapshot_and_the_rule() {
        let repairs = RuleRepairs::default();
        let page = FakePage::new(vec![]);
        let prepared = prepared(&repairs, &page);
        assert!(prepared.payload.contains(".promo-old"));
        assert!(prepared.payload.contains("Promo box"));
        assert!(prepared.payload.contains("promo-new"));
        assert!(!prepared.payload.contains("jane@example.org"));
        assert!(!prepared.payload.contains("abcdef0123456789abcdef"));
        assert!(
            page.previews().is_empty(),
            "no preview before the user sends"
        );
        assert!(repairs.get(prepared.id).unwrap().proposed.is_none());
    }

    #[test]
    fn only_a_recipe_the_user_made_and_a_selector_rule_can_be_repaired() {
        let repairs = RuleRepairs::default();
        let page = FakePage::new(vec![]);
        let mut installed = recipe();
        installed.id = "market.example".into();
        assert!(prepare(&repairs, &page, &installed, "promo-box", provider()).is_err());
        assert!(prepare(&repairs, &page, &recipe(), "missing", provider()).is_err());
    }

    #[test]
    fn a_good_answer_is_previewed_and_nothing_is_accepted_until_asked() {
        let repairs = RuleRepairs::default();
        let page = FakePage::new(vec![vec![0, 1]]);
        let prepared = prepared(&repairs, &page);
        let model = FakeModel::new(&[&answer(".promo-new")]);
        let proposal = run(send(&repairs, &page, &model, prepared.id)).unwrap();
        assert_eq!(proposal.before, ".promo-old");
        assert_eq!(proposal.after, ".promo-new");
        assert_eq!((proposal.before_matches, proposal.after_matches), (0, 1));
        assert!(page.previews()[0].contains(".promo-new{display:none!important;}"));
        let changed: Vec<_> = proposal
            .diff
            .iter()
            .filter(|line| line.kind != DiffKind::Same)
            .map(|line| (line.kind, line.text.trim()))
            .collect();
        assert_eq!(
            changed,
            [
                (DiffKind::Removed, r#""css": ".promo-old""#),
                (DiffKind::Added, r#""css": ".promo-new""#)
            ]
        );
        assert!(repairs.get(prepared.id).unwrap().proposed.is_some());
    }

    #[test]
    fn accepting_yields_only_the_selected_rule_with_everything_else_unchanged() {
        let repairs = RuleRepairs::default();
        let page = FakePage::new(vec![vec![0, 2]]);
        let prepared = prepared(&repairs, &page);
        let model = FakeModel::new(&[&answer(".promo-new")]);
        run(send(&repairs, &page, &model, prepared.id)).unwrap();
        let accepted = accept(&repairs, &page, prepared.id).unwrap();
        assert_eq!(accepted.recipe_id, "custom.example.org");
        assert_eq!(accepted.expected, recipe().rules[0]);
        assert_eq!(
            accepted.replacement,
            recipe().rules[0].retargeted(".promo-new").unwrap()
        );
        assert_eq!(accepted.replacement.id(), "promo-box");
        assert_eq!(accepted.replacement.option(), Some("promo"));
        assert!(page.cleared());
        assert!(repairs.get(prepared.id).is_err());
    }

    #[test]
    fn rejecting_clears_the_preview_and_forgets_the_proposal() {
        let repairs = RuleRepairs::default();
        let page = FakePage::new(vec![vec![0, 1]]);
        let prepared = prepared(&repairs, &page);
        let model = FakeModel::new(&[&answer(".promo-new")]);
        run(send(&repairs, &page, &model, prepared.id)).unwrap();
        reject(&repairs, &page, prepared.id);
        assert!(page.cleared());
        assert!(accept(&repairs, &page, prepared.id).is_err());
    }

    #[test]
    fn nothing_can_be_accepted_before_a_proposal_exists() {
        let repairs = RuleRepairs::default();
        let page = FakePage::new(vec![]);
        let prepared = prepared(&repairs, &page);
        assert!(accept(&repairs, &page, prepared.id).is_err());
    }

    #[test]
    fn a_selector_that_matches_nothing_is_retried_with_the_same_snapshot() {
        let repairs = RuleRepairs::default();
        let page = FakePage::new(vec![vec![0, 0], vec![0, 3]]);
        let prepared = prepared(&repairs, &page);
        let model = FakeModel::new(&[&answer(".guess"), &answer(".promo-new")]);
        let proposal = run(send(&repairs, &page, &model, prepared.id)).unwrap();
        assert_eq!(proposal.after, ".promo-new");
        let prompts = model.prompts.lock().unwrap();
        assert_eq!(prompts.len(), 2);
        assert!(prompts[1].contains("`.guess`") && prompts[1].contains("matched nothing"));
        let snapshot_part =
            |prompt: &str| prompt[prompt.find("=== SNAPSHOT START").unwrap()..].to_owned();
        assert_eq!(snapshot_part(&prompts[0]), snapshot_part(&prompts[1]));
    }

    #[test]
    fn an_invalid_answer_is_retried_then_refused_and_nothing_is_previewed() {
        let repairs = RuleRepairs::default();
        let page = FakePage::new(vec![]);
        let prepared = prepared(&repairs, &page);
        let bad = [
            answer("body"),
            answer(".promo-old"),
            answer("div { color: red }"),
        ];
        let model = FakeModel::new(&[&bad[0], &bad[1], &bad[2]]);
        let error = run(send(&repairs, &page, &model, prepared.id)).unwrap_err();
        assert!(error.to_string().contains("expected form"), "{error}");
        assert!(page.previews().is_empty());
        assert!(repairs.get(prepared.id).unwrap().proposed.is_none());
    }

    #[test]
    fn answers_with_extra_fields_or_script_are_refused() {
        let rule = recipe().rules[0].clone();
        assert!(
            parse_repair(
                r#"{"summary":"x","selector":".a","script":"alert(1)"}"#,
                &rule
            )
            .is_err()
        );
        assert!(parse_repair(r#"{"summary":"x","selector":""}"#, &rule).is_err());
        assert!(parse_repair(r#"{"summary":"x\u0007","selector":".a"}"#, &rule).is_err());
        assert!(parse_repair(&answer("html"), &rule).is_err());
        assert!(parse_repair(&answer(".a"), &rule).is_ok());
        let fenced = format!("```json\n{}\n```", answer(".a"));
        assert!(parse_repair(&fenced, &rule).is_ok());
    }

    #[test]
    fn a_page_that_changed_since_the_snapshot_is_not_previewed_or_proposed_on() {
        let repairs = RuleRepairs::default();
        let page = FakePage::new(vec![]);
        let prepared = prepared(&repairs, &page);
        page.moved.store(true, Ordering::SeqCst);
        let model = FakeModel::new(&[&answer(".promo-new")]);
        let error = run(send(&repairs, &page, &model, prepared.id)).unwrap_err();
        assert!(error.to_string().contains("page changed"), "{error}");
        assert!(page.previews().is_empty());
    }

    #[test]
    fn cancelling_while_the_model_thinks_stops_before_the_page_is_touched() {
        struct CancelModel<'a>(&'a RuleRepairs, Uuid);
        impl Model for CancelModel<'_> {
            async fn complete(&self, _: &prompt::Prompt, _: &Value) -> Result<String> {
                reject(self.0, &FakePage::new(vec![]), self.1);
                Ok(answer(".promo-new"))
            }
        }
        let repairs = RuleRepairs::default();
        let page = FakePage::new(vec![]);
        let prepared = prepared(&repairs, &page);
        let error = run(send(
            &repairs,
            &page,
            &CancelModel(&repairs, prepared.id),
            prepared.id,
        ))
        .unwrap_err();
        assert!(error.to_string().contains("cancelled"), "{error}");
        assert!(page.previews().is_empty());
    }

    #[test]
    fn the_diff_marks_only_what_changed() {
        let diff = diff_lines(&["a", "b", "c"], &["a", "x", "c", "d"]);
        let kinds: Vec<_> = diff
            .iter()
            .map(|line| (line.kind, line.text.as_str()))
            .collect();
        assert_eq!(
            kinds,
            [
                (DiffKind::Same, "a"),
                (DiffKind::Removed, "b"),
                (DiffKind::Added, "x"),
                (DiffKind::Same, "c"),
                (DiffKind::Added, "d"),
            ]
        );
        assert!(diff_lines(&[], &[]).is_empty());
    }
}
