use serde::de::DeserializeOwned;
use tauri::{
    AppHandle, Emitter, Runtime,
    ipc::{Channel, InvokeResponseBody},
    plugin::{PluginApi, PluginHandle},
};

use crate::clear::{ClearBrowsingRequest, ClearCapabilities};
use crate::events::{
    BACKGROUND_REFRESH_EVENT, BRIDGE_EVENT, CLOSED_EVENT, DOWNLOAD_REQUESTED_EVENT, ERROR_EVENT,
    HTTP_REQUEST_EVENT, MEMORY_EVENT, NOTIFICATION_TAP_EVENT, POPUP_BLOCKED_EVENT,
    SESSION_ERROR_EVENT, SHORTCUT_NOTE_EVENT, SITE_PERMISSION_EVENT, STATE_EVENT,
    SYSTEM_LINK_EVENT,
};
use crate::gate::{self, NavigationGate, SharedGate};
use crate::models::*;
use crate::validate::{
    check_auth_reason, check_evaluate_result, check_share_title, check_site, is_color_hex,
    parse_bridge_body, parse_profile_id, parse_session_id, parse_web_url, wrap_evaluate_script,
};
use crate::{Error, Result};

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_siteview);

/// The Kotlin class the Android side loads: `surf.openmedia.siteview.SiteViewPlugin`.
#[cfg(target_os = "android")]
const ANDROID_PLUGIN: &str = "surf.openmedia.siteview";

pub fn init<R: Runtime, C: DeserializeOwned>(
    app: &AppHandle<R>,
    api: PluginApi<R, C>,
) -> Result<Siteview<R>> {
    #[cfg(target_os = "ios")]
    let handle = api.register_ios_plugin(init_plugin_siteview)?;
    #[cfg(target_os = "android")]
    let handle = api.register_android_plugin(ANDROID_PLUGIN, "SiteViewPlugin")?;

    #[cfg(target_os = "android")]
    android_secrets::install(handle.clone());

    let refresh_app = app.clone();
    let refresh_events = Channel::new(move |body| {
        if let InvokeResponseBody::Json(json) = body
            && let Ok(request) = serde_json::from_str::<BackgroundRefreshRequest>(&json)
        {
            let _ = refresh_app.emit(BACKGROUND_REFRESH_EVENT, request.budget_seconds);
        }
        Ok(())
    });
    let app = app.clone();
    let sessions = std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashMap::new()));
    let event_sessions = std::sync::Arc::clone(&sessions);
    let events = Channel::new(move |body| {
        if let InvokeResponseBody::Json(json) = body {
            dispatch_event(&app, &event_sessions, &json);
        }
        Ok(())
    });
    Ok(Siteview {
        handle,
        events,
        refresh_events,
        sessions,
        navigation_gate: std::sync::Arc::new(std::sync::RwLock::new(None)),
    })
}

