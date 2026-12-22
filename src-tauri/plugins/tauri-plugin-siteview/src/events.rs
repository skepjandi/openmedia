//! The events the plugin emits to the shell. Every platform sends the same names and payloads.

pub const STATE_EVENT: &str = "siteview:state";
#[cfg(mobile)]
pub const DOWNLOAD_REQUESTED_EVENT: &str = "siteview:download-requested";
#[cfg(mobile)]
pub const ERROR_EVENT: &str = "siteview:error";
pub const SESSION_ERROR_EVENT: &str = "siteview:session-error";
#[cfg(mobile)]
pub const BRIDGE_EVENT: &str = "siteview:bridge";
#[cfg(mobile)]
pub const CLOSED_EVENT: &str = "siteview:closed";
/// The OS gave the app a short slice of time to refresh collectors; the payload is the seconds.
#[cfg(mobile)]
pub const BACKGROUND_REFRESH_EVENT: &str = "siteview:background-refresh";
#[cfg(mobile)]
pub const MEMORY_EVENT: &str = "siteview:memory";
/// The shell should look for a note a system shortcut left (`shortcuts_take_pending`).
#[cfg(mobile)]
pub const SHORTCUT_NOTE_EVENT: &str = "siteview:shortcut-note";
pub const POPUP_BLOCKED_EVENT: &str = "siteview:popup-blocked";
/// A site page opened a `mailto:`, `tel:` or `sms:` link. Nothing opens until the user confirms.
pub const SYSTEM_LINK_EVENT: &str = "siteview:system-link";
/// A site page tried to load an address the app refused, such as during a focus session. Nothing
/// loads.
pub const NAVIGATION_REFUSED_EVENT: &str = "siteview:navigation-refused";
#[cfg(mobile)]
pub const SITE_PERMISSION_EVENT: &str = "siteview:permission-decision";
/// A main-frame HTTP navigation was cancelled before a request was sent.
pub const HTTP_REQUEST_EVENT: &str = "siteview:http-request";
pub const NOTIFICATION_TAP_EVENT: &str = "siteview:notification-tap";
/// The window the person clicked in is the one in front now (desktop, several windows showing).
#[cfg(desktop)]
pub const FOCUS_EVENT: &str = "siteview:focus";
/// Pictures of the pages an overlay hides, for the shell to draw under it: a list of
/// `{ image, x, y, width, height }`, empty when the pages are back (Windows).
#[cfg(desktop)]
pub const BACKDROP_EVENT: &str = "siteview:backdrop";
/// Whether the pictures of the pages are on view (`true`: an overlay hides the pages and they
/// stand in for them) or only behind a page in front, where the shell keeps them out of the holes
/// the page has for its controls (`false`) (Windows).
#[cfg(desktop)]
pub const BACKDROP_EXPOSED_EVENT: &str = "siteview:backdrop-exposed";
