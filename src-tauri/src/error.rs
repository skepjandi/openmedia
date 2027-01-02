use serde::{Serialize, Serializer};

pub type Result<T> = std::result::Result<T, Error>;

/// Messages here reach the UI, so none of them may contain a key, a header, or a response body.
/// `ProRequired` serializes as the stable code `pro-required`, which the shell matches to open
/// the paywall; `UsageLocked` as `usage-locked`, which the shell shows as the settings lock's
/// own message.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("a favorite needs a name of 1-20 characters")]
    InvalidFavoriteName,
    #[error(
        "a folder needs a name of 1-20 characters, a known icon, and a layout of 2 to 8 web addresses"
    )]
    InvalidFolder,
    #[error("a bookmark folder needs a name of 1-20 characters that no other bookmark folder has")]
    InvalidBookmarkFolder,
    #[error("no such bookmark folder")]
    UnknownBookmarkFolder,
    #[error("at most {0} bookmarks are allowed")]
    TooManyBookmarks(usize),
    #[error("at most {0} bookmark folders are allowed")]
    TooManyBookmarkFolders(usize),
    #[error("a profile needs a name of 1-20 characters and a known icon")]
    InvalidProfile,
    #[error("no such profile")]
    UnknownProfile,
    #[error(
        "proxy addresses must be http, https or socks5 URLs with a host and explicit port, without credentials, path, query or fragment"
    )]
    InvalidProxy,
    #[error("proxy routing is not supported on this platform")]
    ProxyUnsupported,
    #[error("the profile in use cannot be deleted; switch to another one first")]
    ActiveProfile,
    #[error("at most {0} profiles are allowed")]
    TooManyProfiles(usize),
    #[error("a landing page must be an address on the favorite's own site")]
    InvalidLanding,
    #[error("no such site to favorite")]
    UnknownSite,
    #[error("this page is not behind a lock")]
    NotLocked,
    #[error("only mailto, tel and sms links can open in another app")]
    NotSystemLink,
    #[error(
        "search engines need a name, a short nickname, and one HTTPS URL template containing %s"
    )]
    InvalidSearchEngine,
    #[error("a keep-list entry must be a registrable site")]
    InvalidForgetSite,
    #[error("automatic clearing waits 5, 15, 30, 60 or 240 minutes, or is off")]
    InvalidAutoClear,
    #[error("automatic clearing is not available on this system")]
    AutoClearUnsupported,
    #[error("search text must be at most {0} characters on one line")]
    Find(usize),
    #[error("{0}")]
    Import(String),
    #[error("vault-locked")]
    VaultLocked,
    #[error("password vault: {0}")]
    Vault(&'static str),
    #[error("{0}")]
    LoginForm(&'static str),
    #[error("the bottom margin can be at most {0} pixels")]
    InvalidMargin(u32),
    #[error("page zoom must be from 50% to 300% in 10% steps")]
    InvalidPageZoom,
    #[error("invalid dark mode choice: {0}")]
    InvalidDarkMode(&'static str),
    #[error("invalid usage record: {0}")]
    InvalidUsage(&'static str),
    #[error("invalid focus session: {0}")]
    InvalidFocusSession(&'static str),
    #[error("focus-session-active")]
    FocusSessionActive,
    #[error("focus-session-locked")]
    FocusSessionLocked,
    #[error("page-not-secure")]
    PageNotSecure,
    #[error("usage-locked")]
    UsageLocked,
    #[error("invalid chat: {0}")]
    InvalidChat(&'static str),
    #[error("invalid snippet: {0}")]
    InvalidSnippet(&'static str),
    #[error("at most 100 snippets are allowed")]
    TooManySnippets,
    #[error("no such snippet")]
    UnknownSnippet,
    #[error("invalid saved word: {0}")]
    InvalidVocabulary(&'static str),
    #[error("at most 500 saved words are allowed")]
    TooManyVocabulary,
    #[error("no such saved word")]
    UnknownVocabulary,
    #[error("no such fan button, or it cannot be hidden")]
    UnknownFanButton,
    #[error("a focus mode needs a name of 1-40 characters and at most 1000 recipe options")]
    InvalidFocusMode,
    #[error("at most 20 focus modes are allowed")]
    TooManyFocusModes,
    #[error("no such focus mode")]
    UnknownFocusMode,
    #[error("no such site option")]
    UnknownOption,
    #[error("the saved page is invalid or exceeds its size limit")]
    InvalidOfflinePage,
    #[error("offline reading is unavailable in Incognito")]
    OfflineUnavailableInIncognito,
    #[error("page images are unavailable in Incognito")]
    PageCaptureInIncognito,
    #[error("could not save the page image: {0}")]
    PageCapture(String),
    #[error("could not save the file: {0}")]
    Export(String),
    #[error(transparent)]
    Billing(#[from] tauri_plugin_billing::Error),
    #[error(transparent)]
    AppIcon(#[from] tauri_plugin_app_icon::Error),
    #[error("no such app icon")]
    UnknownAppIcon,
    #[error("pro-required")]
    ProRequired,
    #[error("Purchases are not available in this build.")]
    BillingNotConfigured,
    #[error(transparent)]
    SiteView(#[from] tauri_plugin_siteview::Error),
    #[error("could not read or write the library: {0}")]
    Storage(#[from] std::io::Error),
    #[error("the library file is corrupt: {0}")]
    Corrupt(#[from] serde_json::Error),
    #[error("the library file has unsupported version {0}")]
    UnsupportedVersion(u32),
    #[error("invalid recipe: {0}")]
    Recipe(String),
    #[error(transparent)]
    RuleEditor(#[from] crate::rule_editor::RuleEditorError),
    #[error("{0}")]
    Collector(String),
    /// A background run has no hidden page view, so a collector that reads rendered pages waits
    /// for the app to be open. Not a failure of the collector.
    #[error("this collector reads rendered pages, so it refreshes only while the app is open")]
    ForegroundOnly,
    /// A site that did not answer at all: no connection, no reply in time.
    #[error("{0}")]
    Unreachable(&'static str),
    #[error("{0}")]
    Blocked(crate::collectors::block::Block),
    #[error("recipe library: {0}")]
    Library(String),
    #[error("{0}")]
    Share(String),
    #[error(transparent)]
    Feedback(#[from] crate::share::feedback::FeedbackError),
    #[error("invalid provider: {0}")]
    InvalidProvider(String),
    #[error("provider not found")]
    ProviderNotFound,
    #[error("at most {0} providers are allowed")]
    TooManyProviders(usize),
    #[error("invalid api key: {0}")]
    InvalidKey(&'static str),
    #[error("no api key is saved for this provider")]
    NoKey,
    #[error("secure storage failed: {0}")]
    Secret(String),
    #[error("{0}")]
    Connection(String),
    #[error("This build is updated through its store.")]
    SelfUpdateUnavailable,
    #[error("ad blocking failed: {0}")]
    AdBlock(String),
    #[error("{0}")]
    Download(String),
    #[error("keyboard shortcuts are for the desktop app")]
    NotDesktop,
    #[error("the menu bar could not be built: {0}")]
    Menu(String),
    #[error("invalid menu shortcuts: {0}")]
    InvalidShortcuts(&'static str),
    #[error("library lock poisoned")]
    Poisoned,
    #[error("the reference image must be a PNG, JPEG, WebP or GIF of at most 8 MB")]
    InvalidReferenceImage,
    #[error("the reference image settings are out of range")]
    InvalidReference,
    #[error("the reference overlay is only available on desktop")]
    ReferenceDesktopOnly,
}

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        match self {
            Self::RuleEditor(error) => serializer.serialize_str(error.code()),
            other => serializer.serialize_str(&other.to_string()),
        }
    }
}