fn dispatch_event<R: Runtime>(
    app: &AppHandle<R>,
    sessions: &std::sync::Mutex<std::collections::HashMap<String, SessionInfo>>,
    json: &str,
) {
    let Ok(event) = serde_json::from_str::<SiteViewEvent>(json) else {
        return;
    };
    {
        let mut cache = sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match &event {
            SiteViewEvent::State {
                session,
                url,
                title,
                ..
            } => {
                if let Some(info) = cache.get_mut(session) {
                    if let Some(url) = url {
                        info.url = url.clone();
                        info.host = url::Url::parse(url)
                            .ok()
                            .and_then(|parsed| parsed.host_str().map(str::to_owned))
                            .unwrap_or_default();
                    }
                    info.title = title.clone();
                }
            }
            SiteViewEvent::Closed { session } => {
                cache.remove(session);
            }
            _ => {}
        }
    }
    let _ = match event {
        SiteViewEvent::State { .. } => app.emit(STATE_EVENT, event),
        SiteViewEvent::Closed { session } => app.emit(CLOSED_EVENT, session),
        SiteViewEvent::MemoryWarning => app.emit(MEMORY_EVENT, ()),
        SiteViewEvent::ShortcutNote => app.emit(SHORTCUT_NOTE_EVENT, ()),
        SiteViewEvent::NotificationTapped { session } => match parse_session_id(&session) {
            Ok(_) => app.emit(NOTIFICATION_TAP_EVENT, session),
            Err(_) => Ok(()),
        },
        SiteViewEvent::Error {
            message,
            session,
            reason,
            url,
        } => match session.filter(|session| parse_session_id(session).is_ok()) {
            Some(session) => app.emit(
                SESSION_ERROR_EVENT,
                SessionError {
                    session,
                    reason: reason.unwrap_or(FailureReason::CannotFindServer),
                    url: url.filter(|url| parse_web_url(url).is_ok()),
                },
            ),
            None => app.emit(ERROR_EVENT, message),
        },
        SiteViewEvent::HttpRequest { session, url } => {
            app.emit(HTTP_REQUEST_EVENT, serde_json::json!({ "session": session, "url": url }))
        }
        SiteViewEvent::PopupBlocked { host } => app.emit(POPUP_BLOCKED_EVENT, host),
        SiteViewEvent::SystemLink { session, site, url } => app.emit(
            SYSTEM_LINK_EVENT,
            serde_json::json!({ "session": session, "site": site, "url": url }),
        ),
        SiteViewEvent::Bridge { origin, body } => match parse_bridge_body(&body) {
            Ok(body) => app.emit(BRIDGE_EVENT, BridgeMessage { origin, body }),
            Err(_) => Ok(()),
        },
        SiteViewEvent::SitePermissionDecision {
            session,
            site,
            kind,
            allowed,
        } if parse_session_id(&session).is_ok() && check_site(&site).is_ok() => app.emit(
            SITE_PERMISSION_EVENT,
            serde_json::json!({ "session": session, "site": site, "kind": kind, "allowed": allowed }),
        ),
        SiteViewEvent::SitePermissionDecision { .. } => Ok(()),
        SiteViewEvent::DownloadRequested { session, url, page_url, page_title } => {
            if parse_session_id(&session).is_ok() {
                app.emit(DOWNLOAD_REQUESTED_EVENT, serde_json::json!({
                    "session": session, "url": url, "pageUrl": page_url, "pageTitle": page_title
                }))
            } else {
                Ok(())
            }
        }
    };
}

pub struct Siteview<R: Runtime> {
    handle: PluginHandle<R>,
    events: Channel<serde_json::Value>,
    /// Where the native side reports that the OS granted a background refresh.
    refresh_events: Channel<serde_json::Value>,
    sessions: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, SessionInfo>>>,
    /// The app's answer for each address a site view may load; see `gate`.
    navigation_gate: SharedGate,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackgroundRefreshRequest {
    budget_seconds: u32,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct OpenPayload<'a> {
    #[serde(flatten)]
    request: &'a OpenRequest,
    on_event: &'a Channel<serde_json::Value>,
}

impl<R: Runtime> Siteview<R> {
    fn run<T: DeserializeOwned>(&self, command: &str, payload: impl serde::Serialize) -> Result<T> {
        self.handle
            .run_mobile_plugin(command, payload)
            .map_err(Error::from)
    }

    pub fn open(&self, request: OpenRequest) -> Result<()> {
        let url = parse_web_url(&request.url)?;
        let profile = parse_profile_id(&request.profile)?;
        let store = request
            .store
            .as_deref()
            .map(parse_profile_id)
            .transpose()?
            .unwrap_or(profile);
        if !gate::permits(&self.navigation_gate, &url) {
            return Err(Error::NavigationRefused);
        }
        self.run::<()>(
            "open",
            OpenPayload {
                request: &request,
                on_event: &self.events,
            },
        )?;
        let parsed = parse_web_url(&request.url)?;
        let mut sessions = self
            .sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !request.background {
            for session in sessions.values_mut() {
                session.active = false;
            }
        }
        sessions.insert(
            request.session.clone(),
            SessionInfo {
                session: request.session,
                url: parsed.to_string(),
                host: parsed.host_str().unwrap_or_default().to_owned(),
                title: None,
                profile: profile.to_string(),
                store: store.to_string(),
                active: !request.background,
                background: false,
            },
        );
        Ok(())
    }

