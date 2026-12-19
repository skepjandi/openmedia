//! The shell's commands for collectors. Shell-only: no capability gives a site view any of them.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use uuid::Uuid;

use super::alerts::AlertRule;
use super::dashboard::{self, Ctx, DashboardPage, ItemDetail, PanelOut, TableCtx};
use super::engine::Progress;
use super::preview::Previews;
use super::schema::Collector;
use super::sinks::Transport;
use super::{
    Collectors, ExportFormat, ExportScope, Fetched, Item, OutboxRow, RunReport, Runtime,
    SinkConfig, SinkState, fetch, now, render, widgets,
};
use crate::entitlement::Entitlement;
use crate::error::{Error, Result};

pub const CHANGED_EVENT: &str = "collectors:changed";
pub const PROGRESS_EVENT: &str = "collectors:progress";
pub const ALERT_EVENT: &str = "collectors:alert";

fn is_pro(entitlement: &Entitlement) -> bool {
    entitlement.require_pro().is_ok()
}

/// The production runtime: pages are fetched from Rust, rendered ones through the siteview plugin.
pub struct NetRuntime {
    pub app: AppHandle,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgressEvent<'a> {
    id: &'a str,
    requests: u32,
    max_requests: u32,
    records: u32,
}

impl Runtime for NetRuntime {
    fn get(&self, url: &url::Url) -> impl Future<Output = Result<Fetched>> + Send {
        let url = url.clone();
        async move { fetch::get(&url).await }
    }

    fn render(
        &self,
        url: &url::Url,
        wait_for: Option<&str>,
        timeout_ms: u32,
    ) -> impl Future<Output = Result<Fetched>> + Send {
        let app = self.app.clone();
        let url = url.clone();
        let wait_for = wait_for.map(str::to_owned);
        async move { render::render(&app, &url, wait_for.as_deref(), timeout_ms).await }
    }

    fn pause(&self, delay: std::time::Duration) -> impl Future<Output = ()> + Send {
        tokio::time::sleep(delay)
    }

    fn progress(&self, collector_id: &str, progress: Progress) {
        let _ = self.app.emit(
            PROGRESS_EVENT,
            ProgressEvent {
                id: collector_id,
                requests: progress.requests,
                max_requests: progress.max_requests,
                records: progress.records,
            },
        );
    }
    fn alert(&self, collector_id: &str) {
        let _ = self.app.emit(ALERT_EVENT, collector_id);
    }

    async fn sink_secret(&self, id: Uuid) -> Result<zeroize::Zeroizing<String>> {
        self.app
            .state::<crate::commands::Secrets>()
            .0
            .get(id)?
            .ok_or_else(|| Error::Collector("sink credential is missing".into()))
    }

    async fn sink_send(&self, sink: &SinkState, rows: &[OutboxRow], secret: &str) -> Result<()> {
        let secrets = self.app.state::<crate::commands::Secrets>();
        super::sinks::NetworkTransport {
            secrets: secrets.0.as_ref(),
        }
        .send(sink, rows, secret)
        .await
    }

    async fn sink_test(&self, sink: &SinkConfig, secret: &str) -> Result<()> {
        let secrets = self.app.state::<crate::commands::Secrets>();
        super::sinks::NetworkTransport {
            secrets: secrets.0.as_ref(),
        }
        .test(sink, secret)
        .await
    }
}

fn announce(app: &AppHandle, ids: &[String]) {
    if !ids.is_empty() {
        let _ = app.emit(CHANGED_EVENT, ids);
    }
}

#[cfg(mobile)]
fn widget_snapshot_for_native(
    app: &AppHandle,
    collectors: &Collectors,
    pro: bool,
    at: i64,
) -> Result<widgets::Snapshot> {
    use tauri_plugin_siteview::SiteviewExt;

    let widget_ids = collectors
        .local_widgets()?
        .iter()
        .map(|widget| widget.id().to_owned())
        .collect();
    let json = app
        .siteview()
        .widget_state_get(widget_ids)
        .map_err(|_| Error::Collector("cannot read widget state".into()))?;
    let state = super::local_widgets::WidgetsState::parse(Some(&json))?;
    collectors.widget_snapshot_with_state(pro, at, &state)
}

