//! The shell's commands for collectors. Shell-only: no capability gives a site view any of them.

use tauri::{AppHandle, Emitter, Manager, State};

use super::schema::Collector;
use super::{
    Collectors, Item, OutboxRow, Runtime, Sample, SinkConfig, SinkState, fetch, now,
    sinks::Transport,
};
use crate::entitlement::Entitlement;
use crate::error::Result;

pub const CHANGED_EVENT: &str = "collectors:changed";

fn is_pro(entitlement: &Entitlement) -> bool {
    entitlement.require_pro().is_ok()
}

/// The production runtime: `http` collectors read from Rust, `page` collectors through the
/// siteview plugin.
pub struct NetRuntime {
    pub app: AppHandle,
}

impl Runtime for NetRuntime {
    fn http(&self, url: &str) -> impl Future<Output = Result<String>> + Send {
        let url = url.to_owned();
        async move { fetch::get(&url).await }
    }

    fn page(
        &self,
        collector: &Collector,
    ) -> impl Future<Output = Result<Vec<Option<String>>>> + Send {
        let app = self.app.clone();
        let collector = collector.clone();
        async move { super::page::read(&app, &collector).await }
    }
    async fn sink_secret(&self, id: uuid::Uuid) -> Result<zeroize::Zeroizing<String>> {
        self.app
            .state::<crate::commands::Secrets>()
            .0
            .get(id)?
            .ok_or_else(|| crate::error::Error::Collector("sink credential is missing".into()))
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

pub async fn run_due(app: &AppHandle) -> Result<Vec<String>> {
    let collectors = app.state::<Collectors>();
    let pro = is_pro(&app.state::<Entitlement>());
    let ran = collectors
        .tick(&NetRuntime { app: app.clone() }, pro, now())
        .await?;
    announce(app, &ran);
    if !ran.is_empty() {
        let _ = super::widget_export::refresh(app);
    }
    Ok(ran)
}

/// Starts the timer: a tick a minute while the app is open.
pub fn start(app: &AppHandle) {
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
pub fn dashboards_list(
    collectors: State<'_, Collectors>,
) -> Result<Vec<super::dashboard::LibraryItem>> {
    super::dashboard::list(&collectors)
}

#[tauri::command]
pub fn dashboard_render(
    collectors: State<'_, Collectors>,
    id: String,
) -> Result<super::dashboard::RenderResult> {
    super::dashboard::render(&collectors, &id, now())
}

#[tauri::command]
pub fn dashboard_get(
    collectors: State<'_, Collectors>,
    id: String,
) -> Result<super::dashboard::schema::Dashboard> {
    super::dashboard::get(&collectors, &id)
}

#[tauri::command]
pub fn dashboard_preview(
    collectors: State<'_, Collectors>,
    draft: super::dashboard::schema::Dashboard,
) -> super::dashboard::PreviewResult {
    super::dashboard::preview(&collectors, draft, now())
}
#[tauri::command]
pub fn dashboard_save_local(
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    dashboard: super::dashboard::schema::Dashboard,
) -> Result<()> {
    super::dashboard::save_local(&collectors, dashboard, is_pro(&entitlement))
}

#[tauri::command]
pub fn dashboard_delete_local(collectors: State<'_, Collectors>, id: String) -> Result<()> {
    super::dashboard::delete_local(&collectors, &id)
}

#[tauri::command]
pub fn dashboard_duplicate(
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    id: String,
) -> Result<super::dashboard::schema::Dashboard> {
    super::dashboard::duplicate(&collectors, &id, is_pro(&entitlement))
}

#[tauri::command]
pub fn collectors_list(
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
) -> Result<Vec<Item>> {
    collectors.items(is_pro(&entitlement))
}

#[tauri::command]
pub fn collectors_set_enabled(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    id: String,
    enabled: bool,
) -> Result<()> {
    collectors.set_enabled(&id, enabled, is_pro(&entitlement), now())?;
    announce(&app, &[id]);
    let _ = super::widget_export::refresh(&app);
    Ok(())
}

#[tauri::command]
pub fn collectors_set_show_on_page(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    id: String,
    show: bool,
) -> Result<()> {
    collectors.set_show_on_page(&id, show)?;
    announce(&app, &[id]);
    Ok(())
}

#[tauri::command]
pub fn collectors_widget_ack_host(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    id: String,
    host: String,
    ack: bool,
) -> Result<()> {
    collectors.set_widget_ack_host(&id, &host, ack)?;
    announce(&app, &[id]);
    Ok(())
}

#[tauri::command]
pub fn collectors_resume(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    id: String,
) -> Result<()> {
    collectors.resume(&id, now())?;
    announce(&app, &[id]);
    Ok(())
}

/// Runs one collector now and reports the outcome: a failed run is an error with its reason, and
/// is also recorded against the collector.
#[tauri::command]
pub async fn collectors_run(app: AppHandle, id: String) -> Result<()> {
    let collectors = app.state::<Collectors>();
    let pro = is_pro(&app.state::<Entitlement>());
    let outcome = collectors
        .run(&id, &NetRuntime { app: app.clone() }, pro, now())
        .await;
    announce(&app, &[id]);
    if outcome.is_ok() {
        let _ = super::widget_export::refresh(&app);
    }
    outcome
}

/// Called when the shell comes to the foreground.
#[tauri::command]
pub async fn collectors_tick(app: AppHandle) -> Result<Vec<String>> {
    run_due(&app).await
}

#[tauri::command]
pub fn collectors_history(
    collectors: State<'_, Collectors>,
    id: String,
    field: String,
    limit: u32,
) -> Result<Vec<Sample>> {
    collectors.history(&id, &field, limit)
}

#[tauri::command]
pub fn collectors_clear_history(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    id: String,
) -> Result<()> {
    collectors.clear_history(&id)?;
    announce(&app, &[id]);
    Ok(())
}

#[tauri::command]
pub fn collectors_remove_local(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    id: String,
) -> Result<()> {
    collectors.remove_local(&id)?;
    announce(&app, &[id]);
    let _ = super::widget_export::refresh(&app);
    Ok(())
}

/// Returns a Pro export as text for the shell to save or share.
#[tauri::command]
pub fn collectors_export(
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    id: String,
    format: String,
    include_sensitive: bool,
) -> Result<String> {
    entitlement.require_pro()?;
    let rows = collectors.rows_without_sensitive(&id, include_sensitive)?;
    super::outputs::export(&rows, &format)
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
        return Err(crate::error::Error::Collector(
            "database sinks are unavailable on mobile".into(),
        ));
    }
    collectors.validate_sink_config(&config)?;
    let secret_id = collectors
        .sink_secret(config.id)?
        .unwrap_or_else(super::sinks::new_secret_id);
    secrets.0.set(secret_id, &credential)?;
    collectors.save_sink(&config, secret_id)
}

#[tauri::command]
pub fn collector_sink_delete(
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    secrets: State<'_, crate::commands::Secrets>,
    id: uuid::Uuid,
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
        return Err(crate::error::Error::Collector(
            "database sinks are unavailable on mobile".into(),
        ));
    }
    super::sinks::validate_config(&config)?;
    let runtime = NetRuntime { app };
    collectors.test_sink(&config, &credential, &runtime).await
}

#[tauri::command]
pub fn widgets_snapshot(
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
) -> Result<String> {
    super::widget_export::snapshot(&collectors, is_pro(&entitlement))
}