    pub fn list_sessions(&self) -> Vec<SessionInfo> {
        let mut result: Vec<_> = self
            .sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values()
            .filter(|session| !session.background)
            .cloned()
            .collect();
        result.sort_by(|left, right| left.session.cmp(&right.session));
        result
    }
    /// Opens one temporary profile-bound collector view. Rust-only: this is not a Tauri command.
    pub fn open_background(&self, request: BackgroundRequest) -> Result<String> {
        parse_profile_id(&request.profile)?;
        parse_web_url(&request.url)?;
        if !(1_000..=30_000).contains(&request.timeout_ms) {
            return Err(Error::InvalidBackgroundTimeout);
        }
        let session = uuid::Uuid::new_v4().to_string();
        self.run::<()>(
            "openBackground",
            serde_json::json!({
                "session": session,
                "profile": request.profile,
                "url": request.url,
                "timeoutMs": request.timeout_ms,
            }),
        )?;
        Ok(session)
    }

    pub fn evaluate_in(&self, session: &str, request: EvaluateRequest) -> Result<String> {
        parse_session_id(session)?;
        let script = wrap_evaluate_script(&request.script)?;
        let response: EvaluateResponse = self.run(
            "evaluateIn",
            serde_json::json!({ "session": session, "script": script, "pageWorld": request.page_world }),
        )?;
        check_evaluate_result(response.json)
    }

    pub fn close_background(&self, session: &str) -> Result<()> {
        parse_session_id(session)?;
        self.run("closeBackground", serde_json::json!({ "session": session }))
    }

    pub fn activate(&self, request: SessionRequest) -> Result<()> {
        let id = request.session;
        self.run::<()>("activate", serde_json::json!({ "session": id }))?;
        let mut sessions = self
            .sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for session in sessions.values_mut() {
            session.active = session.session == id;
        }
        Ok(())
    }

    pub fn close(&self, request: SessionRequest) -> Result<()> {
        let id = request.session;
        self.run::<()>("close", serde_json::json!({ "session": id }))?;
        self.sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&id);
        Ok(())
    }

    pub fn set_rect(&self, request: SetRectRequest) -> Result<()> {
        self.run("setRect", serde_json::json!({ "rect": request.rect }))
    }

    pub fn set_interactive_regions(&self, request: SetInteractiveRegionsRequest) -> Result<()> {
        self.run(
            "setInteractiveRegions",
            serde_json::json!({ "regions": request.regions }),
        )
    }

    pub fn set_covered(&self, request: SetCoveredRequest) -> Result<()> {
        self.run(
            "setCovered",
            serde_json::json!({ "covered": request.covered }),
        )
    }

    /// Windows side by side are a desktop feature; the shell never asks for them on a phone.
    pub fn set_layout(&self, _request: SetLayoutRequest) -> Result<()> {
        Err(Error::DesktopOnly)
    }

    pub fn navigate(&self, request: NavigateRequest) -> Result<()> {
        let url = parse_web_url(&request.url)?;
        if !gate::permits(&self.navigation_gate, &url) {
            return Err(Error::NavigationRefused);
        }
        self.run("navigate", serde_json::json!({ "url": request.url }))
    }