/// Rewrites the file the home-screen widgets read. Only phones have widgets.
pub fn refresh_widgets(app: &AppHandle) {
    #[cfg(mobile)]
    {
        let pro = is_pro(&app.state::<Entitlement>());
        let collectors = app.state::<Collectors>();
        if let Ok(snapshot) = widget_snapshot_for_native(app, &collectors, pro, now())
            && let Ok(json) = serde_json::to_string(&snapshot)
        {
            use tauri_plugin_siteview::SiteviewExt;
            let _ = app.siteview().write_widget_snapshot(json);
        }
    }
    #[cfg(not(mobile))]
    let _ = app;
}

/// Everything that follows a change to collector data: tell the shell, redraw widgets, send the
/// queued rows to the user's sinks.
async fn after_change(app: &AppHandle, ids: &[String]) {
    announce(app, ids);
    refresh_widgets(app);
    let _ = app
        .state::<Collectors>()
        .deliver_sinks(&NetRuntime { app: app.clone() })
        .await;
}

pub async fn run_due(app: &AppHandle) -> Result<Vec<String>> {
    let collectors = app.state::<Collectors>();
    let pro = is_pro(&app.state::<Entitlement>());
    let ran = collectors
        .run_due(&NetRuntime { app: app.clone() }, pro)
        .await?;
    if !ran.is_empty() {
        after_change(app, &ran).await;
    }
    Ok(ran)
}

/// Tells the OS how often to wake a background refresh, or to stop (Android WorkManager, iOS
/// BGAppRefreshTask). The data folder goes with it because an Android worker may run where Tauri
/// never started.
#[cfg(mobile)]
pub fn sync_background_schedule(app: &AppHandle) {
    use tauri_plugin_siteview::SiteviewExt;

    let pro = is_pro(&app.state::<Entitlement>());
    let period = app
        .state::<Collectors>()
        .background_period(pro)
        .ok()
        .flatten();
    if let Ok(dir) = app.path().app_data_dir() {
        let _ = app
            .siteview()
            .schedule_background_refresh(period, dir.to_string_lossy().into_owned());
    }
}

#[cfg(not(mobile))]
pub fn sync_background_schedule(_app: &AppHandle) {}

#[cfg(target_os = "ios")]
fn background_refresh_blocked(app: &AppHandle) -> bool {
    use tauri_plugin_siteview::SiteviewExt;
    app.siteview().background_refresh_blocked().unwrap_or(false)
}

#[cfg(not(target_os = "ios"))]
fn background_refresh_blocked(_app: &AppHandle) -> bool {
    false
}

/// The OS granted a short refresh slice: run what is due that needs no hidden page view, rewrite
/// the widget snapshot, and tell the OS the slice is over. Only when the user opted in.
#[cfg(mobile)]
fn listen_for_background_refresh(app: &AppHandle) {
    use tauri::Listener;
    use tauri_plugin_siteview::SiteviewExt;

    let handle = app.clone();
    app.listen(
        tauri_plugin_siteview::BACKGROUND_REFRESH_EVENT,
        move |event| {
            let seconds: u64 = serde_json::from_str(event.payload()).unwrap_or(0);
            let app = handle.clone();
            tauri::async_runtime::spawn(async move {
                let collectors = app.state::<Collectors>();
                let pro = is_pro(&app.state::<Entitlement>());
                let ok = match collectors.background_enabled() {
                    Ok(true) => collectors
                        .run_due_background(
                            &super::background::BackgroundRuntime,
                            pro,
                            std::time::Duration::from_secs(seconds),
                        )
                        .await
                        .is_ok(),
                    Ok(false) => true,
                    Err(_) => false,
                };
                refresh_widgets(&app);
                let _ = app.siteview().finish_background_refresh(ok);
            });
        },
    );
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundSettings {
    /// Whether this platform can refresh with the app closed.
    supported: bool,
    enabled: bool,
    /// The user switched background refresh off for the app in the system settings (iOS).
    os_blocked: bool,
    /// Collectors the user kept out of background refresh.
    off: Vec<String>,
}

#[tauri::command(async)]
pub fn collectors_background_get(
    app: AppHandle,
    collectors: State<'_, Collectors>,
) -> Result<BackgroundSettings> {
    let off = collectors
        .catalog()?
        .into_iter()
        .map(|entry| entry.collector.id)
        .filter(|id| collectors.background_off(id).unwrap_or(false))
        .collect();
    Ok(BackgroundSettings {
        supported: cfg!(mobile),
        enabled: collectors.background_enabled()?,
        os_blocked: background_refresh_blocked(&app),
        off,
    })
}

#[tauri::command]
pub fn collectors_background_set_enabled(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    enabled: bool,
) -> Result<()> {
    collectors.set_background_enabled(enabled)?;
    sync_background_schedule(&app);
    Ok(())
}

#[tauri::command]
pub fn collector_set_background(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    id: String,
    enabled: bool,
) -> Result<()> {
    collectors.set_background_off(&id, !enabled)?;
    sync_background_schedule(&app);
    Ok(())
}

/// Starts the timer: a tick a minute while the app is open.
pub fn start(app: &AppHandle) {
    #[cfg(mobile)]
    listen_for_background_refresh(app);
    sync_background_schedule(app);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(60));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            let _ = run_due(&app).await;
        }
    });
}

