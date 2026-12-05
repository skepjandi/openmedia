//! The shell's commands for collectors. Shell-only: no capability gives a site view any of them.

use tauri::{AppHandle, Emitter, Manager, State};

use super::schema::Collector;
use super::{Collectors, Item, Runtime, Sample, fetch, now};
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
    Ok(())
}