    /// Resumes a specific HTTP navigation after the shell has obtained the user's consent.
    pub fn allow_http(&self, request: AllowHttpRequest) -> Result<()> {
        parse_session_id(&request.session)?;
        let url = parse_web_url(&request.url)?;
        if url.scheme() != "http" {
            return Err(Error::InvalidUrl(
                "HTTP consent requires an http URL".into(),
            ));
        }
        self.run(
            "allowHttp",
            serde_json::json!({
                "session": request.session,
                "url": url.as_str(),
            }),
        )
    }

    pub fn set_http_warnings(&self, enabled: bool) -> Result<()> {
        self.run("setHttpWarnings", serde_json::json!({ "enabled": enabled }))
    }

    pub fn go_back(&self) -> Result<()> {
        self.run("goBack", ())
    }

    pub fn go_forward(&self) -> Result<()> {
        self.run("goForward", ())
    }

    pub fn reload(&self) -> Result<()> {
        self.run("reload", ())
    }

    pub fn stop(&self) -> Result<()> {
        self.run("stop", ())
    }

    pub fn dismiss_failure(&self) -> Result<()> {
        self.run("dismissFailure", ())
    }

    pub fn notify(&self, request: NotifyRequest) -> Result<()> {
        self.run(
            "notify",
            serde_json::json!({
                "session": request.session,
                "title": request.title,
                "body": request.body,
            }),
        )
    }
    /// Writes the collector snapshot to the platform's private widget-readable storage.
    pub fn write_widget_snapshot(&self, json: String) -> Result<()> {
        self.run("writeWidgetSnapshot", serde_json::json!({ "json": json }))
    }
    /// Schedules the periodic background collector refresh every `minutes`, or cancels it when
    /// `None`. `data_dir` is the app data folder the worker opens (it may run without Tauri).
    pub fn schedule_background_refresh(
        &self,
        minutes: Option<u32>,
        data_dir: String,
    ) -> Result<()> {
        self.run(
            "scheduleBackgroundRefresh",
            serde_json::json!({
                "minutes": minutes,
                "dataDir": data_dir,
                "onRefresh": self.refresh_events,
            }),
        )
    }

    /// Tells the OS the background refresh it granted is over (iOS: `setTaskCompleted`).
    pub fn finish_background_refresh(&self, success: bool) -> Result<()> {
        self.run(
            "finishBackgroundRefresh",
            serde_json::json!({ "success": success }),
        )
    }

    /// Whether the user has switched background refresh off for the app in the system settings.
    #[cfg(target_os = "ios")]
    pub fn background_refresh_blocked(&self) -> Result<bool> {
        #[derive(serde::Deserialize)]
        struct Response {
            blocked: bool,
        }
        self.run::<Response>("backgroundRefreshStatus", serde_json::json!({}))
            .map(|response| response.blocked)
    }

    /// Hands the system's shortcut list the saved favorites and focus modes (`json` is the shell's
    /// validated `{"favorites":[..],"focusModes":[..]}`).
    pub fn publish_shortcuts(&self, json: String) -> Result<()> {
        self.run::<()>("publishShortcuts", serde_json::json!({ "json": json }))
    }

    /// The note the last system shortcut left (`{"kind":..,"id":..}`), once; empty when none is waiting.
    pub fn take_pending_shortcut(&self) -> Result<String> {
        #[derive(serde::Deserialize)]
        struct Response {
            json: String,
        }
        self.run::<Response>("takePendingShortcut", serde_json::json!({}))
            .map(|response| response.json)
    }

    /// Reports whether the current Android launcher supports a user-confirmed pinned shortcut.
    #[cfg(target_os = "android")]
    pub fn can_pin_shortcut(&self) -> Result<bool> {
        #[derive(serde::Deserialize)]
        struct Response {
            supported: bool,
        }
        self.run::<Response>("canPinShortcut", serde_json::json!({}))
            .map(|response| response.supported)
    }

    /// Requests a user-confirmed Android home-screen pin for a prevalidated descriptor.
    #[cfg(target_os = "android")]
    pub fn pin_shortcut(&self, json: String) -> Result<()> {
        self.run::<()>("pinShortcut", serde_json::json!({ "json": json }))
    }