#[tauri::command]
pub fn collectors_list(
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
) -> Result<Vec<Item>> {
    collectors.items(is_pro(&entitlement), now())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectorDetail {
    definition: Collector,
    item: Item,
}

#[tauri::command]
pub fn collector_get(
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    id: String,
) -> Result<CollectorDetail> {
    let pro = is_pro(&entitlement);
    let entry = collectors
        .entry(&id)?
        .ok_or_else(|| Error::Collector("no such collector".into()))?;
    Ok(CollectorDetail {
        item: collectors.item_for(&id, pro, now())?,
        definition: entry.collector,
    })
}

#[tauri::command]
pub fn collector_alert_rule(
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    id: String,
) -> Result<Option<AlertRule>> {
    collectors.alert_rule(&id, is_pro(&entitlement))
}

#[tauri::command]
pub fn collector_set_alert_rule(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    id: String,
    rule: AlertRule,
) -> Result<()> {
    collectors.set_alert_rule(&id, &rule, is_pro(&entitlement))?;
    announce(&app, std::slice::from_ref(&id));
    Ok(())
}

#[tauri::command]
pub async fn collector_set_enabled(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    id: String,
    enabled: bool,
) -> Result<()> {
    collectors.set_enabled(&id, enabled, is_pro(&entitlement), now())?;
    announce(&app, std::slice::from_ref(&id));
    refresh_widgets(&app);
    sync_background_schedule(&app);
    if enabled {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let _ = run_due(&app).await;
        });
    }
    Ok(())
}

#[tauri::command]
pub fn collector_set_interval(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    id: String,
    minutes: u32,
) -> Result<()> {
    collectors.set_interval(&id, minutes, is_pro(&entitlement), now())?;
    announce(&app, std::slice::from_ref(&id));
    sync_background_schedule(&app);
    Ok(())
}

/// Runs one collector now and reports the outcome: a failed run is an error with its reason, and is
/// also recorded against the collector. A run of this collector that has stopped making progress
/// is ended and replaced, so pressing *Run now* is also the way to unstick one.
#[tauri::command]
pub async fn collector_run(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    id: String,
) -> Result<RunReport> {
    let result = collectors
        .run_now(&NetRuntime { app: app.clone() }, &id, is_pro(&entitlement))
        .await;
    after_change(&app, std::slice::from_ref(&id)).await;
    result
}

/// Called when the shell comes to the foreground.
#[tauri::command]
pub async fn collectors_tick(app: AppHandle) -> Result<Vec<String>> {
    run_due(&app).await
}

#[tauri::command]
pub fn collector_resume(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    id: String,
) -> Result<()> {
    collectors.resume(&id, is_pro(&entitlement), now())?;
    announce(&app, std::slice::from_ref(&id));
    Ok(())
}

#[tauri::command]
pub fn collector_clear_data(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    id: String,
) -> Result<()> {
    collectors.clear_data(&id, is_pro(&entitlement))?;
    announce(&app, std::slice::from_ref(&id));
    refresh_widgets(&app);
    Ok(())
}

