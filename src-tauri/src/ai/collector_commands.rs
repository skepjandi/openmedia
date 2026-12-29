//! The shell's commands for the collector assistant. Shell-only, Pro-gated, and every model call goes
//! through Rust: the key is read here and nowhere else.

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_siteview::SiteviewExt;
use uuid::Uuid;

use super::ProviderConfig;
use super::collector_agent::{self, AuthorReply, AuthorRequest, Authoring, Brain, Context, Step};
use super::data_agent::{self, DataChats, DataReply, DataRequest};
use super::prompt::AttachedTab;
use super::provider::{self, ModelReply, ToolDefinition, Turn};
use super::tabs::MAX_ATTACHED_TABS;
use super::widget_agent::{self, WidgetReply, WidgetRequest};
use crate::collectors::Collectors;
use crate::collectors::commands::{self as collector_commands, NetRuntime};
use crate::collectors::preview::Previews;
use crate::commands::{Secrets, SessionPage, active_provider, redacted_page_snapshot};
use crate::entitlement::Entitlement;
use crate::error::{Error, Result};
use crate::library::Library;

pub const STEP_EVENT: &str = "collector-author:step";
/// Bytes the provider adds around the messages: the tool definitions.
const TOOL_OVERHEAD_TOKENS: usize = 700;

struct ProviderBrain {
    config: ProviderConfig,
    key: zeroize::Zeroizing<String>,
}

impl Brain for ProviderBrain {
    fn step(
        &self,
        system: &str,
        tools: &[ToolDefinition],
        turns: &[Turn],
    ) -> impl Future<Output = Result<ModelReply>> + Send {
        let (system, tools, turns) = (system.to_owned(), tools.to_vec(), turns.to_vec());
        async move {
            provider::complete_with_tools(&self.config, &self.key, &system, &tools, &turns).await
        }
    }
}

/// Reads and redacts the tabs the user attached. Only tabs of the profile in use qualify.
fn attached_tabs(app: &AppHandle, tab_ids: &[String]) -> Result<Vec<AttachedTab>> {
    if tab_ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut sessions = app.siteview().list_sessions();
    let profile = sessions
        .iter()
        .find(|session| session.active)
        .map(|session| session.profile.clone())
        .ok_or_else(|| Error::Connection("The active tab could not be read.".into()))?;
    sessions.retain(|session| session.profile == profile);
    let mut tabs_read = Vec::new();
    for id in tab_ids.iter().take(MAX_ATTACHED_TABS) {
        let session = sessions
            .iter()
            .find(|session| &session.session == id)
            .ok_or_else(|| Error::Connection("A selected tab is no longer open.".into()))?;
        let snapshot = redacted_page_snapshot(&SessionPage { app, session: id })?;
        let text = snapshot.to_text();
        tabs_read.push(AttachedTab {
            title: session.title.clone(),
            host: snapshot.host,
            path: snapshot.path,
            snapshot: text,
        });
    }
    Ok(tabs_read)
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn collector_author_send(
    app: AppHandle,
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    entitlement: State<'_, Entitlement>,
    collectors: State<'_, Collectors>,
    previews: State<'_, Previews>,
    authoring: State<'_, Authoring>,
    request: AuthorRequest,
) -> Result<AuthorReply> {
    entitlement.require_pro()?;
    let (config, key) = active_provider(&library, &secrets).await?;
    let attached = attached_tabs(&app, &request.tab_ids)?;
    let emitter = app.clone();
    let on_step = move |step: Step| {
        let _ = emitter.emit(STEP_EVENT, step);
    };
    let runtime = NetRuntime { app: app.clone() };
    let brain = ProviderBrain { config, key };
    let ctx = Context {
        runtime: &runtime,
        brain: &brain,
        collectors: &collectors,
        previews: &previews,
        authoring: &authoring,
        pro: true,
        on_step: &on_step,
    };
    collector_agent::send(&ctx, &request, &attached).await
}

/// The widget assistant: one model call, Pro only, answered as a validated proposal or a plain
/// "cannot". The key is read here and nowhere else.
#[tauri::command]
pub async fn widget_author_send(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    entitlement: State<'_, Entitlement>,
    collectors: State<'_, Collectors>,
    request: WidgetRequest,
) -> Result<WidgetReply> {
    entitlement.require_pro()?;
    let (config, key) = active_provider(&library, &secrets).await?;
    let brain = ProviderBrain { config, key };
    widget_agent::send(
        &brain,
        &collectors,
        true,
        &request,
        crate::collectors::now(),
    )
    .await
}

/// What `widget_author_send` would send, shown before it is sent. Nothing leaves.
#[tauri::command]
pub fn widget_author_preview(
    entitlement: State<'_, Entitlement>,
    collectors: State<'_, Collectors>,
    request: WidgetRequest,
) -> Result<String> {
    entitlement.require_pro()?;
    widget_agent::payload(&collectors, true, &request)
}

/// Saves an accepted widget for one of the user's own collectors. The widget is validated again
/// here: the shell is not trusted to have shown only what passed.
#[tauri::command]
pub fn widget_author_accept_collector(
    app: AppHandle,
    entitlement: State<'_, Entitlement>,
    collectors: State<'_, Collectors>,
    collector_id: String,
    widget: serde_json::Value,
) -> Result<()> {
    let pro = entitlement.require_pro().is_ok();
    let entry = collectors
        .entry(&collector_id)?
        .filter(|entry| entry.available(pro))
        .ok_or_else(|| Error::Collector("no such collector".into()))?;
    if entry.origin != crate::collectors::Origin::Local {
        return Err(Error::Collector(
            "only your own collectors can be changed".into(),
        ));
    }
    let widget: crate::collectors::schema::Widget = serde_json::from_value(widget)
        .map_err(|error| Error::Collector(format!("widget: {error}")))?;
    let updated = widget_agent::with_widget(&entry.collector, &widget)?;
    collectors.save_local(&updated, pro)?;
    let _ = app.emit(collector_commands::CHANGED_EVENT, vec![collector_id]);
    collector_commands::refresh_widgets(&app);
    Ok(())
}

#[derive(Serialize)]
pub struct Accepted {
    id: String,
}

#[tauri::command]
pub fn collector_author_accept(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    previews: State<'_, Previews>,
    authoring: State<'_, Authoring>,
    entitlement: State<'_, Entitlement>,
    proposal_id: Uuid,
) -> Result<Accepted> {
    let pro = entitlement.require_pro().is_ok();
    let id = collector_agent::accept(&collectors, &previews, &authoring, proposal_id, pro)?;
    let _ = app.emit(collector_commands::CHANGED_EVENT, vec![id.clone()]);
    collector_commands::refresh_widgets(&app);
    let runner = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = collector_commands::run_due(&runner).await;
    });
    Ok(Accepted { id })
}