    /// Opens Apple's Shortcuts app for the shell's guided home-screen instructions.
    #[cfg(target_os = "ios")]
    pub fn open_shortcuts_app(&self) -> Result<()> {
        self.run::<()>("openShortcutsApp", serde_json::json!({}))
    }

    pub fn widget_state_get(&self, widget_ids: Vec<String>) -> Result<String> {
        #[derive(serde::Deserialize)]
        struct Response {
            json: String,
        }
        self.run::<Response>(
            "widgetStateGet",
            serde_json::json!({ "widgetIds": widget_ids }),
        )
        .map(|response| response.json)
    }

    pub fn widget_state_apply(
        &self,
        widget_id: String,
        widget_ids: Vec<String>,
        operation: String,
        item_id: Option<String>,
        value: Option<i64>,
        period_key: Option<String>,
    ) -> Result<String> {
        #[derive(serde::Deserialize)]
        struct Response {
            json: String,
        }
        self.run::<Response>(
            "widgetStateApply",
            serde_json::json!({
                "widgetId": widget_id,
                "widgetIds": widget_ids,
                "operation": operation,
                "itemId": item_id,
                "value": value,
                "periodKey": period_key,
            }),
        )
        .map(|response| response.json)
    }
    pub fn pin_collector_widget(&self, collector_id: String, widget_id: String) -> Result<()> {
        self.run(
            "pinCollectorWidget",
            serde_json::json!({ "collectorId": collector_id, "widgetId": widget_id }),
        )
    }
    pub fn set_site_permission(&self, request: SetSitePermissionRequest) -> Result<()> {
        parse_profile_id(&request.profile)?;
        check_site(&request.site)?;
        self.run(
            "setSitePermission",
            serde_json::json!({
                "profile": request.profile,
                "site": request.site,
                "kind": request.kind,
                "allowed": request.allowed,
            }),
        )
    }
}

impl<R: Runtime> Siteview<R> {
    pub fn set_color_scheme(&self, request: SetColorSchemeRequest) -> Result<()> {
        self.run(
            "setColorScheme",
            serde_json::json!({ "scheme": request.scheme }),
        )
    }

    pub fn fetch_favicon(&self, request: FetchFaviconRequest) -> Result<Option<String>> {
        let response: FaviconResponse =
            self.run("fetchFavicon", serde_json::json!({ "url": request.url }))?;
        Ok(response.data_url)
    }

    /// Opens the platform's native print sheet for the visible page.
    pub fn print_page(&self) -> Result<()> {
        self.run("printPage", ())
    }

    pub fn set_page_zoom(&self, request: SetPageZoomRequest) -> Result<()> {
        self.run(
            "setPageZoom",
            serde_json::json!({ "percent": request.percent }),
        )
    }
    pub fn set_document_start_script(&self, request: SetDocumentStartScriptRequest) -> Result<()> {
        self.run(
            "setDocumentStartScript",
            serde_json::json!({ "script": request.script }),
        )
    }

    pub fn set_content_rule_lists(&self, request: SetContentRuleListsRequest) -> Result<()> {
        self.run(
            "setContentRuleLists",
            serde_json::json!({
                "enabled": request.enabled,
                "lists": request.lists,
                "variants": request.variants,
                "disabledSites": request.disabled_sites,
            }),
        )
    }

    /// Sets the gate every site view's navigation passes through. The app sets it once at startup.
    pub fn set_navigation_gate(&self, gate: NavigationGate) {
        let mut slot = self
            .navigation_gate
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *slot = Some(gate);
    }

    /// Sets the header policy every site view request passes through. Mobile adds no header yet;
    /// see `docs/wiki/platform-support.md`.
    pub fn set_request_header_policy(&self, _policy: crate::header::HeaderPolicy) {}

