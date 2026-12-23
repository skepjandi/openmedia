//! What people made of the bundled recipes and collectors: download counts, likes, dislikes and
//! reviews, kept by our Worker. Totals and reviews are read without an account. Voting, reviewing
//! and reporting use the GitHub sign-in that sharing uses. A download is counted by an empty
//! request that names only the item. Only ids that ship in the app are ever sent or shown.

use std::time::{Duration, Instant};

use reqwest::Method;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tauri::{AppHandle, State};

use super::commands::{StartedShare, open_in_browser};
use super::{REMEMBERED_SECRET, Shares, follow, is_login, is_token, remembered};
use crate::commands::Secrets;
use crate::error::Result;
use crate::incognito::Incognito;
use crate::library::Library;
use crate::recipes::is_plain_text;
use crate::secrets::SecretStore;

/// How long the totals are kept before the libraries ask for them again.
const TOTALS_TTL: Duration = Duration::from_secs(5 * 60);
const MAX_REVIEW_CHARS: usize = 500;
const REVIEW_ID_CHARS: usize = 22;

/// Serialized as these stable codes; the shell has the sentence for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FeedbackError {
    #[error("feedback-sign-in")]
    SignIn,
    #[error("feedback-blocked")]
    Blocked,
    #[error("feedback-refused")]
    Refused,
    #[error("feedback-busy")]
    Busy,
    #[error("feedback-offline")]
    Offline,
    #[error("feedback-unavailable")]
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Recipe,
    Collector,
}