#[tauri::command]
pub fn collector_add(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    id: String,
) -> Result<()> {
    collectors.add(&id, is_pro(&entitlement), now())?;
    announce(&app, std::slice::from_ref(&id));
    Ok(())
}

#[tauri::command]
pub fn collector_remove(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    secrets: State<'_, crate::commands::Secrets>,
    id: String,
) -> Result<()> {
    for secret in collectors.remove(&id, now())? {
        secrets.0.delete(secret)?;
    }
    announce(&app, std::slice::from_ref(&id));
    refresh_widgets(&app);
    Ok(())
}

#[derive(Serialize)]
pub struct Forked {
    id: String,
}

#[tauri::command]
pub fn collector_fork(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    id: String,
) -> Result<Forked> {
    let new_id = collectors.fork(&id, is_pro(&entitlement))?;
    announce(&app, &[id, new_id.clone()]);
    Ok(Forked { id: new_id })
}

/// Where a dashboard reads its data: a collector, or a proposal's throwaway test data.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Target {
    Collector { id: String },
    Proposal { id: Uuid },
}

#[tauri::command]
pub fn dashboard_page(
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    previews: State<'_, Previews>,
    target: Target,
    page_id: Option<String>,
) -> Result<DashboardPage> {
    match target {
        Target::Collector { id } => {
            collectors.dashboard_page(&id, page_id.as_deref(), is_pro(&entitlement), now())
        }
        Target::Proposal { id } => {
            let preview = previews
                .get(id)
                .ok_or_else(|| Error::Collector("that proposal expired".into()))?;
            dashboard::page(
                &Ctx {
                    store: &preview.store,
                    collector: &preview.collector,
                    state: &preview.state,
                    now: now(),
                },
                page_id.as_deref(),
            )
        }
    }
}

#[tauri::command]
pub fn dashboard_panel(
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    previews: State<'_, Previews>,
    target: Target,
    panel_id: String,
    ctx: Option<TableCtx>,
) -> Result<PanelOut> {
    let table = ctx.unwrap_or_default();
    match target {
        Target::Collector { id } => {
            collectors.dashboard_panel(&id, &panel_id, &table, is_pro(&entitlement), now())
        }
        Target::Proposal { id } => {
            let preview = previews
                .get(id)
                .ok_or_else(|| Error::Collector("that proposal expired".into()))?;
            dashboard::panel(
                &Ctx {
                    store: &preview.store,
                    collector: &preview.collector,
                    state: &preview.state,
                    now: now(),
                },
                &panel_id,
                &table,
            )
        }
    }
}

#[tauri::command]
pub fn item_detail(
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    previews: State<'_, Previews>,
    target: Target,
    key: String,
) -> Result<ItemDetail> {
    match target {
        Target::Collector { id } => collectors.item_detail(&id, &key, is_pro(&entitlement), now()),
        Target::Proposal { id } => {
            let preview = previews
                .get(id)
                .ok_or_else(|| Error::Collector("that proposal expired".into()))?;
            dashboard::item_detail(
                &Ctx {
                    store: &preview.store,
                    collector: &preview.collector,
                    state: &preview.state,
                    now: now(),
                },
                &key,
            )
        }
    }
}

#[tauri::command]
pub fn item_watch(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    id: String,
    key: String,
    watched: bool,
) -> Result<()> {
    collectors.set_watched(&id, &key, watched, now())?;
    announce(&app, std::slice::from_ref(&id));
    refresh_widgets(&app);
    Ok(())
}

/// Returns a Pro export as text for the shell to save or share.
#[tauri::command]
pub fn collector_export(
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    id: String,
    scope: ExportScope,
    format: ExportFormat,
    include_sensitive: bool,
) -> Result<String> {
    collectors.export(&id, scope, format, include_sensitive, is_pro(&entitlement))
}

#[tauri::command]
pub fn collector_sinks_list(
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
) -> Result<Vec<SinkState>> {
    entitlement.require_pro()?;
    collectors.sinks()
}