    pub fn set_focus_gate(&self, snapshot: FocusGateSnapshot) -> Result<()> {
        self.run("setFocusGate", snapshot)
    }

    /// Covers one session with a native shield and stops it: no touches, no loading, no media,
    /// no navigation. Rust-only: the plugin registers no command for it, so neither the shell
    /// nor a site view can reach it.
    pub fn set_blocked(&self, request: SetBlockedRequest) -> Result<()> {
        self.run(
            "setBlocked",
            serde_json::json!({ "session": request.session, "blocked": request.blocked }),
        )
    }

    /// Names the sites whose media may keep playing while hidden or in the background. Rust-only:
    /// the plugin registers no command for it, so neither the shell nor a site view can reach it.
    pub fn set_background_media(&self, request: SetBackgroundMediaRequest) -> Result<()> {
        self.run(
            "setBackgroundMedia",
            serde_json::json!({ "sites": request.sites }),
        )
    }

    /// Names the sites whose videos may open in picture-in-picture. Rust-only: the plugin
    /// registers no command for it, so neither the shell nor a site view can reach it.
    pub fn set_picture_in_picture(&self, request: SetPictureInPictureRequest) -> Result<()> {
        self.run(
            "setPictureInPicture",
            serde_json::json!({ "sites": request.sites }),
        )
    }

    /// Names the sites whose pages are asked for as a desktop page. Rust-only: the plugin
    /// registers no command for it, so neither the shell nor a site view can reach it. Pages
    /// already open reload when their site's choice changed.
    pub fn set_desktop_sites(&self, request: SetDesktopSitesRequest) -> Result<()> {
        self.run(
            "setDesktopSites",
            serde_json::json!({ "sites": request.sites }),
        )
    }

    /// Opens the system's share sheet for an address. Rust-only: no webview can raise it.
    pub fn share(&self, request: ShareRequest) -> Result<()> {
        parse_web_url(&request.url)?;
        let title = check_share_title(request.title.as_deref())?;
        self.run(
            "share",
            serde_json::json!({ "url": request.url, "title": title }),
        )
    }

    /// Writes the active page as a PNG to `path` through the native plugin, then checks that a
    /// full-page picture covers the page's own height. Rust-only: no webview can call it.
    pub fn capture_page(
        &self,
        mode: crate::CaptureMode,
        path: &std::path::Path,
    ) -> Result<crate::CapturedPage> {
        let mode = crate::capture::plan(mode, crate::CaptureCapabilities::current())?;
        let captured: crate::CapturedPage = self.run(
            "capturePage",
            serde_json::json!({ "mode": mode, "path": path.to_string_lossy() }),
        )?;
        crate::capture::check_full_page(captured, mode)?;
        Ok(captured)
    }

    /// Opens the system share sheet on the file at `path`. Rust-only: no webview can call it.
    pub fn share_file(&self, path: &std::path::Path) -> Result<()> {
        self.run(
            "shareFile",
            serde_json::json!({ "path": path.to_string_lossy() }),
        )
    }

    /// Opens the file at `path` in the app the system picks for its type. Rust-only: no webview
    /// can call it.
    #[cfg(target_os = "android")]
    pub fn open_file(&self, path: &std::path::Path) -> Result<()> {
        self.run(
            "openFile",
            serde_json::json!({ "path": path.to_string_lossy() }),
        )
    }

    /// Erases the site data a request names, after checking it against what this platform can
    /// clear: one site on Android, which has no kinds or ranges; kinds and a range on iOS too.
    /// Rust-only: no webview can call it.
    pub fn clear_browsing(&self, request: ClearBrowsingRequest) -> Result<()> {
        let plan = crate::clear::validate(&request, ClearCapabilities::current())?;
        let stores = request
            .stores
            .iter()
            .map(|store| parse_profile_id(store).map(|store| store.to_string()))
            .collect::<Result<std::collections::BTreeSet<_>>>()?
            .into_iter()
            .collect::<Vec<_>>();
        #[cfg(target_os = "android")]
        {
            let site = plan
                .site
                .ok_or(Error::ClearUnsupported("clearing all sites"))?;
            self.run(
                "clearSiteData",
                serde_json::json!({ "site": site, "stores": stores }),
            )
        }
        #[cfg(not(target_os = "android"))]
        {
            self.run(
                "clearBrowsingData",
                serde_json::json!({ "site": plan.site, "kinds": plan.kinds, "since": plan.since, "stores": stores }),
            )
        }
    }

