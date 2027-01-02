use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A list named `X` + this suffix is a variant of list `X` (the same rules, fewer of them), made for
/// a site that asked for less. Variants of one list are kept together when the system's store is
/// cleaned, so opening one site does not throw away the lists another site uses.
pub const VARIANT_SUFFIX: &str = "-net";

/// Whether the list `stored` in the system's store is still wanted, given the ids `keep` that were
/// just asked for: it is, when its own id or any variant of its base was asked for.
pub fn is_kept_in_store(keep: &[String], stored: &str) -> bool {
    let base = |id: &str| id.strip_suffix(VARIANT_SUFFIX).unwrap_or(id).to_owned();
    let stored_base = base(stored);
    keep.iter().any(|id| base(id) == stored_base)
}

/// A WebKit content rule list, compiled on demand. `id` names it in WebKit's persistent store, so
/// the JSON file at `path` is only read when the store does not already hold `id`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContentRuleList {
    pub id: String,
    pub path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SitePermissionKind {
    Camera,
    Microphone,
    Location,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SitePermission {
    pub site: String,
    pub kind: SitePermissionKind,
    pub allowed: bool,
}
/// Proxy configuration passed from Rust to a native adapter. Debug output intentionally omits
/// credentials because this value contains secrets.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxySettings {
    pub endpoint: String,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
}

impl std::fmt::Debug for ProxySettings {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProxySettings")
            .field("endpoint", &self.endpoint)
            .field("has_credentials", &self.username.is_some())
            .finish()
    }
}

/// Opens a new site view as session `session`. A background view loads without replacing the page
/// in front. Other sessions stay alive underneath, hidden, until closed. Without a `rect` the view
/// fills the screen below the top safe area until the shell reports the real page rectangle.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenRequest {
    pub session: String,
    pub profile: String,
    /// Optional favorite-owned persistent store; profile remains the session's security scope.
    #[serde(default)]
    pub store: Option<String>,
    pub url: String,
    /// Supplied by Rust from the active profile's endpoint and secure-store credentials.
    #[serde(default)]
    pub proxy: Option<ProxySettings>,
    #[serde(default)]
    pub rect: Option<Rect>,
    #[serde(default)]
    pub document_start_script: Option<String>,
    #[serde(default)]
    pub ad_block_scriptlet: Option<String>,
    pub ad_block_enabled: bool,
    /// Global and per-site choices let Android apply the site override after navigation.
    #[serde(default)]
    pub ad_block_globally_enabled: bool,
    #[serde(default)]
    pub ad_block_disabled_sites: Vec<String>,
    /// Android needs the shared rules even when this session opens on an opted-out site.
    #[serde(default)]
    pub android_content_rule_lists: Vec<ContentRuleList>,
    /// Drop pop-ups and redirects that are no sign-in; see `DomainScope.looksLikeSignIn`.
    pub block_popups: bool,
    /// Whether top-level HTTP navigations wait for consent.
    #[serde(default)]
    pub ask_before_http: bool,
    #[serde(default)]
    pub content_rule_lists: Vec<ContentRuleList>,
    /// Whether the lists' element-hiding rules apply to this page. When false, `content_rule_lists`
    /// are already the variants without them, and a later `set_content_rule_lists` keeps this page
    /// on `variants`.
    #[serde(default = "yes")]
    pub element_hiding: bool,
    /// Load without making this session the visible one.
    #[serde(default)]
    pub background: bool,
    /// Profile decisions for camera, microphone and location permission prompts.
    #[serde(default)]
    pub site_permissions: Vec<SitePermission>,
    /// The stored page zoom as a percentage.
    #[serde(default = "default_page_zoom")]
    pub page_zoom: u16,
}

fn yes() -> bool {
    true
}

fn default_page_zoom() -> u16 {
    100
}

/// Names one open session: `activate` shows it, `close` tears it down.
#[derive(Debug, Clone, Deserialize)]
pub struct SessionRequest {
    pub session: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub session: String,
    pub url: String,
    pub host: String,
    pub title: Option<String>,
    pub profile: String,
    pub active: bool,
    pub background: bool,
    /// Rust-only storage identity; never serialized into shell state.
    #[serde(default, skip_serializing)]
    pub store: String,
}