#[tauri::command]
pub fn collector_sink_save(
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    secrets: State<'_, crate::commands::Secrets>,
    config: SinkConfig,
    credential: String,
) -> Result<()> {
    entitlement.require_pro()?;
    #[cfg(any(target_os = "ios", target_os = "android"))]
    if config.kind != super::store::SinkKind::Http {
        return Err(Error::Collector(
            "database sinks are unavailable on mobile".into(),
        ));
    }
    let secret_id = collectors
        .sink_secret(config.id)?
        .unwrap_or_else(super::new_secret_id);
    secrets.0.set(secret_id, &credential)?;
    collectors.save_sink(&config, secret_id)
}

#[tauri::command]
pub fn collector_sink_delete(
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    secrets: State<'_, crate::commands::Secrets>,
    id: Uuid,
) -> Result<()> {
    entitlement.require_pro()?;
    if let Some(secret_id) = collectors.delete_sink(id)? {
        secrets.0.delete(secret_id)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn collector_sink_test(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    config: SinkConfig,
    credential: String,
) -> Result<()> {
    entitlement.require_pro()?;
    #[cfg(any(target_os = "ios", target_os = "android"))]
    if config.kind != super::store::SinkKind::Http {
        return Err(Error::Collector(
            "database sinks are unavailable on mobile".into(),
        ));
    }
    collectors
        .test_sink(&config, &credential, &NetRuntime { app })
        .await
}

#[tauri::command]
pub fn widgets_list(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
) -> Result<widgets::Snapshot> {
    #[cfg(mobile)]
    let snapshot = widget_snapshot_for_native(&app, &collectors, is_pro(&entitlement), now())?;
    #[cfg(not(mobile))]
    let snapshot = collectors.widget_snapshot(is_pro(&entitlement), now())?;
    refresh_widgets(&app);
    Ok(snapshot)
}

#[tauri::command]
pub fn widgets_set_default(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    collector_id: String,
    widget_id: String,
) -> Result<()> {
    collectors.set_default_widget(&collector_id, &widget_id, is_pro(&entitlement))?;
    refresh_widgets(&app);
    Ok(())
}

#[tauri::command]
pub fn widgets_local_list(
    collectors: State<'_, Collectors>,
) -> Result<Vec<super::local_widgets::LocalWidget>> {
    collectors.local_widgets()
}

#[tauri::command]
pub fn widgets_local_save(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    json: String,
) -> Result<()> {
    collectors.save_local_widget(&json, is_pro(&entitlement))?;
    refresh_widgets(&app);
    Ok(())
}

#[tauri::command]
pub fn widgets_local_delete(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    id: String,
) -> Result<()> {
    collectors.delete_local_widget(&id)?;
    refresh_widgets(&app);
    Ok(())
}

#[tauri::command]
pub fn widgets_local_reorder(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    ids: Vec<String>,
) -> Result<()> {
    collectors.reorder_local_widgets(&ids)?;
    refresh_widgets(&app);
    Ok(())
}

/// Asks the launcher to pin one widget to the home screen. Only Android can; elsewhere the shell
/// shows the platform's own steps.
#[tauri::command]
pub fn widgets_pin(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    collector_id: String,
    widget_id: String,
) -> Result<()> {
    let entry = collectors
        .entry(&collector_id)?
        .filter(|entry| entry.available(is_pro(&entitlement)))
        .ok_or_else(|| Error::Collector("no such collector".into()))?;
    if !entry
        .collector
        .widgets
        .iter()
        .any(|widget| widget.id == widget_id)
    {
        return Err(Error::Collector("no such widget".into()));
    }
    refresh_widgets(&app);
    pin_widget(&app, &collector_id, &widget_id)
}

#[cfg(target_os = "android")]
fn pin_widget(app: &AppHandle, collector_id: &str, widget_id: &str) -> Result<()> {
    use tauri_plugin_siteview::SiteviewExt;
    app.siteview()
        .pin_collector_widget(collector_id.to_owned(), widget_id.to_owned())
        .map_err(|_| Error::Collector("unsupported".into()))
}

#[cfg(not(target_os = "android"))]
fn pin_widget(_app: &AppHandle, _collector_id: &str, _widget_id: &str) -> Result<()> {
    Err(Error::Collector("unsupported".into()))
}