    /// Erases the selected profile's site data, after closing every live session in it. Rust-only:
    /// no webview can call this operation.
    pub fn forget_profile_data(&self, request: ForgetProfileDataRequest) -> Result<()> {
        let profile = parse_profile_id(&request.profile)?.to_string();
        let keep_sites = request
            .keep_sites
            .iter()
            .map(|site| check_site(site))
            .collect::<Result<Vec<_>>>()?;
        let mut stores = request
            .stores
            .iter()
            .map(|store| parse_profile_id(store).map(|store| store.to_string()))
            .collect::<Result<std::collections::BTreeSet<_>>>()?;
        stores.insert(profile.clone());
        let mut known_sites = request
            .known_sites
            .iter()
            .map(|site| check_site(site).map(str::to_owned))
            .collect::<Result<std::collections::BTreeSet<_>>>()?;
        let sessions = self
            .sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values()
            .filter(|session| session.profile == profile)
            .cloned()
            .collect::<Vec<_>>();
        known_sites.extend(sessions.iter().filter_map(|session| {
            (!session.host.is_empty()).then(|| crate::site::site_of_host(&session.host))
        }));
        if keep_sites.len() > 30 || known_sites.len() > 500 {
            return Err(Error::InvalidSite);
        }
        #[cfg(target_os = "android")]
        let keep_sites: Vec<String> = Vec::new();
        for session in sessions {
            self.close(SessionRequest {
                session: session.session,
            })?;
        }
        self.run(
            "forgetProfileData",
            serde_json::json!({
                "profile": profile,
                "keepSites": keep_sites,
                "stores": stores,
                "knownSites": known_sites,
            }),
        )
    }
    /// Erases one favorite store after closing every view that uses it.
    pub fn remove_store(&self, request: RemoveStoreRequest) -> Result<()> {
        let profile = parse_profile_id(&request.profile)?.to_string();
        let store = parse_profile_id(&request.store)?.to_string();
        let sessions = self
            .sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values()
            .filter(|session| session.profile == profile && session.store == store)
            .map(|session| session.session.clone())
            .collect::<Vec<_>>();
        for session in sessions {
            self.close(SessionRequest { session })?;
        }
        self.run(
            "removeStore",
            serde_json::json!({ "profile": profile, "store": store }),
        )
    }
    /// Erases a deleted profile's whole site data store. Rust-only, like `clear_browsing`. The
    /// system refuses while a view of the profile is alive.
    pub fn remove_profile(&self, request: RemoveProfileRequest) -> Result<()> {
        let profile = parse_profile_id(&request.profile)?.to_string();
        let sessions = self
            .sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values()
            .filter(|session| session.profile == profile)
            .map(|session| session.session.clone())
            .collect::<Vec<_>>();
        for session in sessions {
            self.close(SessionRequest { session })?;
        }
        self.run("removeProfile", serde_json::json!({ "profile": profile }))
    }

    /// Asks the device owner for Face ID, Touch ID or the device passcode and says whether they
    /// passed. Rust-only: the plugin registers no command for it, so neither the shell nor a site
    /// view can raise or answer the prompt.
    pub fn authenticate(&self, request: AuthenticateRequest) -> Result<bool> {
        let reason = check_auth_reason(&request.reason)?;
        let response: AuthenticateResponse =
            self.run("authenticate", serde_json::json!({ "reason": reason }))?;
        Ok(response.authenticated)
    }