impl ItemKind {
    fn collection(self) -> &'static str {
        match self {
            Self::Recipe => "recipes",
            Self::Collector => "collectors",
        }
    }

    fn ships(self, id: &str) -> bool {
        match self {
            Self::Recipe => crate::recipes::bundled::find(id).is_some(),
            Self::Collector => crate::collectors::bundled::all()
                .iter()
                .any(|bundled| bundled.collector.id == id),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Totals {
    pub kind: ItemKind,
    pub id: String,
    pub downloads: u32,
    pub likes: u32,
    pub dislikes: u32,
    pub reviews: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnVote {
    pub kind: ItemKind,
    pub id: String,
    pub value: i8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnReview {
    pub kind: ItemKind,
    pub id: String,
    pub text: String,
    /// Reports or a maintainer took it down: only its author still sees it.
    pub hidden: bool,
}

/// The signed-in account's own votes and reviews.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Mine {
    pub login: String,
    pub votes: Vec<OwnVote>,
    pub reviews: Vec<OwnReview>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub id: String,
    pub login: String,
    pub text: String,
    /// Unix seconds.
    pub created_at: i64,
    pub vote: Option<i8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReviewPage {
    pub reviews: Vec<Review>,
    pub next: Option<String>,
}

pub(super) struct CachedTotals {
    read: Instant,
    items: Vec<Totals>,
}

fn parse<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    serde_json::from_slice(bytes).map_err(|_| FeedbackError::Unavailable.into())
}

/// The entries that parse and that `keep` accepts; one odd entry never hides the rest.
fn checked<T: DeserializeOwned>(entries: Vec<Value>, keep: impl Fn(&T) -> bool) -> Vec<T> {
    entries
        .into_iter()
        .filter_map(|entry| serde_json::from_value(entry).ok())
        .filter(|entry| keep(entry))
        .collect()
}

fn item_path(kind: ItemKind, id: &str, leaf: &str) -> Result<String> {
    if !kind.ships(id) {
        return Err(FeedbackError::Refused.into());
    }
    Ok(format!("v1/library/{}/{id}/{leaf}", kind.collection()))
}

impl Shares {
    fn keep_totals(&self, new: Totals) {
        if let Some(cached) = self.totals().as_mut() {
            cached
                .items
                .retain(|item| (item.kind, &item.id) != (new.kind, &new.id));
            cached.items.push(new);
        }
    }

    /// A request made as the signed-in account. When the Worker no longer knows the sign-in it is
    /// forgotten here too, so the shell offers it again.
    async fn as_account(
        &self,
        store: &dyn SecretStore,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Vec<u8>> {
        let worker = self.worker().map_err(|_| FeedbackError::Unavailable)?;
        let account = remembered(store).ok_or(FeedbackError::SignIn)?;
        let answer = worker
            .library(method, path, Some(&account.token), body)
            .await;
        if matches!(answer, Err(FeedbackError::SignIn)) {
            store.delete(REMEMBERED_SECRET)?;
        }
        Ok(answer?)
    }

    /// A write to one item, answered with its new totals.
    async fn write(
        &self,
        store: &dyn SecretStore,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Totals> {
        let totals: Totals = parse(&self.as_account(store, method, path, body).await?)?;
        self.keep_totals(totals.clone());
        Ok(totals)
    }
}

/// Every item's totals, asked for in one request that does not say what the user looks at.
pub async fn totals(shares: &Shares) -> Result<Vec<Totals>> {
    if let Some(cached) = shares.totals().as_ref()
        && cached.read.elapsed() < TOTALS_TTL
    {
        return Ok(cached.items.clone());
    }
    #[derive(Deserialize)]
    struct Wire {
        items: Vec<Value>,
    }
    let worker = shares.worker().map_err(|_| FeedbackError::Unavailable)?;
    let bytes = worker
        .library(Method::GET, "v1/library/stats", None, None)
        .await?;
    let items = checked(parse::<Wire>(&bytes)?.items, |item: &Totals| {
        item.kind.ships(&item.id)
    });
    *shares.totals() = Some(CachedTotals {
        read: Instant::now(),
        items: items.clone(),
    });
    Ok(items)
}

/// None when nobody is signed in.
pub async fn mine(shares: &Shares, store: &dyn SecretStore) -> Result<Option<Mine>> {
    #[derive(Deserialize)]
    struct Wire {
        login: String,
        votes: Vec<Value>,
        reviews: Vec<Value>,
    }
    if remembered(store).is_none() {
        return Ok(None);
    }
    let answer = shares
        .as_account(store, Method::GET, "v1/library/mine", None)
        .await;
    if remembered(store).is_none() {
        return Ok(None);
    }
    let wire: Wire = parse(&answer?)?;
    if !is_login(&wire.login) {
        return Err(FeedbackError::Unavailable.into());
    }
    Ok(Some(Mine {
        login: wire.login,
        votes: checked(wire.votes, |vote: &OwnVote| matches!(vote.value, 1 | -1)),
        reviews: checked(wire.reviews, |review: &OwnReview| {
            is_plain_text(&review.text, MAX_REVIEW_CHARS)
        }),
    }))
}

/// A page's cursor: `<seconds>.<review id>`, as the Worker hands it out.
fn is_cursor(text: &str) -> bool {
    text.split_once('.').is_some_and(|(seconds, id)| {
        (1..=12).contains(&seconds.len())
            && seconds.bytes().all(|b| b.is_ascii_digit())
            && is_token(id, REVIEW_ID_CHARS, REVIEW_ID_CHARS)
    })
}

pub async fn reviews(
    shares: &Shares,
    kind: ItemKind,
    id: &str,
    before: Option<&str>,
) -> Result<ReviewPage> {
    #[derive(Deserialize)]
    struct Wire {
        reviews: Vec<Value>,
        next: Option<String>,
    }
    let mut path = item_path(kind, id, "reviews")?;
    if let Some(cursor) = before {
        if !is_cursor(cursor) {
            return Err(FeedbackError::Refused.into());
        }
        path = format!("{path}?before={cursor}");
    }
    let worker = shares.worker().map_err(|_| FeedbackError::Unavailable)?;
    let wire: Wire = parse(&worker.library(Method::GET, &path, None, None).await?)?;
    Ok(ReviewPage {
        reviews: checked(wire.reviews, |review: &Review| {
            is_token(&review.id, REVIEW_ID_CHARS, REVIEW_ID_CHARS)
                && is_login(&review.login)
                && is_plain_text(&review.text, MAX_REVIEW_CHARS)
                && matches!(review.vote, None | Some(1 | -1))
        }),
        next: wire.next.filter(|cursor| is_cursor(cursor)),
    })
}

/// Adds one to the item's public download count. Best effort: a count that does not arrive is
/// nothing the user has to hear about.
pub async fn count_download(shares: &Shares, kind: ItemKind, id: &str) {
    let (Ok(worker), Ok(path)) = (shares.worker(), item_path(kind, id, "downloads")) else {
        return;
    };
    if worker
        .library(Method::POST, &path, None, None)
        .await
        .is_err()
    {
        return;
    }
    let known = shares.totals().as_ref().map(|cached| {
        cached
            .items
            .iter()
            .find(|item| item.kind == kind && item.id == id)
            .cloned()
    });
    if let Some(known) = known {
        let mut item = known.unwrap_or(Totals {
            kind,
            id: id.to_owned(),
            downloads: 0,
            likes: 0,
            dislikes: 0,
            reviews: 0,
        });
        item.downloads = item.downloads.saturating_add(1);
        shares.keep_totals(item);
    }
}

pub async fn vote(
    shares: &Shares,
    store: &dyn SecretStore,
    kind: ItemKind,
    id: &str,
    value: i8,
) -> Result<Totals> {
    let path = item_path(kind, id, "vote")?;
    let body = json!({ "value": value.signum() });
    shares.write(store, Method::PUT, &path, Some(&body)).await
}

pub async fn save_review(
    shares: &Shares,
    store: &dyn SecretStore,
    kind: ItemKind,
    id: &str,
    text: &str,
) -> Result<Totals> {
    let path = item_path(kind, id, "review")?;
    let body = json!({ "text": text });
    shares.write(store, Method::PUT, &path, Some(&body)).await
}

pub async fn delete_review(
    shares: &Shares,
    store: &dyn SecretStore,
    kind: ItemKind,
    id: &str,
) -> Result<Totals> {
    let path = item_path(kind, id, "review")?;
    shares.write(store, Method::DELETE, &path, None).await
}

pub async fn report(shares: &Shares, store: &dyn SecretStore, review_id: &str) -> Result<()> {
    if !is_token(review_id, REVIEW_ID_CHARS, REVIEW_ID_CHARS) {
        return Err(FeedbackError::Refused.into());
    }
    let path = format!("v1/library/reviews/{review_id}/report");
    shares
        .as_account(store, Method::POST, &path, None)
        .await
        .map(drop)
}

/// Opens the GitHub sign-in in the system browser without sharing anything. The returned id is
/// followed and cancelled like a share's.
pub async fn sign_in(shares: &Shares, open: impl FnOnce(&str) -> Result<()>) -> Result<String> {
    let created = shares.worker()?.sign_in().await?;
    follow(shares, created, open)
}

#[tauri::command]
pub async fn feedback_totals(shares: State<'_, Shares>) -> Result<Vec<Totals>> {
    totals(&shares).await
}

#[tauri::command]
pub async fn feedback_mine(
    shares: State<'_, Shares>,
    secrets: State<'_, Secrets>,
) -> Result<Option<Mine>> {
    mine(&shares, secrets.0.as_ref()).await
}

#[tauri::command]
pub async fn feedback_reviews(
    shares: State<'_, Shares>,
    kind: ItemKind,
    id: String,
    before: Option<String>,
) -> Result<ReviewPage> {
    reviews(&shares, kind, &id, before.as_deref()).await
}

/// The shell calls this after the user added an item. Nothing is sent in Incognito or while the
/// user has counting switched off.
#[tauri::command]
pub async fn feedback_count_download(
    shares: State<'_, Shares>,
    library: State<'_, Library>,
    incognito: State<'_, Incognito>,
    kind: ItemKind,
    id: String,
) -> Result<()> {
    if library.count_downloads()? && !incognito.is_active() {
        count_download(&shares, kind, &id).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn feedback_vote(
    shares: State<'_, Shares>,
    secrets: State<'_, Secrets>,
    kind: ItemKind,
    id: String,
    value: i8,
) -> Result<Totals> {
    vote(&shares, secrets.0.as_ref(), kind, &id, value).await
}

#[tauri::command]
pub async fn feedback_save_review(
    shares: State<'_, Shares>,
    secrets: State<'_, Secrets>,
    kind: ItemKind,
    id: String,
    text: String,
) -> Result<Totals> {
    save_review(&shares, secrets.0.as_ref(), kind, &id, &text).await
}

#[tauri::command]
pub async fn feedback_delete_review(
    shares: State<'_, Shares>,
    secrets: State<'_, Secrets>,
    kind: ItemKind,
    id: String,
) -> Result<Totals> {
    delete_review(&shares, secrets.0.as_ref(), kind, &id).await
}

#[tauri::command]
pub async fn feedback_report(
    shares: State<'_, Shares>,
    secrets: State<'_, Secrets>,
    review_id: String,
) -> Result<()> {
    report(&shares, secrets.0.as_ref(), &review_id).await
}

#[tauri::command]
pub async fn feedback_sign_in(app: AppHandle, shares: State<'_, Shares>) -> Result<StartedShare> {
    let id = sign_in(&shares, |url| open_in_browser(&app, url)).await?;
    Ok(StartedShare { id })
}

/// Whether adding a recipe or collector adds one to its public download count.
#[tauri::command]
pub fn set_count_downloads(library: State<'_, Library>, enabled: bool) -> Result<()> {
    library.set_count_downloads(enabled)
}