/// A temporary, Rust-only webview used for a read-only collector run.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundRequest {
    pub profile: String,
    pub url: String,
    pub timeout_ms: u32,
}

/// A local notification for a hidden session. The text is the app's own (a favorite's name and a
/// fixed phrase), never taken from the page; tapping it reports `session` back to the shell.
#[derive(Debug, Clone, Deserialize)]
pub struct NotifyRequest {
    pub session: String,
    pub title: String,
    pub body: String,
}

/// Replaces the rule lists and scriptlet activation state on every open session.
#[derive(Debug, Clone, Deserialize)]
pub struct SetContentRuleListsRequest {
    pub enabled: bool,
    pub lists: Vec<ContentRuleList>,
    /// The same lists without their element-hiding rules, for the sessions opened with
    /// `element_hiding: false`. Only iOS keeps pages on their variant; elsewhere the lists apply
    /// to every page and these are ignored.
    #[serde(default)]
    pub variants: Vec<ContentRuleList>,
    /// Registrable domains whose sessions must not receive these lists.
    #[serde(default)]
    pub disabled_sites: Vec<String>,
}

/// Replaces the script injected at document start and reloads the open site view, so the page
/// loads under the new script. An empty script removes it.
#[derive(Debug, Clone, Deserialize)]
pub struct SetDocumentStartScriptRequest {
    pub script: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SetRectRequest {
    pub rect: Rect,
}

/// One window of a layout: the session whose page it shows, and where, in the shell's CSS pixels
/// (the coordinates `Rect` has everywhere else).
#[derive(Debug, Clone, Deserialize)]
pub struct Pane {
    pub session: String,
    pub rect: Rect,
}

/// Divides the page area into windows, each showing one open session at its own rectangle. An
/// empty list is no layout: the session in front then fills the page area, as it always did.
/// Desktop only; the shell sends it whenever the windows or the page area change.
#[derive(Debug, Clone, Deserialize)]
pub struct SetLayoutRequest {
    pub panes: Vec<Pane>,
}

/// Rectangles, in shell CSS pixels, where touches belong to the shell. Everywhere else a touch
/// goes to the site view underneath.
#[derive(Debug, Clone, Deserialize)]
pub struct SetInteractiveRegionsRequest {
    pub regions: Vec<Rect>,
    #[serde(rename = "dragRegion")]
    pub drag_region: Option<Rect>,
}

/// Whether the shell covers the page in front with a page of its own (a new tab), so that none of
/// it is on screen: its media is then handled as that of a page left for another.
#[derive(Debug, Clone, Deserialize)]
pub struct SetCoveredRequest {
    pub covered: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NavigateRequest {
    pub url: String,
}
/// Continues an HTTP navigation after the shell has received the user's approval.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AllowHttpRequest {
    pub session: String,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetHttpWarningsRequest {
    pub enabled: bool,
}

/// Events the native side sends to Core. Everything here is data from a hostile page or
/// derived from it; only [`SiteViewEvent::State`] fields are produced by the native layer itself.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SiteViewEvent {
    State {
        session: String,
        url: Option<String>,
        title: Option<String>,
        loading: bool,
        progress: f64,
        can_go_back: bool,
        can_go_forward: bool,
        /// The page plays sound or video the reader can hear.
        playing: bool,
        /// The page has drawn its first content and is showing; until then it is covered.
        painted: bool,
        /// The registrable domain this session is pinned to; see `DomainScope.swift`.
        scope: String,
    },
    /// The native side closed a session on its own, for example when its web content process died.
    Closed {
        session: String,
    },
    /// The OS asked the app to release memory.
    MemoryWarning,
    /// The shell should look for a note the system's Siri or Shortcuts intents left: one was just
    /// written, or the app became active.
    ShortcutNote,
    /// The user tapped a notification raised for this session.
    NotificationTapped {
        session: String,
    },
    Error {
        message: String,
        #[serde(default)]
        session: Option<String>,
        #[serde(default)]
        reason: Option<FailureReason>,
        /// The address that did not load.
        #[serde(default)]
        url: Option<String>,
    },
    Bridge {
        origin: String,
        body: String,
    },
    /// The page opened a window or redirected on its own and it was dropped; `host` is where it
    /// wanted to go.
    PopupBlocked {
        host: String,
    },
    /// A page tried to open a `mailto:`, `tel:` or `sms:` link; the shell asks before it opens.
    SystemLink {
        session: String,
        site: String,
        url: String,
    },
    SitePermissionDecision {
        session: String,
        site: String,
        kind: SitePermissionKind,
        allowed: bool,
    },
    /// A top-level HTTP navigation was stopped pending the user's choice.
    HttpRequest {
        session: String,
        url: String,
    },
    DownloadRequested {
        session: String,
        url: String,
        page_url: String,
        page_title: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum FailureReason {
    Offline,
    CannotFindServer,
    TimedOut,
    ConnectionReset,
    SecureConnectionFailed,
    /// Android 17 and later: the user has not let the app reach devices on their network.
    LocalNetworkBlocked,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SessionError {
    pub session: String,
    pub reason: FailureReason,
    /// The address that did not load, when the system told.
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetSitePermissionRequest {
    pub profile: String,
    pub site: String,
    pub kind: SitePermissionKind,
    pub allowed: Option<bool>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct BridgeMessage {
    pub origin: String,
    pub body: serde_json::Value,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ColorScheme {
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct SetPageZoomRequest {
    pub percent: u16,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SetColorSchemeRequest {
    pub scheme: ColorScheme,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FetchFaviconRequest {
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FaviconResponse {
    pub data_url: Option<String>,
}

/// Blocks or unblocks one session natively: the page is covered by a native shield, takes no
/// touches, stops loading and stops playing media. Rust-only: it is deliberately not a Tauri
/// command and has no permission, so no webview can call it.
#[derive(Debug, Clone, Deserialize)]
pub struct SetBlockedRequest {
    pub session: String,
    pub blocked: bool,
}

/// The sites whose pages may keep playing media while they are hidden behind another page or the
/// app is in the background, as registrable domains. Any other page has its media paused then and
/// resumed when it is shown again. Rust-only: it is deliberately not a Tauri command and has no
/// permission, so no webview can call it.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct SetBackgroundMediaRequest {
    pub sites: Vec<String>,
}

/// The sites whose videos may open in a picture-in-picture window, as registrable domains. Any
/// other page cannot. Rust-only: it is deliberately not a Tauri command and has no permission, so
/// no webview can call it.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct SetPictureInPictureRequest {
    pub sites: Vec<String>,
}

/// The sites whose pages are asked for as a desktop page (a desktop user agent and layout), as
/// registrable domains. Every other site gets the page made for the device. Rust-only: it is
/// deliberately not a Tauri command and has no permission, so no webview can call it.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct SetDesktopSitesRequest {
    pub sites: Vec<String>,
}

/// An address to hand to the system's share sheet. Rust-only: it is deliberately not a Tauri
/// command and has no permission, so no webview can open the sheet.
#[derive(Debug, Clone, Deserialize)]
pub struct ShareRequest {
    pub url: String,
    pub title: Option<String>,
}

/// A deleted profile whose whole site data store is erased. Rust-only: not a Tauri command, so
/// no webview can erase a store.
#[derive(Debug, Clone, Deserialize)]
pub struct RemoveProfileRequest {
    /// The profile's id, a UUID.
    pub profile: String,
}
/// Deletes one favorite's isolated data store. Rust closes all matching views before erasing it.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoveStoreRequest {
    pub profile: String,
    pub store: String,
}

/// Erases the active profile's site data while preserving the listed registrable sites. Rust-only:
/// it is deliberately not a Tauri command, so no webview can request a profile-wide erase.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForgetProfileDataRequest {
    pub profile: String,
    pub keep_sites: Vec<String>,
    pub known_sites: Vec<String>,
    #[serde(default)]
    pub stores: Vec<String>,
}

/// A script for the active page. Rust-only: not a Tauri command, never reachable from a webview.
#[derive(Debug, Clone, Deserialize)]
pub struct EvaluateRequest {
    /// A JavaScript expression whose value is JSON-serializable.
    pub script: String,
    /// Run in the page's own JavaScript world instead of the app's isolated one, so the script
    /// can see what the page's scripts define (globals, properties on elements). The page can
    /// then tamper with what the script reads and returns, so only a fixed, read-only script
    /// whose answer is matched against a table of the caller's own may use it. Android and macOS
    /// have one world and ignore this.
    #[serde(default)]
    pub page_world: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EvaluateResponse {
    pub json: String,
}

/// A point in the active page's visible viewport, in CSS pixels, whose rendered color is wanted.
/// Rust-only: it is deliberately not a Tauri command and has no permission, so no webview can
/// call it.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct SampleColorRequest {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SampleColorResponse {
    pub hex: String,
}

/// Asks the device owner to prove they are present: Face ID or Touch ID, with the device
/// passcode as the system's own fallback. Rust-only: it is deliberately not a Tauri command and
/// has no permission, so no webview can call it.
#[derive(Debug, Clone, Deserialize)]
pub struct AuthenticateRequest {
    /// Why the app asks, shown by the system in its prompt.
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthenticateResponse {
    /// False when the person cancelled or failed the check; an unavailable check is an error.
    pub authenticated: bool,
}

/// Rust-owned navigation policy consumed by the native mobile delegates.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusGateSnapshot {
    pub allowed_sites: Vec<String>,
    pub expires_at_unix_ms: i64,
    pub active: bool,
}

/// The kind of biometric check this device offers, only so the shell can draw the right icon.
/// iOS reports Face ID when the device has it. Touch ID, Android (which does not say whether a
/// biometric is a face or a finger) and the Mac report a fingerprint.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BiometryKind {
    Face,
    #[default]
    Fingerprint,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BiometryResponse {
    pub kind: BiometryKind,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_errors_deserialize_legacy_payloads_and_preserve_failure_reasons() {
        let legacy: SiteViewEvent =
            serde_json::from_str(r#"{"type":"error","message":"offline"}"#).unwrap();
        assert!(matches!(
            legacy,
            SiteViewEvent::Error {
                message,
                session: None,
                reason: None,
                url: None,
            } if message == "offline"
        ));

        let scoped: SiteViewEvent = serde_json::from_str(
            r#"{"type":"error","message":"ignored","session":"boot","reason":"timedOut"}"#,
        )
        .unwrap();
        assert!(matches!(
            scoped,
            SiteViewEvent::Error {
                session: Some(session),
                reason: Some(FailureReason::TimedOut),
                ..
            } if session == "boot"
        ));
        assert_eq!(
            serde_json::to_value(FailureReason::SecureConnectionFailed).unwrap(),
            "secureConnectionFailed"
        );
        assert_eq!(
            serde_json::from_str::<FailureReason>(r#""localNetworkBlocked""#).unwrap(),
            FailureReason::LocalNetworkBlocked
        );
    }

    #[test]
    fn a_page_opens_with_element_hiding_unless_it_says_otherwise() {
        let open = |extra: &str| -> OpenRequest {
            serde_json::from_str(&format!(
                r#"{{"session":"s","profile":"p","url":"https://a.example/","adBlockEnabled":true,"blockPopups":true{extra}}}"#
            ))
            .unwrap()
        };
        assert!(open("").element_hiding);
        assert_eq!(open("").page_zoom, 100);
        assert!(!open(r#","elementHiding":false"#).element_hiding);
    }

    #[test]
    fn background_open_defaults_off_and_can_be_enabled() {
        let request: OpenRequest = serde_json::from_str(
            r#"{"session":"s","profile":"p","url":"https://a.example/","adBlockEnabled":true,"blockPopups":true}"#,
        )
        .unwrap();
        assert!(!request.background);
        let background: OpenRequest = serde_json::from_str(
            r#"{"session":"s","profile":"p","url":"https://a.example/","adBlockEnabled":true,"blockPopups":true,"background":true}"#,
        )
        .unwrap();
        assert!(background.background);
    }
    #[test]
    fn a_variant_and_its_base_are_kept_together_and_an_older_version_is_not() {
        let only_variant = vec!["openmedia-easylist-aaa-net".to_owned()];
        assert!(is_kept_in_store(&only_variant, "openmedia-easylist-aaa"));
        assert!(is_kept_in_store(
            &only_variant,
            "openmedia-easylist-aaa-net"
        ));
        let only_base = vec!["openmedia-easylist-aaa".to_owned()];
        assert!(is_kept_in_store(&only_base, "openmedia-easylist-aaa-net"));
        assert!(!is_kept_in_store(&only_base, "openmedia-easylist-bbb"));
        assert!(!is_kept_in_store(&only_base, "openmedia-easylist-bbb-net"));
    }
}