    /// Which biometric the device has, for the shell's icon. Rust-only like `authenticate`; it
    /// reveals nothing but Face ID versus a fingerprint and raises no prompt.
    pub fn biometry_kind(&self) -> Result<BiometryKind> {
        let response: BiometryResponse = self.run("biometryKind", serde_json::json!({}))?;
        Ok(response.kind)
    }

    /// Evaluates `request.script` (an expression) in the active session's main frame and returns
    /// its value as JSON text. Rust-only: it is deliberately not a Tauri command and has no
    /// permission, so no webview can call it. The result is hostile page data.
    pub fn evaluate(&self, request: EvaluateRequest) -> Result<String> {
        let script = wrap_evaluate_script(&request.script)?;
        let response: EvaluateResponse = self.run(
            "evaluate",
            serde_json::json!({ "script": script, "pageWorld": request.page_world }),
        )?;
        check_evaluate_result(response.json)
    }

    /// The color the active session's web view actually shows at `request`, as `#rrggbb`
    /// lowercase, or `None` when it cannot be read. Rust-only like `evaluate`: no webview can
    /// call it.
    pub fn sample_color(&self, request: SampleColorRequest) -> Result<Option<String>> {
        let response: SampleColorResponse = self.run(
            "sampleColor",
            serde_json::json!({ "x": request.x, "y": request.y }),
        )?;
        Ok(Some(response.hex).filter(|hex| is_color_hex(hex)))
    }
}

/// The Android secret store: the Keystore-backed store the Kotlin side keeps. Android has no
/// keyring backend in `keyring`, so the plugin's Android side holds the key in the Android
/// Keystore and the ciphertext in the app's own preferences.
///
/// Rust-only: the plugin registers no command for it that a webview could reach, and the app's
/// own `SecretStore` implementation is the only caller.
#[cfg(target_os = "android")]
pub struct AndroidSecretStore;

#[cfg(target_os = "android")]
impl AndroidSecretStore {
    /// Stores a secret under `id`.
    pub fn set(id: &str, secret: &str) -> std::result::Result<(), String> {
        android_secrets::call("set", id, secret).map(|_| ())
    }

    /// Reads the secret stored under `id`, if there is one.
    pub fn get(id: &str) -> std::result::Result<Option<String>, String> {
        android_secrets::call("get", id, "")
    }

    /// Forgets the secret stored under `id`.
    pub fn delete(id: &str) -> std::result::Result<(), String> {
        android_secrets::call("delete", id, "").map(|_| ())
    }
}

/// The bridge to the Kotlin secret store. The operations are held in one place so the app's own
/// store can reach them without carrying a plugin handle around.
#[cfg(target_os = "android")]
mod android_secrets {
    use std::sync::{Arc, OnceLock};

    use serde::Deserialize;
    use tauri::Runtime;
    use tauri::plugin::PluginHandle;

    /// `op` is one of `set`, `get` or `delete`; the answer is the stored value, if any.
    pub type Ops = Arc<dyn Fn(&str, &str, &str) -> Result<Option<String>, String> + Send + Sync>;

    static OPS: OnceLock<Ops> = OnceLock::new();

    #[derive(Deserialize)]
    struct Response {
        value: Option<String>,
    }

    pub fn install<R: Runtime>(handle: PluginHandle<R>) {
        let _ = OPS.set(Arc::new(move |op: &str, id: &str, value: &str| {
            let response: Response = handle
                .run_mobile_plugin(
                    "secretOp",
                    serde_json::json!({ "op": op, "id": id, "value": value }),
                )
                .map_err(|e| e.to_string())?;
            Ok(response.value)
        }));
    }

    pub fn call(op: &str, id: &str, value: &str) -> Result<Option<String>, String> {
        let ops = OPS
            .get()
            .ok_or_else(|| "the secret store is not ready".to_string())?;
        ops(op, id, value)
    }
}