#[tauri::command]
pub fn collector_author_discard(
    previews: State<'_, Previews>,
    authoring: State<'_, Authoring>,
    proposal_id: Uuid,
) {
    collector_agent::discard(&previews, &authoring, proposal_id);
}

#[tauri::command]
pub fn collector_author_reset(authoring: State<'_, Authoring>, chat_id: String) {
    authoring.reset(&chat_id);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PayloadPreview {
    payload: String,
    token_estimate: u32,
}

/// What the first model call would carry, for the *preview before send* setting. Nothing leaves.
#[tauri::command]
pub fn collector_author_preview(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    authoring: State<'_, Authoring>,
    entitlement: State<'_, Entitlement>,
    request: AuthorRequest,
) -> Result<PayloadPreview> {
    let pro = entitlement.require_pro().is_ok();
    if !pro {
        return Err(Error::ProRequired);
    }
    let attached = attached_tabs(&app, &request.tab_ids)?;
    let payload =
        collector_agent::preview_payload(&authoring, &collectors, pro, &request, &attached)?;
    let bytes = collector_agent::system_prompt().len() + payload.len();
    let token_estimate =
        u32::try_from(bytes.div_ceil(4) + TOOL_OVERHEAD_TOKENS).unwrap_or(u32::MAX);
    Ok(PayloadPreview {
        payload,
        token_estimate,
    })
}

pub const DATA_STEP_EVENT: &str = "collector-data:step";

/// Answers a question about the data one collector has gathered. Pro-gated; the model reads the
/// stored data only through the skills in `collectors::ask`.
#[tauri::command]
pub async fn collector_data_ask(
    app: AppHandle,
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    entitlement: State<'_, Entitlement>,
    collectors: State<'_, Collectors>,
    chats: State<'_, DataChats>,
    request: DataRequest,
) -> Result<DataReply> {
    entitlement.require_pro()?;
    let (config, key) = active_provider(&library, &secrets).await?;
    let emitter = app.clone();
    let on_step = move |step: Step| {
        let _ = emitter.emit(DATA_STEP_EVENT, step);
    };
    let brain = ProviderBrain { config, key };
    let ctx = data_agent::Context {
        brain: &brain,
        collectors: &collectors,
        chats: &chats,
        pro: true,
        now: crate::collectors::now(),
        on_step: &on_step,
    };
    data_agent::send(&ctx, &request).await
}

/// What the first model call would carry, for the *preview before send* setting. Nothing leaves.
#[tauri::command]
pub fn collector_data_preview(
    collectors: State<'_, Collectors>,
    chats: State<'_, DataChats>,
    entitlement: State<'_, Entitlement>,
    request: DataRequest,
) -> Result<PayloadPreview> {
    entitlement.require_pro()?;
    let payload = data_agent::preview_payload(
        &chats,
        &collectors,
        true,
        crate::collectors::now(),
        &request,
    )?;
    let bytes = data_agent::system_prompt().len() + payload.len();
    let token_estimate =
        u32::try_from(bytes.div_ceil(4) + data_agent::TOOL_OVERHEAD_TOKENS).unwrap_or(u32::MAX);
    Ok(PayloadPreview {
        payload,
        token_estimate,
    })
}

#[tauri::command]
pub fn collector_data_reset(chats: State<'_, DataChats>, chat_id: String) {
    chats.reset(&chat_id);
}
