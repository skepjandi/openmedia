use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicU64, Ordering},
    },
};

use serde::{Deserialize, Serialize};
use tauri_plugin_siteview::validate::parse_web_url;
use url::Url;

#[cfg(desktop)]
use crate::clear_data::Countdown;
use uuid::Uuid;

use crate::accessibility::Accessibility;
use crate::ai::{AiSettings, MAX_PROVIDERS, ProviderConfig, ProviderInput};
use crate::autoplay::AutoplayMode;
use crate::block_categories::{BlockCategory, resolve_categories};
use crate::clear_data::AUTO_CLEAR_IDLE_MINUTES;
use crate::dark_mode::{DarkMode, SiteDark, SiteDarkMode};
use crate::error::{Error, Result};
use crate::gpc::GpcMode;
use crate::grayscale::Grayscale;
use crate::hover_preview::HoverPreviewMode;
use crate::recipes::{OptionChoices, OptionValue};
use crate::reference_overlay::Settings;
use crate::tiles::Tiles;
use crate::video_controls::{
    MAX_HEIGHT as MAX_VIDEO_HEIGHT, PanelLabels, SiteVideo, VideoControls,
};
use tauri_plugin_siteview::site::site_of_host;

const FORMAT_VERSION: u32 = 6;
const MAX_HISTORY: usize = 100;
const MAX_BACK: usize = 20;
pub const MAX_FAVORITE_NAME_CHARS: usize = 20;
/// A page title longer than this is cut; the fan shows only the start of it anyway.
const MAX_BOOKMARK_TITLE_CHARS: usize = 80;
/// The most bookmarks and bookmark folders kept, so the file stays small.
const MAX_BOOKMARKS: usize = 1000;
const MAX_BOOKMARK_FOLDERS: usize = 50;
const MAX_ICON_CHARS: usize = 200_000;
/// The most site icons the app keeps. Each one is a small PNG, so this stays well under a
/// megabyte.
const MAX_ICONS: usize = 200;
const MAX_HTTP_APPROVALS: usize = 500;
const HTTP_APPROVAL_TTL_SECS: u64 = 14 * 24 * 60 * 60;
/// Enough to clear a home indicator and a tab bar; more would leave no page to look at.
pub const MAX_BOTTOM_MARGIN: u32 = 200;
/// The fan buttons that have no switch of their own and can be hidden (the `tool` kinds in
/// `Fab.tsx`). Settings is absent: it is the way back to these switches.
const FAN_BUTTONS: [&str; 6] = [
    "stats", "tabs", "history", "profiles", "controls", "darkMode",
];
const ICON_PREFIX: &str = "data:image/png;base64,";

const YOUTUBE_FAVORITE: (&str, &str) = ("YouTube", "https://m.youtube.com/");
/// The four favorites a version 2 library started with. Only the upgrade to version 3 reads them,
/// to recognise a library that was never changed.
const VERSION_2_FAVORITES: [(&str, &str); 4] = [
    ("Instagram", "https://www.instagram.com/"),
    ("Facebook", "https://www.facebook.com/"),
    ("Twitter", "https://twitter.com/"),
    ("Reddit", "https://www.reddit.com/"),
];

/// What a new library holds when the person picks nothing in the guide: the default search
/// engine, so the app opens on a page and the quick-access menu has one entry.
const DEFAULT_FAVORITES: [(&str, &str); 1] = [("Google", "https://www.google.com/")];

/// How many sites the onboarding guide, the importer and the recipe library put in quick access.
/// Mirrors `QUICK_ACCESS_LIMIT` in the shell.
pub const FAVORITE_LIMIT: usize = 5;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// A reader-defined HTTPS search engine. The URL is validated before it is stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomSearchEngine {
    pub name: String,
    pub nickname: String,
    pub url_template: String,
}

impl CustomSearchEngine {
    pub fn validate(&self) -> Result<()> {
        let name = self.name.trim();
        let nickname = self.nickname.trim();
        let template = self.url_template.trim();
        if name.is_empty()
            || name.chars().count() > 40
            || nickname.is_empty()
            || nickname.len() > 16
            || !nickname
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
            || template.matches("%s").count() != 1
        {
            return Err(Error::InvalidSearchEngine);
        }
        let parsed = url::Url::parse(&template.replace("%s", "openmedia-query"))
            .map_err(|_| Error::InvalidSearchEngine)?;
        if parsed.scheme() != "https"
            || parsed.host_str().is_none()
            || !parsed.username().is_empty()
            || parsed.password().is_some()
        {
            return Err(Error::InvalidSearchEngine);
        }
        Ok(())
    }
}
#[cfg(test)]
mod custom_search_engine_tests {
    use super::CustomSearchEngine;

    fn engine(template: &str) -> CustomSearchEngine {
        CustomSearchEngine {
            name: "Example".into(),
            nickname: "ex".into(),
            url_template: template.into(),
        }
    }

    #[test]
    fn accepts_only_https_templates_with_one_query_marker() {
        assert!(engine("https://search.example/?q=%s").validate().is_ok());
        assert!(engine("http://search.example/?q=%s").validate().is_err());
        assert!(engine("https://search.example/").validate().is_err());
        assert!(
            engine("https://search.example/?q=%s&again=%s")
                .validate()
                .is_err()
        );
        assert!(
            engine("https://user@search.example/?q=%s")
                .validate()
                .is_err()
        );
    }

    #[test]
    fn custom_engines_are_profile_persisted() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        let library = super::Library::load(path.clone()).unwrap();
        let saved = engine("https://search.example/?q=%s");
        library
            .set_custom_search_engines(vec![saved.clone()])
            .unwrap();
        library
            .set_active_custom_search_engine(Some("ex".into()))
            .unwrap();
        drop(library);
        let loaded = super::Library::load(path).unwrap();
        let state = loaded.state().unwrap();
        assert_eq!(state.custom_search_engines, vec![saved]);
        assert_eq!(state.active_custom_search_engine.as_deref(), Some("ex"));
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SearchEngine {
    DuckDuckGo,
    #[default]
    Google,
    Bing,
    Brave,
    Ecosia,
    Startpage,
    Yahoo,
}

impl SearchEngine {
    /// The engine's front page, which the app opens at launch when the start page asks for it.
    /// Same hosts as the shell's `searchEngines.ts`.
    pub fn home_url(self) -> &'static str {
        match self {
            Self::DuckDuckGo => "https://duckduckgo.com/",
            Self::Google => "https://www.google.com/",
            Self::Bing => "https://www.bing.com/",
            Self::Brave => "https://search.brave.com/",
            Self::Ecosia => "https://www.ecosia.org/",
            Self::Startpage => "https://www.startpage.com/",
            Self::Yahoo => "https://search.yahoo.com/",
        }
    }
}

/// What the command bar has selected when it opens. Chat is the assistant, which is Pro: the
/// shell opens in Auto instead while Pro is off, and the choice itself is kept.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CommandBarMode {
    #[default]
    Auto,
    Link,
    Search,
    Chat,
}

/// A tool the command sheet can show inline. A tool not shown inline sits behind the More popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SheetTool {
    Find,
    PickElement,
    Audit,
    Reader,
    SaveOffline,
    SavedPages,
    Snippets,
    QrCode,
    Rewrite,
    PageTranslate,
    Share,
    SaveImage,
    SaveMedia,
    SaveFullPage,
    MyDetails,
    Fill,
    Desktop,
    ClearData,
}

/// The tools a new library shows inline on the command sheet.
pub const DEFAULT_SHEET_TOOLS: &[SheetTool] = &[SheetTool::Find, SheetTool::Share];

/// What the app opens at launch.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StartPage {
    /// The page the user was last on, else the first favorite.
    #[default]
    LastPage,
    /// The home page of the search engine the user picked.
    SearchHome,
}

/// Which set of favorites and recipe choices is in play. Incognito is the second, separate set
/// the user switches to; nothing in it shows in the normal one, or the other way round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Incognito,
}

impl From<bool> for Mode {
    fn from(incognito: bool) -> Self {
        if incognito {
            Self::Incognito
        } else {
            Self::Normal
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Favorite {
    pub id: Uuid,
    pub name: String,
    pub url: String,
    /// A small PNG `data:` URL fetched from the site itself; filled in when the state is read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Whether a rise in the page's unread count raises a local notification. On by default,
    /// so favorites saved before the setting existed keep notifying.
    #[serde(default = "enabled")]
    pub notify: bool,
    /// Where a new session of this favorite starts instead of `url`; always an address on the
    /// favorite's own registrable domain. None opens `url`, which is also what a file saved
    /// before landing pages existed means.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub landing: Option<String>,
    /// The folder this favorite is filed in; favorites that share a name share a folder. None
    /// keeps it loose, which is also what a file saved before folders existed means.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// Device-local isolated site data store. It is persisted but never serialized to the shell.
    #[serde(rename = "storeId", default, skip_serializing)]
    pub store_id: Option<Uuid>,
    /// Whether this favorite uses a separate sign-in store; its UUID remains Rust-only.
    #[serde(rename = "separateSignIn", default)]
    pub separate_sign_in: bool,
    /// Whether opening this favorite's site asks the device owner first. See `favorite_lock`.
    #[serde(default)]
    pub lock: bool,
}
#[derive(Serialize)]
struct StoredFavorite<'a> {
    #[serde(flatten)]
    favorite: &'a Favorite,
    #[serde(rename = "storeId", skip_serializing_if = "Option::is_none")]
    store_id: Option<Uuid>,
}

fn serialize_favorites<S>(
    favorites: &[Favorite],
    serializer: S,
) -> std::result::Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    favorites
        .iter()
        .map(|favorite| StoredFavorite {
            favorite,
            store_id: favorite.store_id,
        })
        .collect::<Vec<_>>()
        .serialize(serializer)
}

/// The longest icon name a folder or profile may carry.
pub const MAX_ICON_NAME_CHARS: usize = 24;

/// Whether `name` can name one of the icons the shell draws (`briefcase`, `music`): lowercase
/// letters, digits and hyphens, starting with a letter. The shell owns the drawings, so a name it
/// does not know is drawn as no icon.
pub fn is_icon_name(name: &str) -> bool {
    name.len() <= MAX_ICON_NAME_CHARS
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The emoji earlier versions offered as folder icons, and the drawn icon that took each one's
/// place. Read only when a library is loaded, to carry a saved choice over.
const EMOJI_ICONS: [(&str, &str); 24] = [
    ("📁", "folder"),
    ("⭐", "star"),
    ("❤", "heart"),
    ("🏠", "home"),
    ("💼", "briefcase"),
    ("🎬", "film"),
    ("🎵", "music"),
    ("🎮", "game"),
    ("📚", "book"),
    ("📰", "news"),
    ("🛒", "cart"),
    ("✈", "plane"),
    ("🍔", "food"),
    ("💬", "chat"),
    ("📷", "camera"),
    ("🎓", "school"),
    ("💰", "money"),
    ("🔧", "wrench"),
    ("🧪", "flask"),
    ("🌍", "globe"),
    ("⚽", "ball"),
    ("🧠", "brain"),
    ("🔒", "lock"),
    ("🎨", "palette"),
];

/// A folder as the user manages it: a name and, when chosen, an icon. Favorites name the folder
/// they are in; a folder with no favorites lives only here. Without an icon the folder shows the
/// icons of what is in it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Folder {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// How the desktop window manager arranges the folder's favorites when the folder is dropped
    /// on the page; each window is a favorite of the folder, by its address. None opens a default
    /// arrangement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<Tiles>,
}

impl Favorite {
    /// The address a new session of this favorite opens.
    pub fn start_url(&self) -> &str {
        self.landing.as_deref().unwrap_or(&self.url)
    }
}

/// A page the user saved to remember, free of charge. Unlike a favorite it is a page, not a
/// site: it opens exactly where it was saved. Bookmarks are not quick access and never appear on
/// the floating button's dial.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bookmark {
    pub url: String,
    pub title: String,
    /// The bookmark folder it is filed in; loose when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
}

/// The bookmarks, newest first, and the folders they may be filed in (empty ones included).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Bookmarks {
    pub items: Vec<Bookmark>,
    pub folders: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FavoriteInput {
    #[serde(default)]
    pub id: Option<Uuid>,
    pub name: String,
    pub url: String,
    #[serde(default = "enabled")]
    pub notify: bool,
    /// An address, or a path such as `/feed` on the favorite's own site; blank means none.
    #[serde(default)]
    pub landing: Option<String>,
    /// A folder name; blank means none. At most `MAX_FAVORITE_NAME_CHARS` characters.
    #[serde(default)]
    pub folder: Option<String>,
    /// Whether this favorite uses its own persistent store. Rust owns the store UUID.
    #[serde(rename = "separateSignIn", default)]
    pub separate_sign_in: bool,
    /// Whether opening the site asks the device owner first; a lock is only ever lifted with
    /// the owner's check, see `set_favorites`.
    #[serde(default)]
    pub lock: bool,
}

/// Everything the shell needs at startup.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    pub profile_id: Uuid,
    pub favorites: Vec<Favorite>,
    /// The folders the user manages, with their icons; includes empty ones.
    pub folders: Vec<Folder>,
    pub history: Vec<String>,
    pub last_url: Option<String>,
    /// The pages behind `last_url`, oldest first, so Back still works after a restart.
    pub last_back: Vec<String>,
    pub onboarded: bool,
    pub theme: Theme,
    pub ad_block: bool,
    /// App-wide cookie-notice filters, off unless enabled by the reader.
    pub cookie_notices: bool,
    /// Optional filter groups selected for this profile.
    pub block_categories: Vec<BlockCategory>,
    /// Number of bundled seed rules in each optional category.
    pub block_category_rule_counts: BTreeMap<String, usize>,
    /// Whether the reader has written filter rules of their own ("My filters").
    pub user_filters: bool,
    /// Drops the pop-ups and redirects a page opens on its own that are no sign-in. Part of ad
    /// blocking: it has no effect while ad blocking is off.
    pub block_popups: bool,
    /// Ask before using HTTP on hosts eligible for a publicly trusted certificate.
    pub ask_before_http: bool,
    /// Opens the most used favorites quietly once the first page has loaded, so switching to one is
    /// instant. On by default.
    pub preload_favorites: bool,
    /// Hands `mailto:`, `tel:` and `sms:` links to the system app once the user confirms. On by default.
    pub system_links: bool,
    /// The sites whose `mailto:`, `tel:` and `sms:` links are not handed to the system app.
    pub system_link_disabled_sites: Vec<String>,
    /// Pixels kept clear under every page, unless the site has its own.
    pub bottom_margin: u32,
    /// The sites whose media keeps playing in the background.
    pub background_media_sites: Vec<String>,
    /// The sites whose videos may open in a picture-in-picture window.
    pub picture_in_picture_sites: Vec<String>,
    /// The sites whose pages are asked for as a desktop page.
    pub desktop_sites: Vec<String>,
    /// Sites whose cookies and storage survive Forget, stored as registrable domains.
    pub forget_keep_sites: Vec<String>,
    pub forget_on_exit: bool,
    /// Minutes without shell input before the active profile's cache is cleared; 0 is off.
    pub auto_clear_idle_minutes: u32,
    /// The registrable domains where ad blocking is disabled.
    pub ad_block_disabled_sites: Vec<String>,
    /// Whether assistant text rewrite is available globally.
    pub assistant_rewrite: bool,
    /// Registrable domains where assistant text rewrite is disabled.
    pub assistant_rewrite_disabled_sites: Vec<String>,
    /// Registrable domains where page translation is excluded.
    pub page_translate_excluded_sites: Vec<String>,
    pub back_button: bool,
    /// Whether the floating button fans out the color picker. Off by default.
    pub color_picker: bool,
    /// Whether the floating button fans out the technology detector. Off by default.
    pub tech_detector: bool,
    /// Whether the floating button fans out the reference overlay (desktop only). Off by default.
    pub reference_overlay: bool,
    /// Whether the floating button's fan shows the Collectors button. Off by default.
    pub collectors_button: bool,
    /// Whether the floating button's fan shows the bookmark button. Off by default.
    pub bookmark_button: bool,
    /// Whether the floating button's fan shows a Reload / Stop button. Off by default.
    pub reload_button: bool,
    /// Whether adding a recipe or collector adds one to its public download count. On by default.
    pub count_downloads: bool,
    /// The fan's buttons the user hid (see `FAN_BUTTONS`). Settings is never one of them.
    pub fan_hidden: Vec<String>,
    /// Show the exact AI payload and ask before sending it.
    pub ai_preview: bool,
    /// Prefer compact, semantic page data in assistant requests.
    pub ai_compact_snapshot: bool,
    /// The language the user picked, as a BCP 47 tag. `None` follows the device's language.
    pub locale: Option<String>,
    /// The engine the command bar searches with.
    pub search_engine: SearchEngine,
    pub custom_search_engines: Vec<CustomSearchEngine>,
    pub active_custom_search_engine: Option<String>,
    pub accessibility: Accessibility,
    pub video_controls: VideoControls,
    /// What the user chose for one site's video controls, by registrable domain.
    pub video_sites: BTreeMap<String, SiteVideo>,
    pub dark_mode: DarkMode,
    /// What the user chose for each site's page size, as a percentage.
    pub page_zooms: BTreeMap<String, u16>,
    /// What the user chose for one site's dark mode, by registrable domain.
    pub dark_sites: BTreeMap<String, SiteDark>,
    pub grayscale: Grayscale,
    pub grayscale_sites: BTreeMap<String, SiteDarkMode>,
    /// The reader's reference image settings by registrable domain; the picture itself is never kept.
    pub reference_sites: BTreeMap<String, Settings>,
    /// What the user chose for autoplay: `allow` or `ask`.
    pub autoplay: AutoplayMode,
    /// Per-site autoplay choices by registrable domain; a site without one follows `autoplay`.
    pub autoplay_sites: BTreeMap<String, AutoplayMode>,
    /// When the hover preview shows: `off`, `hover` or `key`.
    pub hover_preview: HoverPreviewMode,
    /// Per-site hover preview choices by registrable domain; a site without one follows `hover_preview`.
    pub hover_preview_sites: BTreeMap<String, HoverPreviewMode>,
    /// Whether pages are told the reader opts out of the sale or sharing of their data: `off` or `on`.
    pub gpc: GpcMode,
    /// Per-site Global Privacy Control choices by registrable domain; a site without one follows `gpc`.
    pub gpc_sites: BTreeMap<String, GpcMode>,
    /// The pages saved to remember, and their folders.
    pub bookmarks: Bookmarks,
    /// What the app opens at launch.
    pub start_page: StartPage,
    /// What the command bar has selected when it opens.
    pub command_bar_mode: CommandBarMode,
    /// The tools the command sheet shows inline, or None until the user chooses (every tool inline).
    pub sheet_tools: Option<Vec<SheetTool>>,
}

impl AppState {
    /// The state the shell shows: Pro-only switches read as off without Pro. Saved values are kept.
    pub fn in_effect(mut self, pro: bool) -> Self {
        if !pro {
            self.color_picker = false;
            self.tech_detector = false;
            self.dark_mode = DarkMode::default();
            self.dark_sites.clear();
        }
        self
    }
}

/// A camera, microphone, or location permission a site has requested.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SitePermissionKind {
    Camera,
    Microphone,
    Location,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SitePermissionGrant {
    pub site: String,
    pub kind: SitePermissionKind,
    pub allowed: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalMuteWords {
    pub enabled: bool,
    pub words: Vec<String>,
}

pub type LocalMuteWordSettings = BTreeMap<String, BTreeMap<String, LocalMuteWords>>;

pub const MAX_LOCAL_MUTE_WORDS: usize = 32;
pub const MAX_LOCAL_MUTE_WORD_CHARS: usize = 80;

/// One account on a reader's block list: the key a recipe's `blockList` rule reads from a page,
/// and a label to show. The key is opaque to the library; only the rule that reads it gives it
/// meaning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockedAccount {
    pub key: String,
    pub label: String,
}

/// The accounts one `blockList` rule hides, and the accounts it keeps visible. Where a key is in
/// both, the allowed list wins.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalBlockList {
    #[serde(default)]
    pub blocked: Vec<BlockedAccount>,
    #[serde(default)]
    pub allowed: Vec<BlockedAccount>,
}

/// Block lists by recipe id, then rule id.
pub type LocalBlockLists = BTreeMap<String, BTreeMap<String, LocalBlockList>>;

pub const MAX_LOCAL_BLOCK_KEYS: usize = 500;
pub const MAX_BLOCK_KEY_CHARS: usize = 200;
pub const MAX_BLOCK_LABEL_CHARS: usize = 80;

pub const MAX_BLOCK_LIST_FILE_BYTES: usize = 256 * 1024;
pub const BLOCK_LIST_FILE_FORMAT: &str = "openmedia-block-lists";
pub const BLOCK_LIST_FILE_VERSION: u32 = 1;

/// A block-list file: one recipe's lists, exported to or imported from a JSON file the user chose.
/// Nothing in it reaches a page until the recipe's rules read it.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BlockListFile {
    pub format: String,
    pub version: u32,
    pub recipe: String,
    pub lists: Vec<BlockListFileRule>,
}

/// The lists for one `blockList` rule inside a block-list file.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BlockListFileRule {
    pub rule: String,
    #[serde(default)]
    pub blocked: Vec<BlockedAccount>,
    #[serde(default)]
    pub allowed: Vec<BlockedAccount>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FocusMode {
    pub id: String,
    pub name: String,
    pub options: OptionChoices,
}

/// A text snippet, inserted from Page tools or by typing its trigger where that is switched on.
/// Its text may hold `{date}`, `{time}` and `{cursor}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Snippet {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger: Option<String>,
    pub text: String,
}

pub const MAX_SNIPPETS: usize = 100;
pub const MAX_SNIPPET_NAME_CHARS: usize = 80;
pub const MAX_SNIPPET_TRIGGER_CHARS: usize = 32;
pub const MAX_SNIPPET_TEXT_CHARS: usize = 4000;

/// A word the reader looked up and saved for review, with the gloss shown then and the page it
/// came from. `level` is the review box (1-5) and `due_at` the Unix time in milliseconds it is
/// next due; the shell owns the schedule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VocabWord {
    pub id: String,
    pub word: String,
    pub gloss: String,
    pub source_url: String,
    pub saved_at: i64,
    pub level: u8,
    pub due_at: i64,
}

pub const MAX_VOCABULARY: usize = 500;
pub const MAX_VOCAB_WORD_CHARS: usize = 120;
pub const MAX_VOCAB_GLOSS_CHARS: usize = 300;
pub const MAX_VOCAB_SOURCE_CHARS: usize = 2048;
pub const VOCAB_LEVELS: u8 = 5;

fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
        })
}

fn checked_vocab_text(text: &str, max_chars: usize, reason: &'static str) -> Result<String> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > max_chars || text.chars().any(char::is_control) {
        return Err(Error::InvalidVocabulary(reason));
    }
    Ok(text.to_owned())
}

/// Keeps only a web address the reader could have opened, without its query or fragment, which
/// can carry tokens.
fn checked_vocab_source(source: &str) -> Result<String> {
    let mut url = url::Url::parse(source.trim())
        .map_err(|_| Error::InvalidVocabulary("the page address is not valid"))?;
    if !matches!(url.scheme(), "http" | "https") || source.chars().count() > MAX_VOCAB_SOURCE_CHARS
    {
        return Err(Error::InvalidVocabulary("the page address is not valid"));
    }
    url.set_query(None);
    url.set_fragment(None);
    Ok(url.into())
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LibraryData {
    version: u32,
    profile_id: Uuid,
    #[serde(serialize_with = "serialize_favorites")]
    favorites: Vec<Favorite>,
    /// Favorite stores whose favorite is gone and whose data is not yet erased. Written in the
    /// same save that drops the favorite, so a crash or a failed erase can be retried.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pending_store_erase: BTreeSet<Uuid>,
    #[serde(default)]
    folders: Vec<Folder>,
    last_url: Option<String>,
    #[serde(default)]
    last_back: Vec<String>,
    #[serde(default)]
    onboarded: bool,
    #[serde(default)]
    theme: Theme,
    /// On by default; the shell can turn blocking off.
    #[serde(default = "enabled")]
    ad_block: bool,
    /// Off by default; this adds the bundled EasyList Cookie rules when blocking applies.
    #[serde(default)]
    cookie_notices: bool,
    /// Optional filter groups selected for this profile; empty for profiles created before the setting existed.
    #[serde(default)]
    block_categories: BTreeSet<BlockCategory>,
    /// The reader's own block and hide rules, one per line. Empty until written; always cut down
    /// to plain rules before it is converted, whatever put it here.
    #[serde(default)]
    user_filters: String,
    /// On by default, and only in force while `ad_block` is on.
    #[serde(default = "enabled")]
    block_popups: bool,
    /// Off by default to preserve the existing browsing flow.
    #[serde(default)]
    ask_before_http: bool,
    /// Per-host approvals; an entry expires two weeks after the user allowed it.
    #[serde(default)]
    http_approvals: BTreeMap<String, u64>,
    #[serde(default = "enabled")]
    preload_favorites: bool,
    #[serde(default = "enabled")]
    system_links: bool,
    #[serde(default)]
    system_link_disabled_sites: BTreeSet<String>,
    /// Toggles the user changed, by recipe id and then option id. Anything absent keeps the
    /// recipe's default, so shipping a recipe with a new option needs no migration.
    #[serde(default)]
    site_options: OptionChoices,
    /// Recipe toggles for incognito mode, kept apart from `site_options`. Stored on the device
    /// like every other setting: the biometric check is a screen lock, not encryption.
    #[serde(default)]
    incognito_site_options: OptionChoices,
    /// Per-profile words applied only to explicitly selected text-aware recipe rules.
    #[serde(default)]
    local_mute_words: LocalMuteWordSettings,
    /// Per-profile account block lists of `blockList` rules, never in a recipe or a backup.
    #[serde(default)]
    local_block_lists: LocalBlockLists,
    /// Named snapshots of recipe option values, local to this profile.
    #[serde(default)]
    focus_modes: Vec<FocusMode>,

    /// The quick-access set shown while incognito. Never in `AppState`; the shell asks for it
    /// after a biometric check. `None` until first read or saved: the set then starts as the
    /// default favorites, with no recipe sites, and an emptied set stays empty.
    #[serde(default)]
    incognito_favorites: Option<Vec<Favorite>>,
    /// The incognito set's folders, kept apart from `folders`.
    #[serde(default)]
    incognito_folders: Vec<Folder>,
    #[serde(default)]
    bottom_margin: u32,
    /// Per-site bottom margins by recipe id; a site without an entry uses `bottom_margin`.
    #[serde(default)]
    site_bottom_margins: BTreeMap<String, u32>,
    /// The sites where ad blocking is disabled, by registrable domain.
    #[serde(default)]
    ad_block_disabled_sites: BTreeSet<String>,
    #[serde(default = "enabled")]
    assistant_rewrite: bool,
    #[serde(default)]
    assistant_rewrite_disabled_sites: BTreeSet<String>,
    #[serde(default)]
    page_translate_excluded_sites: BTreeSet<String>,
    /// The sites (registrable domains) whose media keeps playing while their page is hidden or the
    /// app is in the background. Every other site's media is paused then.
    #[serde(default)]
    background_media_sites: BTreeSet<String>,
    /// The sites (registrable domains) whose videos may open in picture-in-picture. Off for every
    /// other site.
    #[serde(default)]
    picture_in_picture_sites: BTreeSet<String>,
    /// The sites (registrable domains) asked for as a desktop page: a desktop user agent and
    /// layout. Off for every other site.
    #[serde(default)]
    desktop_sites: BTreeSet<String>,
    /// Explicit per-site choices for native browser permission prompts.
    #[serde(default)]
    site_permissions: BTreeMap<String, BTreeMap<SitePermissionKind, bool>>,
    /// Off by default; the shell can show a floating back button over the page.
    #[serde(default)]
    back_button: bool,
    /// Off by default; the floating button can fan out the color picker.
    #[serde(default)]
    color_picker: bool,
    /// Off by default; the floating button can fan out the technology detector.
    #[serde(default)]
    tech_detector: bool,
    /// Off by default; the fan can show the reference overlay button on desktop.
    #[serde(default)]
    reference_overlay: bool,
    /// Off by default; the fan can show a button that opens Collectors.
    #[serde(default)]
    collectors_button: bool,
    /// Off by default: the fan shows the bookmark button.
    #[serde(default)]
    bookmark_button: bool,
    /// Off by default: the fan can show a Stop / Reload button.
    #[serde(default)]
    reload_button: bool,
    /// On by default: an added recipe or collector adds one to its public download count.
    #[serde(default = "enabled")]
    count_downloads: bool,
    /// Empty by default: the fan buttons the user hid.
    #[serde(default)]
    fan_hidden: BTreeSet<String>,
    /// On by default: the assistant shows what it will send and waits for the user.
    #[serde(default = "enabled")]
    ai_preview: bool,
    /// Off by default: use the compact semantic AI snapshot.
    #[serde(default)]
    ai_compact_snapshot: bool,
    /// Site icons by host. They come from the sites themselves and hold nothing private.
    #[serde(default)]
    icons: BTreeMap<String, String>,
    /// Site data that should survive a profile-wide Forget action.
    #[serde(default)]
    forget_keep_sites: Vec<String>,
    /// Erase the active profile's site data when the app next starts after exit.
    #[serde(default)]
    forget_on_exit: bool,
    /// Minutes without shell input before the active profile's cache is cleared; 0 is off.
    #[serde(default)]
    auto_clear_idle_minutes: u32,
    /// Unix seconds of the last shell input or site activity: the start of the auto-clear countdown.
    /// Kept across restarts, so a restart does not restart the countdown.
    #[serde(default)]
    auto_clear_last_input: u64,
    /// Whether the cache was already cleared for the quiet spell that began at `auto_clear_last_input`.
    #[serde(default)]
    auto_clear_cleared: bool,
    /// Addresses the user typed, newest first.
    #[serde(default)]
    history: Vec<String>,
    /// Provider settings without keys; keys live in the OS secure store.
    #[serde(default)]
    ai: AiSettings,
    /// The language the user picked, as a BCP 47 tag. `None` follows the device's language.
    /// The shell owns the list of languages, so an unknown tag is kept but never used.
    #[serde(default)]
    locale: Option<String>,
    /// Google until the user picks another.
    #[serde(default)]
    search_engine: SearchEngine,
    /// Reader-defined search engines stored with this profile.
    #[serde(default)]
    custom_search_engines: Vec<CustomSearchEngine>,
    #[serde(default)]
    active_custom_search_engine: Option<String>,
    /// Epilepsy protection and the reading aids for dyslexia; all off until chosen.
    #[serde(default)]
    accessibility: Accessibility,
    /// The controls for full-screen video feeds: the panel on a tap is off until switched on.
    #[serde(default)]
    video_controls: VideoControls,
    /// Per-site video controls choices by registrable domain; a site without an entry follows
    /// `video_controls`.
    #[serde(default)]
    video_sites: BTreeMap<String, SiteVideo>,
    /// Dark mode for pages; off until switched on.
    #[serde(default)]
    dark_mode: DarkMode,
    /// Per-site page zoom percentages, by registrable domain.
    #[serde(default)]
    page_zooms: BTreeMap<String, u16>,
    /// Per-site dark mode choices by registrable domain; a site without an entry follows
    /// `dark_mode`.
    #[serde(default)]
    dark_sites: BTreeMap<String, SiteDark>,
    /// The grayscale look for pages; off until switched on.
    #[serde(default)]
    grayscale: Grayscale,
    /// Per-site grayscale choices by registrable domain; a site without an entry follows
    /// `grayscale`.
    #[serde(default)]
    grayscale_sites: BTreeMap<String, SiteDarkMode>,
    /// Reference image settings per site, by registrable domain.
    #[serde(default)]
    reference_sites: BTreeMap<String, Settings>,
    /// Whether media may start on its own; allow until changed.
    #[serde(default)]
    autoplay: AutoplayMode,
    /// Per-site autoplay choices by registrable domain; a site without one follows `autoplay`.
    #[serde(default)]
    autoplay_sites: BTreeMap<String, AutoplayMode>,
    /// When the hover preview shows; off until changed.
    #[serde(default)]
    hover_preview: HoverPreviewMode,
    /// Per-site hover preview choices by registrable domain; a site without one follows `hover_preview`.
    #[serde(default)]
    hover_preview_sites: BTreeMap<String, HoverPreviewMode>,
    /// Whether pages are sent the Global Privacy Control signal; off until changed.
    #[serde(default)]
    gpc: GpcMode,
    /// Per-site Global Privacy Control choices by registrable domain; a site without one follows `gpc`.
    #[serde(default)]
    gpc_sites: BTreeMap<String, GpcMode>,
    /// The pages saved to remember, newest first. Normal set only: nothing is saved while incognito.
    #[serde(default)]
    bookmarks: Vec<Bookmark>,
    /// The names of the bookmark folders, so an empty folder is kept.
    #[serde(default)]
    bookmark_folders: Vec<String>,
    /// The single bookmark an earlier version kept. Read once, moved into `bookmarks`, never
    /// written back.
    #[serde(default, skip_serializing)]
    bookmark: Option<Bookmark>,
    /// The last page until the user picks the search engine's home page.
    #[serde(default)]
    start_page: StartPage,
    /// Auto until the user picks the mode the command bar opens in.
    #[serde(default)]
    command_bar_mode: CommandBarMode,
    /// None for a library saved before the choice existed: every tool stays inline.
    #[serde(default)]
    sheet_tools: Option<Vec<SheetTool>>,
    /// The snippets the user saved for this profile, in the order they were added.
    #[serde(default)]
    snippets: Vec<Snippet>,
    /// Whether typing a snippet's trigger expands it on pages; off until switched on.
    #[serde(default)]
    snippet_triggers: bool,
    /// Typed-trigger choices by exact host name; a site without an entry follows
    /// `snippet_triggers`.
    #[serde(default)]
    snippet_trigger_sites: BTreeMap<String, bool>,
    /// Words the reader saved for review, in the order they were saved.
    #[serde(default)]
    vocabulary: Vec<VocabWord>,
}

/// Something the app set aside or dropped while it read a library file. Shown to the user once.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Recovery {
    /// The file could not be read. It is kept as `kept`, and the defaults took its place.
    Reset { file: String, kept: String },
    /// `count` favorites could not be read and were removed. The file as it was is kept as `backup`.
    FavoritesDropped { count: usize, backup: String },
}

fn defaults(profile_id: Uuid) -> LibraryData {
    LibraryData {
        profile_id,
        ..default_data()
    }
}

/// The user's favorites, page, theme and provider settings, persisted as one JSON file per
/// profile. Holds no secrets and no cookies: site sessions live in the native data store of
/// `profile_id`, and API keys in the OS secure store. A switch of profile puts another profile's
/// file in place (`adopt`); the app keeps this one object.
pub struct Library {
    path: Mutex<PathBuf>,
    data: Mutex<LibraryData>,
    /// Sites a usage warning has turned grey today. Held in memory only: the shell sends it
    /// again whenever it reads the day's usage, so a restart or a new day starts from none.
    usage_grayscale: Mutex<BTreeSet<String>>,
    /// The video panel's names in the language the app shows. Held in memory only: the shell
    /// sends them at every launch and language change.
    panel_labels: Mutex<Option<PanelLabels>>,
    /// Unix seconds of the last write of the auto-clear countdown. Held in memory only, so input
    /// reports reach the disk at most once every `AUTO_CLEAR_SAVE_EVERY_SECS`.
    auto_clear_saved_at: AtomicU64,
}

/// Input reports reach the disk at most this often.
const AUTO_CLEAR_SAVE_EVERY_SECS: u64 = 60;

impl Library {
    pub fn load(path: PathBuf) -> Result<Self> {
        Ok(Self::open(path, Uuid::new_v4())?.0)
    }

    /// Opens the library at `path`. A file that cannot be read is set aside and the defaults for
    /// `profile_id` take its place. Favorites that cannot be read are dropped, and the file as it
    /// was before the repair is kept beside it. What was set aside or dropped is returned.
    pub fn open(path: PathBuf, profile_id: Uuid) -> Result<(Self, Vec<Recovery>)> {
        let mut recovery = Vec::new();
        let (data, save) = match fs::read(&path) {
            Ok(bytes) => match parse(&bytes) {
                Ok(parsed) => {
                    if parsed.migrated {
                        fs::copy(&path, backup_path(&path))?;
                    }
                    if parsed.unreadable > 0 {
                        recovery.push(Recovery::FavoritesDropped {
                            count: parsed.unreadable,
                            backup: file_name(&backup_path(&path)),
                        });
                    }
                    (parsed.data, parsed.migrated)
                }
                Err(Error::Corrupt(_) | Error::UnsupportedVersion(_)) => {
                    let kept = set_aside(&path)?;
                    recovery.push(Recovery::Reset {
                        file: file_name(&path),
                        kept: file_name(&kept),
                    });
                    (defaults(profile_id), true)
                }
                Err(error) => return Err(error),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                (defaults(profile_id), true)
            }
            Err(error) => return Err(error.into()),
        };
        let library = Self {
            path: Mutex::new(path),
            data: Mutex::new(data),
            usage_grayscale: Mutex::new(BTreeSet::new()),
            panel_labels: Mutex::new(None),
            auto_clear_saved_at: AtomicU64::new(0),
        };
        if save {
            let data = library.lock()?;
            library.save(&data)?;
        }
        Ok((library, recovery))
    }

    /// Writes a new profile's library at `path`: the defaults, with the site data store
    /// `profile_id`, in the language and theme given. The guide runs when it is first opened.
    pub fn create(
        path: &Path,
        profile_id: Uuid,
        locale: Option<String>,
        theme: Theme,
    ) -> Result<()> {
        let data = LibraryData {
            profile_id,
            locale,
            theme,
            ..default_data()
        };
        write_atomically(path, &serde_json::to_vec_pretty(&data)?)?;
        Ok(())
    }

    /// Takes over `other`'s file and everything in it, as a switch of profile does. Later changes
    /// are saved to that file.
    pub fn adopt(&self, other: Library) -> Result<()> {
        let mut data = self.lock()?;
        let mut path = self.path.lock().map_err(|_| Error::Poisoned)?;
        *data = other.data.into_inner().map_err(|_| Error::Poisoned)?;
        *path = other.path.into_inner().map_err(|_| Error::Poisoned)?;
        Ok(())
    }

    pub fn profile_id(&self) -> Result<Uuid> {
        Ok(self.lock()?.profile_id)
    }

    /// Settings and favorites that are safe to move to another device. History, session state,
    /// permissions, profile identity and recipe toggles are deliberately left behind.
    pub fn backup_data(&self) -> Result<serde_json::Value> {
        let data = serde_json::to_value(&*self.lock()?)?;
        Ok(backup_library_value(data))
    }

    pub fn validate_backup(value: &serde_json::Value) -> Result<()> {
        let mut candidate = serde_json::to_value(default_data())?;
        merge_backup_library(&mut candidate, value)?;
        let text = serde_json::to_string(&candidate)?;
        parse(text.as_bytes())?;
        Ok(())
    }

    pub fn restore_backup(&self, value: &serde_json::Value) -> Result<()> {
        let mut current = self.lock()?;
        let mut candidate = serde_json::to_value(&*current)?;
        merge_backup_library(&mut candidate, value)?;
        let text = serde_json::to_string(&candidate)?;
        let parsed = parse(text.as_bytes())?.data;
        self.save(&parsed)?;
        *current = parsed;
        Ok(())
    }

    /// The language the user picked; `None` follows the device.
    pub fn locale(&self) -> Result<Option<String>> {
        Ok(self.lock()?.locale.clone())
    }

    /// The page to open at launch: the search engine's home page when the user asked for it,
    /// otherwise the last page the user was on, else the first favorite. An address that no
    /// longer parses is skipped, so a damaged file cannot leave the app empty.
    pub fn start_url(&self) -> Result<Option<String>> {
        let data = self.lock()?;
        if data.start_page == StartPage::SearchHome {
            return Ok(Some(data.search_engine.home_url().to_owned()));
        }
        Ok(data
            .last_url
            .iter()
            .map(String::as_str)
            .chain(data.favorites.iter().map(Favorite::start_url))
            .find(|url| parse_web_url(url).is_ok())
            .map(str::to_owned))
    }

    pub fn state(&self) -> Result<AppState> {
        let data = self.lock()?;
        Ok(AppState {
            profile_id: data.profile_id,
            favorites: with_icons(&data, &data.favorites),
            folders: data.folders.clone(),
            history: data.history.clone(),
            last_url: data.last_url.clone(),
            last_back: data.last_back.clone(),
            onboarded: data.onboarded,
            theme: data.theme,
            ad_block: data.ad_block,
            cookie_notices: data.cookie_notices,
            block_categories: resolve_categories(&data.block_categories),
            user_filters: !data.user_filters.is_empty(),
            block_category_rule_counts: crate::ad_block::category_rule_counts()?,
            block_popups: data.block_popups,
            preload_favorites: data.preload_favorites,
            system_links: data.system_links,
            system_link_disabled_sites: data.system_link_disabled_sites.iter().cloned().collect(),
            ask_before_http: data.ask_before_http,
            bottom_margin: data.bottom_margin,
            background_media_sites: data.background_media_sites.iter().cloned().collect(),
            picture_in_picture_sites: data.picture_in_picture_sites.iter().cloned().collect(),
            desktop_sites: data.desktop_sites.iter().cloned().collect(),
            ad_block_disabled_sites: data.ad_block_disabled_sites.iter().cloned().collect(),
            assistant_rewrite: data.assistant_rewrite,
            assistant_rewrite_disabled_sites: data
                .assistant_rewrite_disabled_sites
                .iter()
                .cloned()
                .collect(),
            page_translate_excluded_sites: data
                .page_translate_excluded_sites
                .iter()
                .cloned()
                .collect(),
            back_button: data.back_button,
            color_picker: data.color_picker,
            tech_detector: data.tech_detector,
            reference_overlay: data.reference_overlay,
            collectors_button: data.collectors_button,
            reload_button: data.reload_button,
            bookmark_button: data.bookmark_button,
            count_downloads: data.count_downloads,
            fan_hidden: data.fan_hidden.iter().cloned().collect(),
            ai_preview: data.ai_preview,
            ai_compact_snapshot: data.ai_compact_snapshot,
            locale: data.locale.clone(),
            search_engine: data.search_engine,
            custom_search_engines: data.custom_search_engines.clone(),
            active_custom_search_engine: data.active_custom_search_engine.clone(),
            accessibility: data.accessibility,
            video_controls: data.video_controls.clone(),
            video_sites: data.video_sites.clone(),
            dark_mode: data.dark_mode.clone(),
            page_zooms: data.page_zooms.clone(),
            dark_sites: data.dark_sites.clone(),
            grayscale: data.grayscale.clone(),
            grayscale_sites: data.grayscale_sites.clone(),
            reference_sites: data.reference_sites.clone(),
            autoplay: data.autoplay,
            autoplay_sites: data.autoplay_sites.clone(),
            hover_preview: data.hover_preview,
            hover_preview_sites: data.hover_preview_sites.clone(),
            gpc: data.gpc,
            gpc_sites: data.gpc_sites.clone(),
            bookmarks: bookmarks_of(&data),
            start_page: data.start_page,
            command_bar_mode: data.command_bar_mode,
            sheet_tools: data.sheet_tools.clone(),
            forget_keep_sites: data.forget_keep_sites.clone(),
            forget_on_exit: data.forget_on_exit,
            auto_clear_idle_minutes: data.auto_clear_idle_minutes,
        })
    }

    /// Remembers the language the user picked. `None` puts the app back on the device's language.
    pub fn set_locale(&self, locale: Option<String>) -> Result<()> {
        let mut data = self.lock()?;
        data.locale = locale;
        self.save(&data)
    }

    pub fn bookmarks(&self) -> Result<Bookmarks> {
        let data = self.lock()?;
        Ok(bookmarks_of(&data))
    }

    /// Saves `url` among the bookmarks, newest first. A page already saved keeps its place and
    /// folder and takes the new title. `folder` must be one that exists; blank means loose. An
    /// empty title falls back to the host, and a long one is cut.
    pub fn add_bookmark(&self, url: &str, title: &str, folder: Option<&str>) -> Result<Bookmarks> {
        let parsed = parse_web_url(url)?;
        let url = parsed.to_string();
        let title = bookmark_title(title, parsed.host_str().unwrap_or_default());
        let mut data = self.lock()?;
        let folder = known_bookmark_folder(&data.bookmark_folders, folder)?;
        if let Some(at) = data
            .bookmarks
            .iter()
            .position(|bookmark| bookmark.url == url)
        {
            data.bookmarks[at].title = title;
            if folder.is_some() {
                data.bookmarks[at].folder = folder;
            }
        } else {
            if data.bookmarks.len() >= MAX_BOOKMARKS {
                return Err(Error::TooManyBookmarks(MAX_BOOKMARKS));
            }
            data.bookmarks.insert(0, Bookmark { url, title, folder });
        }
        self.save(&data)?;
        Ok(bookmarks_of(&data))
    }

    pub fn remove_bookmark(&self, url: &str) -> Result<Bookmarks> {
        let mut data = self.lock()?;
        data.bookmarks.retain(|bookmark| bookmark.url != url);
        self.save(&data)?;
        Ok(bookmarks_of(&data))
    }

    /// Files a bookmark in `folder`, or takes it out of its folder when `folder` is blank.
    pub fn move_bookmark(&self, url: &str, folder: Option<&str>) -> Result<Bookmarks> {
        let mut data = self.lock()?;
        let folder = known_bookmark_folder(&data.bookmark_folders, folder)?;
        if let Some(bookmark) = data
            .bookmarks
            .iter_mut()
            .find(|bookmark| bookmark.url == url)
        {
            bookmark.folder = folder;
        }
        self.save(&data)?;
        Ok(bookmarks_of(&data))
    }

    /// Creates a bookmark folder; one that already exists (ignoring case) is left as it is.
    pub fn add_bookmark_folder(&self, name: &str) -> Result<Bookmarks> {
        let name = bookmark_folder_name(name)?;
        let mut data = self.lock()?;
        if !data
            .bookmark_folders
            .iter()
            .any(|known| same_folder_name(known, &name))
        {
            if data.bookmark_folders.len() >= MAX_BOOKMARK_FOLDERS {
                return Err(Error::TooManyBookmarkFolders(MAX_BOOKMARK_FOLDERS));
            }
            data.bookmark_folders.push(name);
        }
        self.save(&data)?;
        Ok(bookmarks_of(&data))
    }

    /// Renames a folder; the bookmarks in it follow. A name another folder has is refused.
    pub fn rename_bookmark_folder(&self, from: &str, to: &str) -> Result<Bookmarks> {
        let to = bookmark_folder_name(to)?;
        let mut data = self.lock()?;
        let at = data
            .bookmark_folders
            .iter()
            .position(|known| same_folder_name(known, from.trim()))
            .ok_or(Error::UnknownBookmarkFolder)?;
        if data
            .bookmark_folders
            .iter()
            .enumerate()
            .any(|(other, known)| other != at && same_folder_name(known, &to))
        {
            return Err(Error::InvalidBookmarkFolder);
        }
        let old = std::mem::replace(&mut data.bookmark_folders[at], to.clone());
        for bookmark in &mut data.bookmarks {
            if bookmark.folder.as_deref() == Some(old.as_str()) {
                bookmark.folder = Some(to.clone());
            }
        }
        self.save(&data)?;
        Ok(bookmarks_of(&data))
    }

    /// Deletes a folder. The bookmarks in it stay, without a folder.
    pub fn remove_bookmark_folder(&self, name: &str) -> Result<Bookmarks> {
        let mut data = self.lock()?;
        let name = name.trim();
        data.bookmark_folders
            .retain(|known| !same_folder_name(known, name));
        for bookmark in &mut data.bookmarks {
            if bookmark
                .folder
                .as_deref()
                .is_some_and(|folder| same_folder_name(folder, name))
            {
                bookmark.folder = None;
            }
        }
        self.save(&data)?;
        Ok(bookmarks_of(&data))
    }

    pub fn set_search_engine(&self, engine: SearchEngine) -> Result<()> {
        let mut data = self.lock()?;
        data.search_engine = engine;
        data.active_custom_search_engine = None;
        self.save(&data)
    }
    pub fn set_active_custom_search_engine(&self, nickname: Option<String>) -> Result<()> {
        let mut data = self.lock()?;
        if let Some(nickname) = &nickname
            && !data
                .custom_search_engines
                .iter()
                .any(|engine| engine.nickname == *nickname)
        {
            return Err(Error::InvalidSearchEngine);
        }
        data.active_custom_search_engine = nickname;
        self.save(&data)
    }

    pub fn set_custom_search_engines(&self, engines: Vec<CustomSearchEngine>) -> Result<()> {
        if engines.len() > 12 {
            return Err(Error::InvalidSearchEngine);
        }
        let mut nicknames = BTreeSet::new();
        for engine in &engines {
            engine.validate()?;
            if !nicknames.insert(engine.nickname.to_lowercase()) {
                return Err(Error::InvalidSearchEngine);
            }
        }
        let mut data = self.lock()?;
        if data
            .active_custom_search_engine
            .as_ref()
            .is_some_and(|nickname| {
                !engines
                    .iter()
                    .any(|engine| engine.nickname.eq_ignore_ascii_case(nickname))
            })
        {
            data.active_custom_search_engine = None;
        }
        data.custom_search_engines = engines
            .into_iter()
            .map(|mut engine| {
                engine.name = engine.name.trim().to_owned();
                engine.nickname = engine.nickname.trim().to_ascii_lowercase();
                engine.url_template = engine.url_template.trim().to_owned();
                engine
            })
            .collect();
        self.save(&data)
    }

    pub fn set_start_page(&self, start_page: StartPage) -> Result<()> {
        let mut data = self.lock()?;
        data.start_page = start_page;
        self.save(&data)
    }

    pub fn set_command_bar_mode(&self, mode: CommandBarMode) -> Result<()> {
        let mut data = self.lock()?;
        data.command_bar_mode = mode;
        self.save(&data)
    }

    pub fn set_sheet_tools(&self, tools: Vec<SheetTool>) -> Result<()> {
        let mut data = self.lock()?;
        data.sheet_tools = Some(tools);
        self.save(&data)
    }

    pub fn set_favorites(&self, inputs: Vec<FavoriteInput>) -> Result<Vec<Favorite>> {
        let mut data = self.lock()?;
        let favorites = inputs
            .into_iter()
            .map(|input| {
                let previous = input
                    .id
                    .and_then(|id| data.favorites.iter().find(|favorite| favorite.id == id));
                let store_id = if input.separate_sign_in {
                    previous
                        .and_then(|favorite| favorite.store_id)
                        .or_else(|| Some(Uuid::new_v4()))
                } else {
                    None
                };
                let mut favorite = favorite_from_input(input)?;
                if let Some(previous) = previous {
                    favorite.id = previous.id;
                }
                favorite.store_id = store_id;
                favorite.separate_sign_in = store_id.is_some();
                Ok(favorite)
            })
            .collect::<Result<Vec<_>>>()?;
        let kept = favorites
            .iter()
            .filter_map(|favorite| favorite.store_id)
            .collect::<BTreeSet<_>>();
        let dropped = data
            .favorites
            .iter()
            .filter_map(|favorite| favorite.store_id)
            .filter(|store| !kept.contains(store))
            .collect::<Vec<_>>();
        data.favorites = favorites;
        data.pending_store_erase.extend(dropped);
        self.save(&data)?;
        Ok(with_icons(&data, &data.favorites))
    }

    /// Erases every pending favorite store through `erase(profile, store)` and forgets each one
    /// that went. The profile and the pending stores are read under one lock, so a store is never
    /// paired with another profile's id when a profile switch lands mid-way. Every store is tried
    /// even if one fails; the first failure is returned afterwards, and the failed ones stay
    /// pending for the next attempt (including after a restart).
    pub fn erase_pending_stores(
        &self,
        mut erase: impl FnMut(Uuid, Uuid) -> Result<()>,
    ) -> Result<()> {
        let (profile, pending) = {
            let data = self.lock()?;
            (
                data.profile_id,
                data.pending_store_erase.iter().copied().collect::<Vec<_>>(),
            )
        };
        let mut failure = None;
        for store in pending {
            match erase(profile, store) {
                Ok(()) => {
                    let mut data = self.lock()?;
                    data.pending_store_erase.remove(&store);
                    self.save(&data)?;
                }
                Err(error) => {
                    failure.get_or_insert(error);
                }
            }
        }
        failure.map_or(Ok(()), Err)
    }

    /// Every store this profile's favorites own, plus removed ones whose erase is still pending,
    /// so deleting the profile or clearing its data reaches them too.
    pub fn favorite_store_ids(&self) -> Result<Vec<Uuid>> {
        let data = self.lock()?;
        Ok(data
            .favorites
            .iter()
            .filter_map(|favorite| favorite.store_id)
            .chain(data.pending_store_erase.iter().copied())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect())
    }

    pub fn favorite_store_ids_for_site(&self, site: Option<&str>) -> Result<Vec<Uuid>> {
        let data = self.lock()?;
        let site = site.map(site_of_host);
        Ok(data
            .favorites
            .iter()
            .filter(|favorite| {
                site.as_ref().is_none_or(|site| {
                    parse_web_url(&favorite.url)
                        .ok()
                        .and_then(|url| url.host_str().map(site_of_host))
                        .as_deref()
                        == Some(site.as_str())
                })
            })
            .filter_map(|favorite| favorite.store_id)
            .collect())
    }
    /// The isolated store for a normal favorite. Incognito and non-favorite opens use no
    /// persistent per-favorite store.
    pub fn resolve_store(&self, favorite_id: Uuid, mode: Mode) -> Result<Option<Uuid>> {
        if mode == Mode::Incognito {
            return Ok(None);
        }
        let data = self.lock()?;
        Ok(data
            .favorites
            .iter()
            .find(|favorite| favorite.id == favorite_id)
            .and_then(|favorite| favorite.store_id))
    }

    /// The sites a locked favorite covers; every page on them waits for the owner.
    pub fn locked_sites(&self) -> Result<Vec<String>> {
        let data = self.lock()?;
        Ok(data
            .favorites
            .iter()
            .filter(|favorite| favorite.lock)
            .filter_map(|favorite| crate::favorite_lock::favorite_site(&favorite.url))
            .collect())
    }

    /// The sites whose lock saving `inputs` over the current favorites would drop.
    pub fn dropped_locks(&self, inputs: &[FavoriteInput]) -> Result<Vec<String>> {
        let data = self.lock()?;
        Ok(crate::favorite_lock::dropped_locks(&data.favorites, inputs))
    }

    /// The folders of the normal set or, for incognito, of the private one.
    pub fn folders(&self, mode: Mode) -> Result<Vec<Folder>> {
        let data = self.lock()?;
        Ok(match mode {
            Mode::Normal => data.folders.clone(),
            Mode::Incognito => data.incognito_folders.clone(),
        })
    }

    /// Replaces a set's folders. Names are trimmed and a repeat of one already listed (ignoring
    /// case) is dropped.
    pub fn set_folders(&self, mode: Mode, folders: Vec<Folder>) -> Result<Vec<Folder>> {
        let folders = folders_from_input(folders)?;
        let mut data = self.lock()?;
        match mode {
            Mode::Normal => data.folders = folders.clone(),
            Mode::Incognito => data.incognito_folders = folders.clone(),
        }
        self.save(&data)?;
        Ok(folders)
    }

    /// The incognito quick-access set, icons filled in. Handed out only after a biometric check.
    pub fn incognito_favorites(&self) -> Result<Vec<Favorite>> {
        let mut data = self.lock()?;
        if data.incognito_favorites.is_none() {
            data.incognito_favorites = Some(default_favorites());
            self.save(&data)?;
        }
        Ok(with_icons(
            &data,
            data.incognito_favorites.as_deref().unwrap_or_default(),
        ))
    }

    pub fn set_incognito_favorites(&self, inputs: Vec<FavoriteInput>) -> Result<Vec<Favorite>> {
        let favorites = inputs
            .into_iter()
            .map(favorite_from_input)
            .collect::<Result<Vec<_>>>()?;
        let mut data = self.lock()?;
        data.incognito_favorites = Some(favorites);
        self.save(&data)?;
        Ok(with_icons(
            &data,
            data.incognito_favorites.as_deref().unwrap_or_default(),
        ))
    }

    /// Remembers the page and the pages behind it. Addresses that do not parse are dropped, and
    /// only the newest `MAX_BACK` are kept.
    pub fn set_last_url(&self, url: &str, back: &[String]) -> Result<()> {
        let url = parse_web_url(url)?.to_string();
        let mut back: Vec<String> = back
            .iter()
            .filter_map(|url| parse_web_url(url).ok())
            .map(|url| url.to_string())
            .collect();
        back.drain(..back.len().saturating_sub(MAX_BACK));
        let mut data = self.lock()?;
        data.last_url = Some(url);
        data.last_back = back;
        self.save(&data)
    }

    /// The addresses the user typed, newest first.
    pub fn history(&self) -> Result<Vec<String>> {
        Ok(self.lock()?.history.clone())
    }

    /// Remembers an address the user typed, newest first. A repeat moves to the front rather than
    /// listing twice; the list is capped.
    pub fn add_history(&self, url: &str) -> Result<Vec<String>> {
        let url = parse_web_url(url)?.to_string();
        let mut data = self.lock()?;
        data.history.retain(|seen| *seen != url);
        data.history.insert(0, url);
        data.history.truncate(MAX_HISTORY);
        self.save(&data)?;
        Ok(data.history.clone())
    }

    /// Forgets one searched address; returns the history that remains, newest first.
    pub fn remove_history(&self, url: &str) -> Result<Vec<String>> {
        let mut data = self.lock()?;
        data.history.retain(|seen| seen != url);
        prune_icons(&mut data);
        self.save(&data)?;
        Ok(data.history.clone())
    }

    /// Forgets the searched addresses and the remembered last page, like a browser's "clear
    /// history". Favorites, cookies and settings are untouched.
    pub fn clear_history(&self) -> Result<()> {
        let mut data = self.lock()?;
        data.history.clear();
        data.last_url = None;
        data.last_back.clear();
        prune_icons(&mut data);
        self.save(&data)
    }

    pub fn set_forget_keep_sites(&self, sites: Vec<String>) -> Result<()> {
        if sites.len() > 30 {
            return Err(Error::InvalidForgetSite);
        }
        let mut kept = BTreeSet::new();
        for site in sites {
            let normalized = site.trim().to_ascii_lowercase();
            let domain = tauri_plugin_siteview::site::registrable_domain(&normalized)
                .ok_or(Error::InvalidForgetSite)?;
            kept.insert(domain);
        }
        let mut data = self.lock()?;
        data.forget_keep_sites = kept.into_iter().collect();
        self.save(&data)
    }

    pub fn set_forget_on_exit(&self, enabled: bool) -> Result<()> {
        let mut data = self.lock()?;
        data.forget_on_exit = enabled;
        self.save(&data)
    }

    pub fn forget_keep_sites(&self) -> Result<Vec<String>> {
        Ok(self.lock()?.forget_keep_sites.clone())
    }

    pub fn forget_on_exit(&self) -> Result<bool> {
        Ok(self.lock()?.forget_on_exit)
    }

    /// Sets the idle time and starts its countdown at `now` (unix seconds).
    pub fn set_auto_clear_idle_minutes(&self, minutes: u32, now: u64) -> Result<()> {
        if minutes != 0 && !AUTO_CLEAR_IDLE_MINUTES.contains(&minutes) {
            return Err(Error::InvalidAutoClear);
        }
        let mut data = self.lock()?;
        data.auto_clear_idle_minutes = minutes;
        data.auto_clear_last_input = now;
        data.auto_clear_cleared = false;
        self.auto_clear_saved_at.store(now, Ordering::Relaxed);
        self.save(&data)
    }

    pub fn auto_clear_idle_minutes(&self) -> Result<u32> {
        Ok(self.lock()?.auto_clear_idle_minutes)
    }

    #[cfg(desktop)]
    pub fn auto_clear_countdown(&self) -> Result<Countdown> {
        let data = self.lock()?;
        Ok(Countdown {
            last_input: data.auto_clear_last_input,
            cleared: data.auto_clear_cleared,
        })
    }

    /// Records input at `now` (unix seconds): shell or site use, media, or a download. Nothing is
    /// written while auto-clear is off, and writes come at most once per `AUTO_CLEAR_SAVE_EVERY_SECS`,
    /// so a restart can lose that much input.
    pub fn note_auto_clear_input(&self, now: u64) -> Result<()> {
        let mut data = self.lock()?;
        if data.auto_clear_idle_minutes == 0 {
            return Ok(());
        }
        data.auto_clear_last_input = now;
        data.auto_clear_cleared = false;
        let saved_at = self.auto_clear_saved_at.load(Ordering::Relaxed);
        if now.saturating_sub(saved_at) < AUTO_CLEAR_SAVE_EVERY_SECS {
            return Ok(());
        }
        self.auto_clear_saved_at.store(now, Ordering::Relaxed);
        self.save(&data)
    }

    /// Marks the quiet spell that began at `last_input` as cleared. Ignored once input has arrived
    /// since, so a clear that raced with input does not hide the next quiet spell.
    #[cfg(desktop)]
    pub fn mark_auto_clear_cleared(&self, last_input: u64) -> Result<()> {
        let mut data = self.lock()?;
        if data.auto_clear_last_input != last_input {
            return Ok(());
        }
        data.auto_clear_cleared = true;
        self.save(&data)
    }

    pub fn set_onboarded(&self, onboarded: bool) -> Result<()> {
        let mut data = self.lock()?;
        data.onboarded = onboarded;
        self.save(&data)
    }

    pub fn set_theme(&self, theme: Theme) -> Result<()> {
        let mut data = self.lock()?;
        data.theme = theme;
        self.save(&data)
    }

    pub fn theme(&self) -> Result<Theme> {
        Ok(self.lock()?.theme)
    }

    pub fn assistant_rewrite_enabled(&self) -> Result<bool> {
        Ok(self.lock()?.assistant_rewrite)
    }

    pub fn set_assistant_rewrite(&self, enabled: bool) -> Result<()> {
        let mut data = self.lock()?;
        data.assistant_rewrite = enabled;
        self.save(&data)
    }

    pub fn assistant_rewrite_disabled_sites(&self) -> Result<Vec<String>> {
        Ok(self
            .lock()?
            .assistant_rewrite_disabled_sites
            .iter()
            .cloned()
            .collect())
    }

    pub fn set_assistant_rewrite_disabled_site(&self, site: &str, disabled: bool) -> Result<()> {
        let site = checked_site(site)?;
        let mut data = self.lock()?;
        if disabled {
            data.assistant_rewrite_disabled_sites.insert(site);
        } else {
            data.assistant_rewrite_disabled_sites.remove(&site);
        }
        self.save(&data)
    }
    pub fn assistant_rewrite_allowed(&self, site: &str) -> Result<bool> {
        let site = site_of_host(&checked_site(site)?);
        let data = self.lock()?;
        Ok(data.assistant_rewrite && !data.assistant_rewrite_disabled_sites.contains(&site))
    }

    pub fn ad_block_enabled(&self) -> Result<bool> {
        Ok(self.lock()?.ad_block)
    }

    pub fn set_ad_block(&self, enabled: bool) -> Result<()> {
        let mut data = self.lock()?;
        data.ad_block = enabled;
        self.save(&data)
    }
    pub fn cookie_notices_enabled(&self) -> Result<bool> {
        Ok(self.lock()?.cookie_notices)
    }

    pub fn set_cookie_notices(&self, enabled: bool) -> Result<()> {
        let mut data = self.lock()?;
        data.cookie_notices = enabled;
        self.save(&data)
    }
    pub fn block_categories(&self) -> Result<Vec<BlockCategory>> {
        Ok(resolve_categories(&self.lock()?.block_categories))
    }

    pub fn set_block_category(&self, category: BlockCategory, enabled: bool) -> Result<()> {
        let mut data = self.lock()?;
        if enabled {
            data.block_categories.insert(category);
        } else {
            data.block_categories.remove(&category);
        }
        self.save(&data)
    }

    pub fn user_filters(&self) -> Result<String> {
        Ok(self.lock()?.user_filters.clone())
    }

    pub fn set_user_filters(&self, text: &str) -> Result<()> {
        if text.len() > crate::user_filters::MAX_BYTES {
            return Err(Error::AdBlock(format!(
                "the filters are over {} KB",
                crate::user_filters::MAX_BYTES / 1024
            )));
        }
        let mut data = self.lock()?;
        data.user_filters = text.to_owned();
        self.save(&data)
    }

    pub fn ad_block_disabled_sites(&self) -> Result<Vec<String>> {
        Ok(self
            .lock()?
            .ad_block_disabled_sites
            .iter()
            .cloned()
            .collect())
    }

    /// The sites that would have blocking off after `site` is switched, without saving.
    pub fn ad_block_disabled_sites_with(&self, site: &str, disabled: bool) -> Result<Vec<String>> {
        let site = checked_site(site)?;
        let mut sites = self.lock()?.ad_block_disabled_sites.clone();
        if disabled {
            sites.insert(site);
        } else {
            sites.remove(&site);
        }
        Ok(sites.into_iter().collect())
    }

    pub fn set_ad_block_disabled_site(&self, site: &str, disabled: bool) -> Result<()> {
        let site = checked_site(site)?;
        let mut data = self.lock()?;
        if disabled {
            data.ad_block_disabled_sites.insert(site);
        } else {
            data.ad_block_disabled_sites.remove(&site);
        }
        self.save(&data)
    }

    pub fn page_translate_excluded_sites(&self) -> Result<Vec<String>> {
        Ok(self
            .lock()?
            .page_translate_excluded_sites
            .iter()
            .cloned()
            .collect())
    }

    pub fn set_page_translate_excluded_site(&self, site: &str, excluded: bool) -> Result<()> {
        let site = checked_site(site)?;
        let mut data = self.lock()?;
        if excluded {
            data.page_translate_excluded_sites.insert(site);
        } else {
            data.page_translate_excluded_sites.remove(&site);
        }
        self.save(&data)
    }

    /// Whether pop-ups and redirects that are no sign-in are dropped: the saved choice, in force
    /// only while ad blocking is on.
    pub fn popup_blocking_enabled(&self) -> Result<bool> {
        let data = self.lock()?;
        Ok(data.ad_block && data.block_popups)
    }

    pub fn set_block_popups(&self, enabled: bool) -> Result<()> {
        let mut data = self.lock()?;
        data.block_popups = enabled;
        self.save(&data)
    }

    pub fn ask_before_http(&self) -> Result<bool> {
        Ok(self.lock()?.ask_before_http)
    }

    pub fn set_ask_before_http(&self, enabled: bool) -> Result<()> {
        let mut data = self.lock()?;
        data.ask_before_http = enabled;
        self.save(&data)
    }

    /// Whether an HTTP URL needs consent under this profile's saved policy.
    pub fn http_needs_approval(&self, url: &str, now: u64, incognito: bool) -> Result<bool> {
        let parsed = parse_web_url(url)?;
        if parsed.scheme() != "http" || !data_host_needs_warning(parsed.host_str()) {
            return Ok(false);
        }
        let host = parsed
            .host_str()
            .unwrap_or_default()
            .trim_end_matches('.')
            .to_ascii_lowercase();
        let data = self.lock()?;
        Ok(data.ask_before_http
            && (incognito || !http_approval_is_current(data.http_approvals.get(&host), now)))
    }

    /// Remembers one host after the user allowed an HTTP connection.
    pub fn remember_http_host(&self, host: &str, now: u64) -> Result<()> {
        let host = checked_site(host)?;
        let mut data = self.lock()?;
        data.http_approvals
            .retain(|_, approved_at| http_approval_is_current(Some(approved_at), now));
        data.http_approvals.insert(host, now);
        while data.http_approvals.len() > MAX_HTTP_APPROVALS {
            if let Some(oldest) = data
                .http_approvals
                .iter()
                .min_by_key(|(_, approved_at)| *approved_at)
                .map(|(host, _)| host.clone())
            {
                data.http_approvals.remove(&oldest);
            }
        }
        self.save(&data)
    }

    pub fn set_preload_favorites(&self, enabled: bool) -> Result<()> {
        let mut data = self.lock()?;
        data.preload_favorites = enabled;
        self.save(&data)
    }

    pub fn set_system_links(&self, enabled: bool) -> Result<()> {
        let mut data = self.lock()?;
        data.system_links = enabled;
        self.save(&data)
    }

    /// Switches handing a site's `mailto:`, `tel:` and `sms:` links to the system app on or off for
    /// that site. Returns the sites that stay off afterwards.
    pub fn set_system_link_disabled_site(&self, site: &str, disabled: bool) -> Result<Vec<String>> {
        let site = checked_site(site)?;
        let mut data = self.lock()?;
        if disabled {
            data.system_link_disabled_sites.insert(site);
        } else {
            data.system_link_disabled_sites.remove(&site);
        }
        self.save(&data)?;
        Ok(data.system_link_disabled_sites.iter().cloned().collect())
    }

    /// Whether a `mailto:`, `tel:` or `sms:` link from `site` may be handed to the system app.
    pub fn system_links_allowed(&self, site: &str) -> Result<bool> {
        let site = checked_site(site)?;
        let data = self.lock()?;
        Ok(data.system_links && !data.system_link_disabled_sites.contains(&site))
    }

    pub fn site_options(&self, mode: Mode) -> Result<OptionChoices> {
        let data = self.lock()?;
        Ok(match mode {
            Mode::Normal => data.site_options.clone(),
            Mode::Incognito => data.incognito_site_options.clone(),
        })
    }

    /// Records one option's value in the given mode's choices. The caller has already checked
    /// that the recipe and option exist and accept the value.
    pub fn set_site_option(
        &self,
        mode: Mode,
        recipe: &str,
        option: &str,
        value: OptionValue,
    ) -> Result<()> {
        let mut data = self.lock()?;
        let choices = match mode {
            Mode::Normal => &mut data.site_options,
            Mode::Incognito => &mut data.incognito_site_options,
        };
        choices
            .entry(recipe.to_owned())
            .or_default()
            .insert(option.to_owned(), value);
        self.save(&data)
    }
    pub fn local_mute_words(&self) -> Result<LocalMuteWordSettings> {
        Ok(self.lock()?.local_mute_words.clone())
    }

    pub fn set_local_mute_words(
        &self,
        recipe: &str,
        rule: &str,
        enabled: bool,
        words: Vec<String>,
    ) -> Result<()> {
        if words.len() > MAX_LOCAL_MUTE_WORDS {
            return Err(Error::Recipe("at most 32 mute words are allowed".into()));
        }
        let mut normalized = BTreeSet::new();
        let mut cleaned = Vec::with_capacity(words.len());
        for word in words {
            let word = word.trim();
            let chars = word.chars().count();
            if chars == 0 || chars > MAX_LOCAL_MUTE_WORD_CHARS || word.chars().any(char::is_control)
            {
                return Err(Error::Recipe(
                    "mute words must be 1-80 printable characters".into(),
                ));
            }
            let key = word
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase();
            if !normalized.insert(key) {
                return Err(Error::Recipe("mute words must be unique".into()));
            }
            cleaned.push(word.to_owned());
        }
        let mut data = self.lock()?;
        let rules = data.local_mute_words.entry(recipe.to_owned()).or_default();
        if cleaned.is_empty() {
            rules.remove(rule);
            if rules.is_empty() {
                data.local_mute_words.remove(recipe);
            }
        } else {
            rules.insert(
                rule.to_owned(),
                LocalMuteWords {
                    enabled,
                    words: cleaned,
                },
            );
        }
        self.save(&data)
    }

    pub fn local_block_lists(&self) -> Result<LocalBlockLists> {
        Ok(self.lock()?.local_block_lists.clone())
    }

    /// Replaces one rule's block list. Labels are cut to a short printable line, and a label left
    /// empty shows the key. A list with no accounts is removed.
    pub fn set_local_block_list(
        &self,
        recipe: &str,
        rule: &str,
        list: LocalBlockList,
    ) -> Result<()> {
        let list = LocalBlockList {
            blocked: clean_accounts(list.blocked)?,
            allowed: clean_accounts(list.allowed)?,
        };
        let mut data = self.lock()?;
        if list.blocked.is_empty() && list.allowed.is_empty() {
            let rules = data.local_block_lists.entry(recipe.to_owned()).or_default();
            rules.remove(rule);
            if rules.is_empty() {
                data.local_block_lists.remove(recipe);
            }
        } else {
            data.local_block_lists
                .entry(recipe.to_owned())
                .or_default()
                .insert(rule.to_owned(), list);
        }
        self.save(&data)
    }

    /// The reader's lists for one recipe as a block-list file.
    pub fn export_local_block_lists(&self, recipe: &str) -> Result<String> {
        let data = self.lock()?;
        let lists = data
            .local_block_lists
            .get(recipe)
            .cloned()
            .unwrap_or_default();
        let file = BlockListFile {
            format: BLOCK_LIST_FILE_FORMAT.to_owned(),
            version: BLOCK_LIST_FILE_VERSION,
            recipe: recipe.to_owned(),
            lists: lists
                .into_iter()
                .map(|(rule, list)| BlockListFileRule {
                    rule,
                    blocked: list.blocked,
                    allowed: list.allowed,
                })
                .collect(),
        };
        serde_json::to_string_pretty(&file).map_err(|error| Error::Recipe(error.to_string()))
    }

    /// Adds a file's accounts to one recipe's lists, keeping the labels already there. Every rule
    /// is validated before anything is stored; returns the recipe's lists after the merge.
    pub fn merge_local_block_lists(
        &self,
        recipe: &str,
        rules: Vec<(String, LocalBlockList)>,
    ) -> Result<BTreeMap<String, LocalBlockList>> {
        let mut data = self.lock()?;
        let mut merged = data
            .local_block_lists
            .get(recipe)
            .cloned()
            .unwrap_or_default();
        for (rule, incoming) in rules {
            let incoming = LocalBlockList {
                blocked: clean_accounts(incoming.blocked)?,
                allowed: clean_accounts(incoming.allowed)?,
            };
            let current = merged.remove(&rule).unwrap_or_default();
            let list = LocalBlockList {
                blocked: union_accounts(current.blocked, incoming.blocked)?,
                allowed: union_accounts(current.allowed, incoming.allowed)?,
            };
            if !(list.blocked.is_empty() && list.allowed.is_empty()) {
                merged.insert(rule, list);
            }
        }
        if merged.is_empty() {
            data.local_block_lists.remove(recipe);
        } else {
            data.local_block_lists
                .insert(recipe.to_owned(), merged.clone());
        }
        self.save(&data)?;
        Ok(merged)
    }

    /// Adds one account to a rule's blocked list and takes it off the allowed list.
    pub fn block_account(&self, recipe: &str, rule: &str, account: BlockedAccount) -> Result<()> {
        let account = clean_account(account)?;
        let mut data = self.lock()?;
        let mut list = data
            .local_block_lists
            .get(recipe)
            .and_then(|rules| rules.get(rule))
            .cloned()
            .unwrap_or_default();
        list.allowed.retain(|allowed| allowed.key != account.key);
        if !list
            .blocked
            .iter()
            .any(|blocked| blocked.key == account.key)
        {
            if list.blocked.len() >= MAX_LOCAL_BLOCK_KEYS {
                return Err(Error::Recipe(format!(
                    "a block list holds at most {MAX_LOCAL_BLOCK_KEYS} accounts"
                )));
            }
            list.blocked.push(account);
        }
        data.local_block_lists
            .entry(recipe.to_owned())
            .or_default()
            .insert(rule.to_owned(), list);
        self.save(&data)
    }

    pub fn focus_modes(&self) -> Result<Vec<FocusMode>> {
        Ok(self.lock()?.focus_modes.clone())
    }

    pub fn save_focus_mode(
        &self,
        id: Option<&str>,
        name: &str,
        options: OptionChoices,
    ) -> Result<Vec<FocusMode>> {
        let name = name.trim();
        let option_count = options.values().map(BTreeMap::len).sum::<usize>();
        if name.is_empty()
            || name.chars().count() > 40
            || option_count > 1000
            || options.len() > 1000
        {
            return Err(Error::InvalidFocusMode);
        }

        let mut data = self.lock()?;
        let at = id
            .map(|id| {
                data.focus_modes
                    .iter()
                    .position(|mode| mode.id == id)
                    .ok_or(Error::UnknownFocusMode)
            })
            .transpose()?;
        if data
            .focus_modes
            .iter()
            .enumerate()
            .any(|(index, mode)| Some(index) != at && mode.name.eq_ignore_ascii_case(name))
        {
            return Err(Error::InvalidFocusMode);
        }
        let mode = FocusMode {
            id: at.map_or_else(
                || Uuid::new_v4().to_string(),
                |index| data.focus_modes[index].id.clone(),
            ),
            name: name.to_owned(),
            options,
        };
        if let Some(index) = at {
            data.focus_modes[index] = mode;
        } else {
            if data.focus_modes.len() >= 20 {
                return Err(Error::TooManyFocusModes);
            }
            data.focus_modes.push(mode);
        }
        self.save(&data)?;
        Ok(data.focus_modes.clone())
    }

    pub fn remove_focus_mode(&self, id: &str) -> Result<Vec<FocusMode>> {
        let mut data = self.lock()?;
        let old_len = data.focus_modes.len();
        data.focus_modes.retain(|mode| mode.id != id);
        if data.focus_modes.len() == old_len {
            return Err(Error::UnknownFocusMode);
        }
        self.save(&data)?;
        Ok(data.focus_modes.clone())
    }

    pub fn bottom_margin(&self) -> Result<u32> {
        Ok(self.lock()?.bottom_margin)
    }

    pub fn set_bottom_margin(&self, pixels: u32) -> Result<()> {
        let pixels = checked_margin(pixels)?;
        let mut data = self.lock()?;
        data.bottom_margin = pixels;
        self.save(&data)
    }

    pub fn site_bottom_margins(&self) -> Result<BTreeMap<String, u32>> {
        Ok(self.lock()?.site_bottom_margins.clone())
    }

    /// `None` returns the site to the shared margin.
    pub fn set_site_bottom_margin(&self, recipe: &str, pixels: Option<u32>) -> Result<()> {
        let pixels = pixels.map(checked_margin).transpose()?;
        let mut data = self.lock()?;
        match pixels {
            Some(pixels) => data.site_bottom_margins.insert(recipe.to_owned(), pixels),
            None => data.site_bottom_margins.remove(recipe),
        };
        self.save(&data)
    }

    pub fn background_media_sites(&self) -> Result<Vec<String>> {
        Ok(self
            .lock()?
            .background_media_sites
            .iter()
            .cloned()
            .collect())
    }

    /// Lets a site's media keep playing while hidden, or pauses it again. Returns the whole list.
    pub fn set_background_media(&self, site: &str, enabled: bool) -> Result<Vec<String>> {
        let site = checked_site(site)?;
        let mut data = self.lock()?;
        if enabled {
            data.background_media_sites.insert(site);
        } else {
            data.background_media_sites.remove(&site);
        }
        self.save(&data)?;
        Ok(data.background_media_sites.iter().cloned().collect())
    }

    pub fn picture_in_picture_sites(&self) -> Result<Vec<String>> {
        Ok(self
            .lock()?
            .picture_in_picture_sites
            .iter()
            .cloned()
            .collect())
    }

    /// Lets a site's videos open in a picture-in-picture window, or stops it. Returns the whole list.
    pub fn set_picture_in_picture(&self, site: &str, enabled: bool) -> Result<Vec<String>> {
        let site = checked_site(site)?;
        let mut data = self.lock()?;
        if enabled {
            data.picture_in_picture_sites.insert(site);
        } else {
            data.picture_in_picture_sites.remove(&site);
        }
        self.save(&data)?;
        Ok(data.picture_in_picture_sites.iter().cloned().collect())
    }

    pub fn desktop_sites(&self) -> Result<Vec<String>> {
        Ok(self.lock()?.desktop_sites.iter().cloned().collect())
    }

    /// Asks a site for its desktop page, or stops. Returns the whole list.
    pub fn set_desktop_site(&self, site: &str, enabled: bool) -> Result<Vec<String>> {
        let site = checked_site(site)?;
        let mut data = self.lock()?;
        if enabled {
            data.desktop_sites.insert(site);
        } else {
            data.desktop_sites.remove(&site);
        }
        self.save(&data)?;
        Ok(data.desktop_sites.iter().cloned().collect())
    }

    /// Stores an explicit decision for a site's native permission prompt.
    pub fn set_site_permission(
        &self,
        site: &str,
        kind: SitePermissionKind,
        allowed: bool,
    ) -> Result<()> {
        let site = site_of_host(&checked_site(site)?);
        let mut data = self.lock()?;
        data.site_permissions
            .entry(site)
            .or_default()
            .insert(kind, allowed);
        self.save(&data)
    }

    /// Removes a remembered decision; a future request asks again.
    pub fn remove_site_permission(&self, site: &str, kind: SitePermissionKind) -> Result<()> {
        let site = site_of_host(&checked_site(site)?);
        let mut data = self.lock()?;
        if let Some(permissions) = data.site_permissions.get_mut(&site) {
            permissions.remove(&kind);
            if permissions.is_empty() {
                data.site_permissions.remove(&site);
            }
        }
        self.save(&data)
    }

    pub fn site_permissions(&self) -> Result<Vec<SitePermissionGrant>> {
        Ok(self
            .lock()?
            .site_permissions
            .iter()
            .flat_map(|(site, permissions)| {
                permissions
                    .iter()
                    .map(|(kind, allowed)| SitePermissionGrant {
                        site: site.clone(),
                        kind: *kind,
                        allowed: *allowed,
                    })
            })
            .collect())
    }

    pub fn set_back_button(&self, enabled: bool) -> Result<()> {
        let mut data = self.lock()?;
        data.back_button = enabled;
        self.save(&data)
    }

    pub fn set_color_picker(&self, enabled: bool) -> Result<()> {
        let mut data = self.lock()?;
        data.color_picker = enabled;
        self.save(&data)
    }

    pub fn set_tech_detector(&self, enabled: bool) -> Result<()> {
        let mut data = self.lock()?;
        data.tech_detector = enabled;
        self.save(&data)
    }

    pub fn set_reference_overlay(&self, enabled: bool) -> Result<()> {
        let mut data = self.lock()?;
        data.reference_overlay = enabled;
        self.save(&data)
    }

    pub fn set_collectors_button(&self, enabled: bool) -> Result<()> {
        let mut data = self.lock()?;
        data.collectors_button = enabled;
        self.save(&data)
    }

    pub fn set_bookmark_button(&self, enabled: bool) -> Result<()> {
        let mut data = self.lock()?;
        data.bookmark_button = enabled;
        self.save(&data)
    }
    pub fn set_reload_button(&self, enabled: bool) -> Result<()> {
        let mut data = self.lock()?;
        data.reload_button = enabled;
        self.save(&data)
    }

    pub fn count_downloads(&self) -> Result<bool> {
        Ok(self.lock()?.count_downloads)
    }

    pub fn set_count_downloads(&self, enabled: bool) -> Result<()> {
        let mut data = self.lock()?;
        data.count_downloads = enabled;
        self.save(&data)
    }

    /// Hides or shows one of the fan's buttons. `button` must be one of `FAN_BUTTONS`.
    pub fn set_fan_button_hidden(&self, button: &str, hidden: bool) -> Result<()> {
        if !FAN_BUTTONS.contains(&button) {
            return Err(Error::UnknownFanButton);
        }
        let mut data = self.lock()?;
        if hidden {
            data.fan_hidden.insert(button.to_owned());
        } else {
            data.fan_hidden.remove(button);
        }
        self.save(&data)
    }

    pub fn accessibility(&self) -> Result<Accessibility> {
        Ok(self.lock()?.accessibility)
    }

    pub fn set_accessibility(&self, accessibility: Accessibility) -> Result<()> {
        let mut data = self.lock()?;
        data.accessibility = accessibility;
        self.save(&data)
    }

    pub fn video_controls(&self) -> Result<VideoControls> {
        Ok(self.lock()?.video_controls.clone())
    }

    pub fn set_video_controls(&self, video_controls: VideoControls) -> Result<()> {
        checked_video_height(video_controls.height)?;
        if !video_controls.subtitle_language.trim().is_empty() {
            crate::ai::translation::checked_language(&video_controls.subtitle_language)?;
        }
        let mut data = self.lock()?;
        data.video_controls = video_controls;
        self.save(&data)
    }

    pub fn video_sites(&self) -> Result<BTreeMap<String, SiteVideo>> {
        Ok(self.lock()?.video_sites.clone())
    }

    /// Saves what the user chose for one site's video controls; a choice with nothing in it
    /// returns the site to the shared one.
    pub fn set_site_video(&self, site: &str, video: SiteVideo) -> Result<()> {
        let site = checked_site(site)?;
        if let Some(height) = video.height {
            checked_video_height(height)?;
        }
        if let Some(language) = &video.subtitle_language
            && !language.trim().is_empty()
        {
            crate::ai::translation::checked_language(language)?;
        }
        let mut data = self.lock()?;
        if video.is_empty() {
            data.video_sites.remove(&site);
        } else {
            data.video_sites.insert(site, video);
        }
        self.save(&data)
    }

    pub fn dark_mode(&self) -> Result<DarkMode> {
        Ok(self.lock()?.dark_mode.clone())
    }

    pub fn set_dark_mode(&self, dark_mode: DarkMode) -> Result<()> {
        dark_mode.validate()?;
        let mut data = self.lock()?;
        data.dark_mode = dark_mode.normalized();
        self.save(&data)
    }

    pub fn dark_sites(&self) -> Result<BTreeMap<String, SiteDark>> {
        Ok(self.lock()?.dark_sites.clone())
    }

    /// Saves what the user chose for one site's dark mode; a choice with nothing in it returns
    /// the site to the global settings.
    pub fn set_site_dark(&self, site: &str, dark: SiteDark) -> Result<()> {
        let site = checked_site(site)?;
        dark.validate()?;
        let mut data = self.lock()?;
        if dark.is_empty() {
            data.dark_sites.remove(&site);
        } else {
            data.dark_sites.insert(site, dark.normalized());
        }
        self.save(&data)
    }

    pub fn snippets(&self) -> Result<Vec<Snippet>> {
        Ok(self.lock()?.snippets.clone())
    }

    /// Adds a snippet when its id is blank, or replaces the snippet with that id.
    pub fn save_snippet(&self, snippet: Snippet) -> Result<Snippet> {
        let mut snippet = checked_snippet(snippet)?;
        let mut data = self.lock()?;
        let clash = snippet.trigger.is_some()
            && data
                .snippets
                .iter()
                .any(|other| other.id != snippet.id && other.trigger == snippet.trigger);
        if clash {
            return Err(Error::InvalidSnippet(
                "another snippet already uses this trigger",
            ));
        }
        if snippet.id.is_empty() {
            if data.snippets.len() >= MAX_SNIPPETS {
                return Err(Error::TooManySnippets);
            }
            snippet.id = Uuid::new_v4().to_string();
            data.snippets.push(snippet.clone());
        } else {
            let existing = data
                .snippets
                .iter_mut()
                .find(|saved| saved.id == snippet.id)
                .ok_or(Error::UnknownSnippet)?;
            *existing = snippet.clone();
        }
        self.save(&data)?;
        Ok(snippet)
    }

    pub fn delete_snippet(&self, id: &str) -> Result<()> {
        let mut data = self.lock()?;
        let before = data.snippets.len();
        data.snippets.retain(|saved| saved.id != id);
        if data.snippets.len() == before {
            return Err(Error::UnknownSnippet);
        }
        self.save(&data)
    }

    pub fn vocabulary(&self) -> Result<Vec<VocabWord>> {
        Ok(self.lock()?.vocabulary.clone())
    }

    /// Saves a word the reader looked up. It starts at the first review level, due now.
    pub fn save_vocabulary(&self, word: &str, gloss: &str, source_url: &str) -> Result<VocabWord> {
        let mut data = self.lock()?;
        let word = checked_vocab_text(
            word,
            MAX_VOCAB_WORD_CHARS,
            "a word of 1-120 characters is needed",
        )?;
        let gloss = checked_vocab_text(
            gloss,
            MAX_VOCAB_GLOSS_CHARS,
            "a gloss of 1-300 characters is needed",
        )?;
        let source_url = checked_vocab_source(source_url)?;
        if data.vocabulary.len() >= MAX_VOCABULARY {
            return Err(Error::TooManyVocabulary);
        }
        if data.vocabulary.iter().any(|saved| saved.word == word) {
            return Err(Error::InvalidVocabulary("that word is already saved"));
        }
        let now = now_millis();
        let entry = VocabWord {
            id: Uuid::new_v4().to_string(),
            word,
            gloss,
            source_url,
            saved_at: now,
            level: 1,
            due_at: now,
        };
        data.vocabulary.push(entry.clone());
        self.save(&data)?;
        Ok(entry)
    }

    /// Sets a saved word's review level and when it is next due. The schedule is the shell's;
    /// this stores it after checking the level is one of the five boxes.
    pub fn review_vocabulary(&self, id: &str, level: u8, due_at: i64) -> Result<VocabWord> {
        if !(1..=VOCAB_LEVELS).contains(&level) {
            return Err(Error::InvalidVocabulary("the review level must be 1-5"));
        }
        let mut data = self.lock()?;
        let entry = data
            .vocabulary
            .iter_mut()
            .find(|saved| saved.id == id)
            .ok_or(Error::UnknownVocabulary)?;
        entry.level = level;
        entry.due_at = due_at;
        let reviewed = entry.clone();
        self.save(&data)?;
        Ok(reviewed)
    }

    pub fn delete_vocabulary(&self, id: &str) -> Result<()> {
        let mut data = self.lock()?;
        let before = data.vocabulary.len();
        data.vocabulary.retain(|saved| saved.id != id);
        if data.vocabulary.len() == before {
            return Err(Error::UnknownVocabulary);
        }
        self.save(&data)
    }

    pub fn snippet_triggers(&self) -> Result<bool> {
        Ok(self.lock()?.snippet_triggers)
    }

    pub fn set_snippet_triggers(&self, enabled: bool) -> Result<()> {
        let mut data = self.lock()?;
        data.snippet_triggers = enabled;
        self.save(&data)
    }

    pub fn snippet_trigger_sites(&self) -> Result<BTreeMap<String, bool>> {
        Ok(self.lock()?.snippet_trigger_sites.clone())
    }

    /// Saves one site's typed-trigger choice; `None` returns the site to the global switch.
    pub fn set_snippet_trigger_site(&self, site: &str, enabled: Option<bool>) -> Result<()> {
        let site = checked_site(site)?;
        let mut data = self.lock()?;
        match enabled {
            Some(enabled) => data.snippet_trigger_sites.insert(site, enabled),
            None => data.snippet_trigger_sites.remove(&site),
        };
        self.save(&data)
    }

    pub fn grayscale(&self) -> Result<Grayscale> {
        Ok(self.lock()?.grayscale.clone())
    }

    pub fn set_grayscale(&self, grayscale: Grayscale) -> Result<()> {
        grayscale.validate()?;
        let mut data = self.lock()?;
        data.grayscale = grayscale;
        self.save(&data)
    }

    pub fn autoplay(&self) -> Result<AutoplayMode> {
        Ok(self.lock()?.autoplay)
    }

    pub fn set_autoplay(&self, mode: AutoplayMode) -> Result<()> {
        let mut data = self.lock()?;
        data.autoplay = mode;
        self.save(&data)
    }

    pub fn autoplay_sites(&self) -> Result<BTreeMap<String, AutoplayMode>> {
        Ok(self.lock()?.autoplay_sites.clone())
    }

    /// Saves one site's autoplay choice; `None` returns the site to the global choice.
    pub fn set_site_autoplay(&self, site: &str, mode: Option<AutoplayMode>) -> Result<()> {
        let site = checked_site(site)?;
        let mut data = self.lock()?;
        match mode {
            Some(mode) => {
                data.autoplay_sites.insert(site, mode);
            }
            None => {
                data.autoplay_sites.remove(&site);
            }
        }
        self.save(&data)
    }

    pub fn hover_preview(&self) -> Result<HoverPreviewMode> {
        Ok(self.lock()?.hover_preview)
    }

    pub fn set_hover_preview(&self, mode: HoverPreviewMode) -> Result<()> {
        let mut data = self.lock()?;
        data.hover_preview = mode;
        self.save(&data)
    }

    pub fn hover_preview_sites(&self) -> Result<BTreeMap<String, HoverPreviewMode>> {
        Ok(self.lock()?.hover_preview_sites.clone())
    }

    /// Saves one site's hover preview choice; `None` returns the site to the global choice.
    pub fn set_site_hover_preview(&self, site: &str, mode: Option<HoverPreviewMode>) -> Result<()> {
        let site = checked_site(site)?;
        let mut data = self.lock()?;
        match mode {
            Some(mode) => {
                data.hover_preview_sites.insert(site, mode);
            }
            None => {
                data.hover_preview_sites.remove(&site);
            }
        }
        self.save(&data)
    }

    pub fn gpc(&self) -> Result<GpcMode> {
        Ok(self.lock()?.gpc)
    }

    pub fn set_gpc(&self, mode: GpcMode) -> Result<()> {
        let mut data = self.lock()?;
        data.gpc = mode;
        self.save(&data)
    }

    pub fn gpc_sites(&self) -> Result<BTreeMap<String, GpcMode>> {
        Ok(self.lock()?.gpc_sites.clone())
    }

    /// Reads the global and per-site Global Privacy Control choices under one lock.
    pub fn with_gpc<T>(
        &self,
        read: impl FnOnce(GpcMode, &BTreeMap<String, GpcMode>) -> T,
    ) -> Result<T> {
        let data = self.lock()?;
        Ok(read(data.gpc, &data.gpc_sites))
    }

    /// Saves one site's Global Privacy Control choice; `None` returns the site to the global choice.
    pub fn set_site_gpc(&self, site: &str, mode: Option<GpcMode>) -> Result<()> {
        let site = checked_site(site)?;
        let mut data = self.lock()?;
        match mode {
            Some(mode) => {
                data.gpc_sites.insert(site, mode);
            }
            None => {
                data.gpc_sites.remove(&site);
            }
        }
        self.save(&data)
    }

    /// The reference image settings for a site; the defaults when the reader has not chosen any.
    pub fn reference_settings(&self, site: &str) -> Result<Settings> {
        let site = site_of_host(&checked_site(site)?);
        Ok(self
            .lock()?
            .reference_sites
            .get(&site)
            .copied()
            .unwrap_or_default())
    }

    /// Keeps the reader's reference image settings for a site, or forgets them with `None`.
    pub fn set_reference_settings(&self, site: &str, settings: Option<Settings>) -> Result<()> {
        let site = site_of_host(&checked_site(site)?);
        let mut data = self.lock()?;
        match settings {
            Some(settings) => {
                data.reference_sites.insert(site, settings.checked()?);
            }
            None => {
                data.reference_sites.remove(&site);
            }
        }
        self.save(&data)
    }

    pub fn grayscale_sites(&self) -> Result<BTreeMap<String, SiteDarkMode>> {
        Ok(self.lock()?.grayscale_sites.clone())
    }

    /// The per-site grayscale choices the page script gets: the reader's own, plus "on" for every
    /// site a usage warning turned grey. A choice the reader made for a site, on or off, wins.
    pub fn grayscale_script_sites(&self) -> Result<BTreeMap<String, SiteDarkMode>> {
        let mut sites = self.lock()?.grayscale_sites.clone();
        let pressed = self.usage_grayscale.lock().map_err(|_| Error::Poisoned)?;
        for site in pressed.iter() {
            sites.entry(site.clone()).or_insert(SiteDarkMode::On);
        }
        Ok(sites)
    }

    pub fn panel_labels(&self) -> Result<Option<PanelLabels>> {
        Ok(self
            .panel_labels
            .lock()
            .map_err(|_| Error::Poisoned)?
            .clone())
    }

    /// Takes the video panel's names; true when they differ from the ones held.
    pub fn set_panel_labels(&self, labels: PanelLabels) -> Result<bool> {
        let mut held = self.panel_labels.lock().map_err(|_| Error::Poisoned)?;
        let changed = held.as_ref() != Some(&labels);
        *held = Some(labels);
        Ok(changed)
    }

    /// Replaces the sites a usage reminder has turned grey today.
    pub fn set_usage_grayscale(&self, sites: &[String]) -> Result<()> {
        let sites = sites
            .iter()
            .map(|site| checked_site(site))
            .collect::<Result<BTreeSet<_>>>()?;
        *self.usage_grayscale.lock().map_err(|_| Error::Poisoned)? = sites;
        Ok(())
    }

    /// Saves one site's grayscale choice; `None` returns the site to the global switch.
    pub fn set_site_grayscale(&self, site: &str, mode: Option<SiteDarkMode>) -> Result<()> {
        let site = checked_site(site)?;
        let mut data = self.lock()?;
        match mode {
            Some(mode) => {
                data.grayscale_sites.insert(site, mode);
            }
            None => {
                data.grayscale_sites.remove(&site);
            }
        }
        self.save(&data)
    }

    /// Stores a per-site page zoom percentage; values are bounded to keep pages usable.
    pub fn set_page_zoom(&self, site: &str, percent: u16) -> Result<()> {
        let site = site_of_host(&checked_site(site)?);
        if !(50..=300).contains(&percent) || !percent.is_multiple_of(10) {
            return Err(Error::InvalidPageZoom);
        }
        let mut data = self.lock()?;
        if percent == 100 {
            data.page_zooms.remove(&site);
        } else {
            data.page_zooms.insert(site, percent);
        }
        self.save(&data)
    }

    pub fn page_zoom(&self, site: &str) -> Result<u16> {
        let site = site_of_host(&checked_site(site)?);
        Ok(self
            .lock()?
            .page_zooms
            .get(&site)
            .copied()
            .filter(|percent| (50..=300).contains(percent) && percent.is_multiple_of(10))
            .unwrap_or(100))
    }

    pub fn set_ai_preview(&self, enabled: bool) -> Result<()> {
        let mut data = self.lock()?;
        data.ai_preview = enabled;
        self.save(&data)
    }

    pub fn set_ai_compact_snapshot(&self, enabled: bool) -> Result<()> {
        let mut data = self.lock()?;
        data.ai_compact_snapshot = enabled;
        self.save(&data)
    }

    /// The pages of `urls` whose site has no cached icon yet, as `(host, page url)`. A site is
    /// known by its domain, so `www.example.com` and `example.com` count as one.
    pub fn missing_icons(&self, urls: &[String]) -> Result<Vec<(String, String)>> {
        let data = self.lock()?;
        let mut missing: Vec<(String, String)> = Vec::new();
        for url in urls {
            let Some(host) = host_of(url) else { continue };
            if icon_for_host(&data, &host).is_some() {
                continue;
            }
            if missing.iter().any(|(known, _)| same_site(known, &host)) {
                continue;
            }
            missing.push((host, url.clone()));
        }
        Ok(missing)
    }

    /// Every icon the app has cached, by host.
    pub fn icons(&self) -> Result<BTreeMap<String, String>> {
        Ok(self.lock()?.icons.clone())
    }

    /// The icons the app has for these pages, by host.
    pub fn icons_for(&self, urls: &[String]) -> Result<BTreeMap<String, String>> {
        let data = self.lock()?;
        let mut icons = BTreeMap::new();
        for url in urls {
            let Some(host) = host_of(url) else { continue };
            if let Some(icon) = icon_for_host(&data, &host) {
                icons.insert(host, icon);
            }
        }
        Ok(icons)
    }

    /// Caches one site's icon. Anything that is not a small PNG data URL is ignored.
    pub fn set_icon(&self, host: &str, data_url: &str) -> Result<()> {
        if !data_url.starts_with(ICON_PREFIX) || data_url.len() > MAX_ICON_CHARS {
            return Ok(());
        }
        let mut data = self.lock()?;
        data.icons.insert(host.to_owned(), data_url.to_owned());
        prune_icons(&mut data);
        self.save(&data)
    }

    pub fn favorites(&self) -> Result<Vec<Favorite>> {
        let data = self.lock()?;
        Ok(with_icons(&data, &data.favorites))
    }

    /// The host of every favorite, for matching saved data to the sites the user opens.
    pub fn favorite_hosts(&self) -> Result<Vec<String>> {
        let data = self.lock()?;
        Ok(data
            .favorites
            .iter()
            .filter_map(|favorite| host_of(&favorite.url))
            .collect())
    }

    /// Hosts with locally known profile data whose cookies may need clearing on Android, where
    /// WebView does not expose an API to enumerate cookie origins.
    pub fn forget_known_sites(&self) -> Result<Vec<String>> {
        let data = self.lock()?;
        let mut sites: BTreeSet<String> =
            data.icons.keys().map(|host| site_of_host(host)).collect();
        for url in data
            .history
            .iter()
            .chain(data.favorites.iter().map(|favorite| &favorite.url))
            .chain(data.last_url.iter())
            .chain(data.last_back.iter())
        {
            if let Ok(url) = Url::parse(url)
                && let Some(host) = url.host_str()
            {
                sites.insert(site_of_host(host));
            }
        }
        Ok(sites.into_iter().collect())
    }

    pub fn ai_settings(&self) -> Result<AiSettings> {
        Ok(self.lock()?.ai.clone())
    }

    pub fn provider(&self, id: Uuid) -> Result<ProviderConfig> {
        self.lock()?
            .ai
            .providers
            .iter()
            .find(|p| p.id == id)
            .cloned()
            .ok_or(Error::ProviderNotFound)
    }

    pub fn upsert_provider(&self, input: ProviderInput) -> Result<ProviderConfig> {
        let config = ProviderConfig::from_input(input)?;
        let mut data = self.lock()?;
        match data.ai.providers.iter().position(|p| p.id == config.id) {
            Some(index) => data.ai.providers[index] = config.clone(),
            None if data.ai.providers.len() >= MAX_PROVIDERS => {
                return Err(Error::TooManyProviders(MAX_PROVIDERS));
            }
            None => data.ai.providers.push(config.clone()),
        }
        if data.ai.active_id.is_none() {
            data.ai.active_id = Some(config.id);
        }
        self.save(&data)?;
        Ok(config)
    }

    pub fn delete_provider(&self, id: Uuid) -> Result<()> {
        let mut data = self.lock()?;
        let before = data.ai.providers.len();
        data.ai.providers.retain(|p| p.id != id);
        if data.ai.providers.len() == before {
            return Err(Error::ProviderNotFound);
        }
        if data.ai.active_id == Some(id) {
            data.ai.active_id = data.ai.providers.first().map(|p| p.id);
        }
        self.save(&data)
    }

    pub fn set_active_provider(&self, id: Option<Uuid>) -> Result<()> {
        let mut data = self.lock()?;
        if let Some(id) = id
            && !data.ai.providers.iter().any(|p| p.id == id)
        {
            return Err(Error::ProviderNotFound);
        }
        data.ai.active_id = id;
        self.save(&data)
    }

    fn lock(&self) -> Result<MutexGuard<'_, LibraryData>> {
        self.data.lock().map_err(|_| Error::Poisoned)
    }

    fn save(&self, data: &LibraryData) -> Result<()> {
        let path = self.path.lock().map_err(|_| Error::Poisoned)?;
        write_atomically(&path, &serde_json::to_vec_pretty(data)?)?;
        Ok(())
    }
}

/// Public names can be served by a publicly trusted certificate; local addresses cannot.
fn data_host_needs_warning(host: Option<&str>) -> bool {
    let Some(host) = host.map(str::to_ascii_lowercase) else {
        return false;
    };
    !host.is_empty()
        && host != "localhost"
        && !host.ends_with(".localhost")
        && host.contains('.')
        && host.parse::<std::net::IpAddr>().is_err()
}

pub(crate) fn http_host_needs_warning(host: &str) -> bool {
    data_host_needs_warning(Some(host))
}

fn http_approval_is_current(approved_at: Option<&u64>, now: u64) -> bool {
    approved_at.is_some_and(|approved_at| {
        *approved_at <= now && now - *approved_at < HTTP_APPROVAL_TTL_SECS
    })
}

fn checked_margin(pixels: u32) -> Result<u32> {
    if pixels > MAX_BOTTOM_MARGIN {
        return Err(Error::InvalidMargin(MAX_BOTTOM_MARGIN));
    }
    Ok(pixels)
}

fn checked_video_height(pixels: u32) -> Result<()> {
    if pixels > MAX_VIDEO_HEIGHT {
        return Err(Error::InvalidMargin(MAX_VIDEO_HEIGHT));
    }
    Ok(())
}

/// A site as a registrable domain: letters, digits, dots and hyphens only, as the shell sends it.
fn checked_site(site: &str) -> Result<String> {
    let site = site.trim().to_ascii_lowercase();
    let valid = !site.is_empty()
        && site.len() <= 253
        && !site.starts_with(['.', '-'])
        && !site.ends_with(['.', '-'])
        && site
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    if valid {
        Ok(site)
    } else {
        Err(Error::UnknownSite)
    }
}

/// A snippet as the user sent it, trimmed and checked. A blank id asks for a new snippet.
fn checked_snippet(snippet: Snippet) -> Result<Snippet> {
    let name = snippet.name.trim().to_owned();
    if name.is_empty()
        || name.chars().count() > MAX_SNIPPET_NAME_CHARS
        || name.chars().any(char::is_control)
    {
        return Err(Error::InvalidSnippet("a name of 1-80 characters is needed"));
    }
    let text = snippet.text.replace("\r\n", "\n");
    if text.trim().is_empty()
        || text.chars().count() > MAX_SNIPPET_TEXT_CHARS
        || text
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Err(Error::InvalidSnippet("the text must be 1-4000 characters"));
    }
    let trigger = snippet
        .trigger
        .map(|trigger| trigger.trim().to_owned())
        .filter(|trigger| !trigger.is_empty());
    if let Some(trigger) = &trigger {
        let valid = trigger.chars().count() <= MAX_SNIPPET_TRIGGER_CHARS
            && !trigger.chars().any(|c| c.is_whitespace() || c.is_control())
            && trigger.chars().next().is_some_and(|c| !c.is_alphanumeric());
        if !valid {
            return Err(Error::InvalidSnippet(
                "a trigger is up to 32 characters with no spaces, starting with a symbol",
            ));
        }
    }
    Ok(Snippet {
        id: snippet.id,
        name,
        trigger,
        text,
    })
}

fn enabled() -> bool {
    true
}

fn host_of(url: &str) -> Option<String> {
    parse_web_url(url).ok().and_then(|u| {
        u.host_str()
            .map(|host| host.trim_end_matches('.').to_owned())
    })
}

/// True for two hosts of one site: the same host, or two of the same domain.
fn same_site(one: &str, other: &str) -> bool {
    one.eq_ignore_ascii_case(other) || site_of_host(one) == site_of_host(other)
}

/// The cached icon for a host: the one stored for it, or the one stored for its domain.
fn icon_for_host(data: &LibraryData, host: &str) -> Option<String> {
    data.icons
        .get(host)
        .or_else(|| data.icons.get(&site_of_host(host)))
        .cloned()
}

/// The title as the bookmark keeps it: trimmed, without control characters, cut to
/// `MAX_BOOKMARK_TITLE_CHARS`, and the host (without `www.`) when nothing is left.
fn bookmark_title(title: &str, host: &str) -> String {
    let kept: String = title
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(MAX_BOOKMARK_TITLE_CHARS)
        .collect();
    if kept.is_empty() {
        host.trim_start_matches("www.").to_owned()
    } else {
        kept.trim_end().to_owned()
    }
}

fn same_folder_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// A bookmark folder's name as it is kept: trimmed, 1 to `MAX_FAVORITE_NAME_CHARS` characters,
/// no control characters.
fn bookmark_folder_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty()
        || name.chars().count() > MAX_FAVORITE_NAME_CHARS
        || name.chars().any(char::is_control)
    {
        return Err(Error::InvalidBookmarkFolder);
    }
    Ok(name.to_owned())
}

/// The existing folder `name` means (matched ignoring case), `None` for a blank name, an error
/// for a folder that does not exist.
fn known_bookmark_folder(folders: &[String], name: Option<&str>) -> Result<Option<String>> {
    let Some(name) = name.map(str::trim).filter(|name| !name.is_empty()) else {
        return Ok(None);
    };
    folders
        .iter()
        .find(|known| same_folder_name(known, name))
        .cloned()
        .map(Some)
        .ok_or(Error::UnknownBookmarkFolder)
}

/// The bookmarks the shell may show: pages that still parse, each in a folder that exists.
fn bookmarks_of(data: &LibraryData) -> Bookmarks {
    let items = data
        .bookmarks
        .iter()
        .filter(|bookmark| parse_web_url(&bookmark.url).is_ok())
        .map(|bookmark| Bookmark {
            folder: bookmark
                .folder
                .clone()
                .filter(|folder| data.bookmark_folders.contains(folder)),
            ..bookmark.clone()
        })
        .collect();
    Bookmarks {
        items,
        folders: data.bookmark_folders.clone(),
    }
}

/// Drops the icons of sites the user no longer has anywhere, and keeps the cache bounded: the
/// oldest visited sites go first, a favorite's icon (normal or incognito) never does.
fn prune_icons(data: &mut LibraryData) {
    let favorites: Vec<String> = data
        .favorites
        .iter()
        .chain(data.incognito_favorites.iter().flatten())
        .map(|favorite| favorite.url.as_str())
        .chain(data.bookmarks.iter().map(|bookmark| bookmark.url.as_str()))
        .filter_map(host_of)
        .collect();
    let history: Vec<String> = data.history.iter().filter_map(|url| host_of(url)).collect();
    let mut wanted = favorites.clone();
    wanted.extend(history.iter().cloned());
    data.icons
        .retain(|host, _| wanted.iter().any(|keep| same_site(keep, host)));
    for host in history.iter().rev() {
        if data.icons.len() <= MAX_ICONS {
            break;
        }
        if favorites.iter().any(|keep| same_site(keep, host)) {
            continue;
        }
        data.icons.retain(|cached, _| !same_site(cached, host));
    }
}

fn with_icons(data: &LibraryData, favorites: &[Favorite]) -> Vec<Favorite> {
    favorites
        .iter()
        .map(|favorite| Favorite {
            icon: host_of(&favorite.url).and_then(|host| icon_for_host(data, &host)),
            ..favorite.clone()
        })
        .collect()
}

/// The library as stored, and whether reading it changed it so it must be written back.
/// The favorites lists in a library file, which are read entry by entry so that one damaged
/// favorite cannot stop the app from starting.
const FAVORITE_LISTS: [&str; 2] = ["favorites", "incognitoFavorites"];

/// Gives a favorite whose id is not a UUID a new one and drops a favorite that still cannot be
/// read. Returns how many favorites were dropped and whether an id changed, so the caller saves
/// the repaired file.
fn repair_favorites(file: &mut serde_json::Value) -> (usize, bool) {
    let mut dropped = 0;
    let mut repaired = false;
    for key in FAVORITE_LISTS {
        let Some(list) = file.get_mut(key).and_then(serde_json::Value::as_array_mut) else {
            continue;
        };
        list.retain_mut(|entry| {
            if let Some(id) = entry.get_mut("id")
                && !id
                    .as_str()
                    .is_some_and(|text| Uuid::parse_str(text).is_ok())
            {
                *id = serde_json::Value::String(Uuid::new_v4().to_string());
                repaired = true;
            }
            let readable = serde_json::from_value::<Favorite>(entry.clone()).is_ok();
            dropped += usize::from(!readable);
            readable
        });
    }
    (dropped, repaired)
}

/// A library file as read: its data, whether it must be written back, and how many of its
/// favorites could not be read and were dropped.
struct Parsed {
    data: LibraryData,
    migrated: bool,
    unreadable: usize,
}

fn parse(bytes: &[u8]) -> Result<Parsed> {
    let mut file: serde_json::Value = serde_json::from_slice(bytes)?;
    let (unreadable, repaired) = repair_favorites(&mut file);
    let mut data: LibraryData = serde_json::from_value(file)?;
    match data.version {
        2 => {
            let previous_defaults = &VERSION_2_FAVORITES;
            if data.favorites.len() == previous_defaults.len()
                && data
                    .favorites
                    .iter()
                    .zip(previous_defaults)
                    .all(|(favorite, (name, url))| favorite.name == *name && favorite.url == *url)
            {
                data.favorites.push(favorite_from_input(FavoriteInput {
                    id: None,
                    name: YOUTUBE_FAVORITE.0.to_owned(),
                    url: YOUTUBE_FAVORITE.1.to_owned(),
                    notify: true,
                    lock: false,
                    landing: None,
                    folder: None,
                    separate_sign_in: false,
                })?);
            }
        }
        3 | 4 | 5 | FORMAT_VERSION => {}
        version => return Err(Error::UnsupportedVersion(version)),
    }
    let dropped = drop_foreign_landings(&mut data.favorites)
        | data
            .incognito_favorites
            .as_deref_mut()
            .is_some_and(drop_foreign_landings);
    let moved = match data.bookmark.take() {
        Some(single) => {
            if !data.bookmarks.iter().any(|known| known.url == single.url) {
                data.bookmarks.push(single);
            }
            true
        }
        None => false,
    };
    let redrawn =
        migrate_folder_icons(&mut data.folders) | migrate_folder_icons(&mut data.incognito_folders);
    let migrated =
        data.version != FORMAT_VERSION || dropped || redrawn || moved || repaired || unreadable > 0;
    data.version = FORMAT_VERSION;
    Ok(Parsed {
        data,
        migrated,
        unreadable,
    })
}

/// Reads a block-list file. The size, the format name and the version are checked here; the
/// recipe and its rules are checked where the file is applied.
pub fn parse_block_list_file(text: &str) -> Result<BlockListFile> {
    if text.len() > MAX_BLOCK_LIST_FILE_BYTES {
        return Err(Error::Recipe(format!(
            "a block list file is at most {MAX_BLOCK_LIST_FILE_BYTES} bytes"
        )));
    }
    let file: BlockListFile = serde_json::from_str(text)
        .map_err(|error| Error::Recipe(format!("not a block list file: {error}")))?;
    if file.format != BLOCK_LIST_FILE_FORMAT || file.version != BLOCK_LIST_FILE_VERSION {
        return Err(Error::Recipe(
            "this block list file is from a version of OpenMedia that cannot read it".into(),
        ));
    }
    Ok(file)
}

fn union_accounts(
    mut current: Vec<BlockedAccount>,
    incoming: Vec<BlockedAccount>,
) -> Result<Vec<BlockedAccount>> {
    for account in incoming {
        if !current.iter().any(|known| known.key == account.key) {
            current.push(account);
        }
    }
    clean_accounts(current)
}

fn clean_accounts(accounts: Vec<BlockedAccount>) -> Result<Vec<BlockedAccount>> {
    if accounts.len() > MAX_LOCAL_BLOCK_KEYS {
        return Err(Error::Recipe(format!(
            "a block list holds at most {MAX_LOCAL_BLOCK_KEYS} accounts"
        )));
    }
    let mut keys = BTreeSet::new();
    let mut cleaned = Vec::with_capacity(accounts.len());
    for account in accounts {
        let account = clean_account(account)?;
        if !keys.insert(account.key.clone()) {
            return Err(Error::Recipe(
                "account keys must be unique in a list".into(),
            ));
        }
        cleaned.push(account);
    }
    Ok(cleaned)
}

fn clean_account(account: BlockedAccount) -> Result<BlockedAccount> {
    let key = account.key;
    if key.is_empty()
        || key.chars().count() > MAX_BLOCK_KEY_CHARS
        || key.chars().any(char::is_control)
    {
        return Err(Error::Recipe(format!(
            "account keys must be 1-{MAX_BLOCK_KEY_CHARS} printable characters"
        )));
    }
    let label: String = account
        .label
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_BLOCK_LABEL_CHARS)
        .collect();
    let label = label.trim();
    Ok(BlockedAccount {
        label: if label.is_empty() {
            key.clone()
        } else {
            label.to_owned()
        },
        key,
    })
}

/// Where a library file's previous contents are kept when a repaired copy replaces it.
fn backup_path(path: &Path) -> PathBuf {
    path.with_extension("json.bak")
}

pub(crate) fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

/// Moves a file that cannot be read aside under a name no other file has, and returns that name.
pub(crate) fn set_aside(path: &Path) -> std::io::Result<PathBuf> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis());
    let name = file_name(path);
    let mut kept = path.with_file_name(format!("{name}.corrupt-{stamp}"));
    let mut copies = 1;
    while kept.exists() {
        kept = path.with_file_name(format!("{name}.corrupt-{stamp}-{copies}"));
        copies += 1;
    }
    fs::rename(path, &kept)?;
    Ok(kept)
}

/// The library settings a backup carries: each means the same on any device. Every other field of
/// `LibraryData` stays on the device it was set on; `LOCAL_LIBRARY_KEYS` lists them.
const BACKUP_LIBRARY_KEYS: &[&str] = &[
    "version",
    "favorites",
    "folders",
    "theme",
    "cookieNotices",
    "preloadFavorites",
    "systemLinks",
    "systemLinkDisabledSites",
    "bottomMargin",
    "backgroundMediaSites",
    "pictureInPictureSites",
    "desktopSites",
    "backButton",
    "colorPicker",
    "techDetector",
    "referenceOverlay",
    "collectorsButton",
    "bookmarkButton",
    "reloadButton",
    "countDownloads",
    "fanHidden",
    "aiPreview",
    "aiCompactSnapshot",
    "locale",
    "searchEngine",
    "accessibility",
    "videoControls",
    "videoSites",
    "darkMode",
    "pageZooms",
    "darkSites",
    "grayscale",
    "grayscaleSites",
    "referenceSites",
    "autoplay",
    "autoplaySites",
    "hoverPreview",
    "hoverPreviewSites",
    "gpc",
    "gpcSites",
    "bookmarks",
    "bookmarkFolders",
    "bookmark",
    "startPage",
    "commandBarMode",
    "sheetTools",
    "focusModes",
    "siteBottomMargins",
];

/// The fields a backup leaves out: they belong to one profile, one session, the device's own
/// privacy and security choices, or a secret store.
const LOCAL_LIBRARY_KEYS: &[&str] = &[
    "profileId",
    "history",
    "lastUrl",
    "lastBack",
    "onboarded",
    "adBlock",
    "adBlockDisabledSites",
    "assistantRewrite",
    "assistantRewriteDisabledSites",
    "pageTranslateExcludedSites",
    "blockCategories",
    "userFilters",
    "blockPopups",
    "askBeforeHttp",
    "forgetOnExit",
    "forgetKeepSites",
    "autoClearIdleMinutes",
    "autoClearLastInput",
    "autoClearCleared",
    "customSearchEngines",
    "activeCustomSearchEngine",
    "siteOptions",
    "incognitoSiteOptions",
    "incognitoFavorites",
    "incognitoFolders",
    "sitePermissions",
    "httpApprovals",
    "icons",
    "ai",
    "localMuteWords",
    "localBlockLists",
    "snippets",
    "snippetTriggers",
    "snippetTriggerSites",
    "vocabulary",
];

fn backup_library_value(mut value: serde_json::Value) -> serde_json::Value {
    if let Some(fields) = value.as_object_mut() {
        fields.retain(|key, _| BACKUP_LIBRARY_KEYS.contains(&key.as_str()));
        if let Some(favorites) = fields
            .get_mut("favorites")
            .and_then(serde_json::Value::as_array_mut)
        {
            for favorite in favorites {
                if let Some(fields) = favorite.as_object_mut() {
                    fields.remove("storeId");
                }
            }
        }
    }
    value
}

fn merge_backup_library(target: &mut serde_json::Value, source: &serde_json::Value) -> Result<()> {
    let target_fields = target
        .as_object_mut()
        .ok_or_else(|| Error::Import("library settings are invalid".into()))?;
    let source_fields = source
        .as_object()
        .ok_or_else(|| Error::Import("library settings must be an object".into()))?;
    for (key, value) in source_fields {
        if !BACKUP_LIBRARY_KEYS.contains(&key.as_str()) {
            let message = if LOCAL_LIBRARY_KEYS.contains(&key.as_str()) {
                "archive contains profile-specific or protected settings".to_owned()
            } else {
                format!("unknown library setting: {key}")
            };
            return Err(Error::Import(message));
        }
        target_fields.insert(key.clone(), value.clone());
    }
    Ok(())
}

#[cfg(test)]
mod backup_key_tests {
    use super::{BACKUP_LIBRARY_KEYS, LOCAL_LIBRARY_KEYS, default_data};

    const NEVER_WRITTEN: &[&str] = &["bookmark"];

    #[test]
    fn every_library_field_is_classified_exactly_once() {
        let value = serde_json::to_value(default_data()).unwrap();
        let fields = value.as_object().unwrap();
        for key in fields.keys() {
            let portable = BACKUP_LIBRARY_KEYS.contains(&key.as_str());
            let local = LOCAL_LIBRARY_KEYS.contains(&key.as_str());
            assert!(
                portable ^ local,
                "{key} must be listed once, as portable or local"
            );
        }
        for key in BACKUP_LIBRARY_KEYS.iter().chain(LOCAL_LIBRARY_KEYS) {
            assert!(
                fields.contains_key(*key) || NEVER_WRITTEN.contains(key),
                "{key} is not a library field"
            );
        }
        for key in NEVER_WRITTEN {
            assert!(BACKUP_LIBRARY_KEYS.contains(key) ^ LOCAL_LIBRARY_KEYS.contains(key));
        }
    }
}

/// A folder icon saved as an emoji becomes the drawn icon that took its place; any other icon that
/// is not a name is dropped, so the folder shows what is in it. True when any changed.
fn migrate_folder_icons(folders: &mut [Folder]) -> bool {
    let mut changed = false;
    for folder in folders {
        let Some(icon) = folder.icon.as_deref() else {
            continue;
        };
        if is_icon_name(icon) {
            continue;
        }
        let emoji = icon.trim().trim_end_matches('\u{fe0f}');
        folder.icon = EMOJI_ICONS
            .iter()
            .find(|(saved, _)| *saved == emoji)
            .map(|(_, name)| (*name).to_owned());
        changed = true;
    }
    changed
}

/// A landing page the favorite's own site does not own can only come from a hand-edited file:
/// it is dropped, so the favorite opens its address. True when any was.
fn drop_foreign_landings(favorites: &mut [Favorite]) -> bool {
    let mut dropped = false;
    for favorite in favorites {
        let kept = favorite
            .landing
            .as_deref()
            .is_some_and(|landing| landing_on_site(&favorite.url, landing).is_some());
        if favorite.landing.is_some() && !kept {
            favorite.landing = None;
            dropped = true;
        }
    }
    dropped
}

/// A landing page for the favorite at `url`: an address, or a path of the favorite's own origin,
/// that is a web address on the same registrable domain, so a session never leaves its site.
fn landing_on_site(url: &str, landing: &str) -> Option<String> {
    let base = parse_web_url(url).ok()?;
    let landing = if landing.starts_with('/') && !landing.starts_with("//") {
        base.join(landing).ok()?
    } else {
        parse_web_url(landing).ok()?
    };
    let site = |url: &Url| url.host_str().map(site_of_host);
    (site(&base)? == site(&landing)?).then(|| landing.to_string())
}

fn default_favorites() -> Vec<Favorite> {
    DEFAULT_FAVORITES
        .iter()
        .map(|(name, url)| Favorite {
            id: Uuid::new_v4(),
            name: (*name).to_owned(),
            url: (*url).to_owned(),
            icon: None,
            notify: true,
            lock: false,
            landing: None,
            folder: None,
            store_id: None,
            separate_sign_in: false,
        })
        .collect()
}

fn default_data() -> LibraryData {
    LibraryData {
        version: FORMAT_VERSION,
        profile_id: Uuid::new_v4(),
        favorites: default_favorites(),
        pending_store_erase: BTreeSet::new(),
        folders: Vec::new(),
        last_url: None,
        last_back: Vec::new(),
        onboarded: false,
        theme: Theme::System,
        ad_block: true,
        cookie_notices: false,
        block_categories: BTreeSet::new(),
        user_filters: String::new(),
        block_popups: true,
        preload_favorites: true,
        system_links: true,
        system_link_disabled_sites: BTreeSet::new(),
        site_options: OptionChoices::new(),
        incognito_site_options: OptionChoices::new(),
        bottom_margin: 0,
        site_bottom_margins: BTreeMap::new(),
        background_media_sites: BTreeSet::new(),
        picture_in_picture_sites: BTreeSet::new(),
        desktop_sites: BTreeSet::new(),
        ad_block_disabled_sites: BTreeSet::new(),
        assistant_rewrite: true,
        assistant_rewrite_disabled_sites: BTreeSet::new(),
        page_translate_excluded_sites: BTreeSet::new(),
        back_button: false,
        color_picker: false,
        tech_detector: false,
        reference_overlay: false,
        collectors_button: false,
        bookmark_button: false,
        reload_button: false,
        count_downloads: true,
        fan_hidden: BTreeSet::new(),
        ai_preview: true,
        ai_compact_snapshot: false,
        icons: BTreeMap::new(),
        history: Vec::new(),
        ai: AiSettings::default(),
        locale: None,
        search_engine: SearchEngine::Google,
        custom_search_engines: Vec::new(),
        active_custom_search_engine: None,
        accessibility: Accessibility::default(),
        video_controls: VideoControls::default(),
        video_sites: BTreeMap::new(),
        dark_mode: DarkMode::default(),
        page_zooms: BTreeMap::new(),
        dark_sites: BTreeMap::new(),
        grayscale: Grayscale::default(),
        grayscale_sites: BTreeMap::new(),
        reference_sites: BTreeMap::new(),
        autoplay: AutoplayMode::default(),
        autoplay_sites: BTreeMap::new(),
        hover_preview: HoverPreviewMode::default(),
        hover_preview_sites: BTreeMap::new(),
        gpc: GpcMode::default(),
        gpc_sites: BTreeMap::new(),
        bookmarks: Vec::new(),
        bookmark_folders: Vec::new(),
        bookmark: None,
        start_page: StartPage::LastPage,
        command_bar_mode: CommandBarMode::Auto,
        sheet_tools: Some(DEFAULT_SHEET_TOOLS.to_vec()),
        snippets: Vec::new(),
        snippet_triggers: false,
        vocabulary: Vec::new(),
        snippet_trigger_sites: BTreeMap::new(),
        ask_before_http: false,
        http_approvals: BTreeMap::new(),
        local_mute_words: LocalMuteWordSettings::new(),
        local_block_lists: LocalBlockLists::new(),
        focus_modes: Vec::new(),
        incognito_favorites: None,
        incognito_folders: Vec::new(),
        site_permissions: BTreeMap::new(),
        forget_keep_sites: Vec::new(),
        forget_on_exit: false,
        auto_clear_idle_minutes: 0,
        auto_clear_last_input: 0,
        auto_clear_cleared: false,
    }
}

fn folders_from_input(inputs: Vec<Folder>) -> Result<Vec<Folder>> {
    let mut folders: Vec<Folder> = Vec::with_capacity(inputs.len());
    for input in inputs {
        let name = input.name.trim();
        if name.is_empty() || name.chars().count() > MAX_FAVORITE_NAME_CHARS {
            return Err(Error::InvalidFolder);
        }
        let icon = match input.icon.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(icon) if is_icon_name(icon) => Some(icon.to_owned()),
            Some(_) => return Err(Error::InvalidFolder),
        };
        if folders
            .iter()
            .any(|known| known.name.to_lowercase() == name.to_lowercase())
        {
            continue;
        }
        let layout = input.layout.map(crate::tiles::validated).transpose()?;
        folders.push(Folder {
            name: name.to_owned(),
            icon,
            layout,
        });
    }
    Ok(folders)
}

fn favorite_from_input(input: FavoriteInput) -> Result<Favorite> {
    let name = input.name.trim();
    if name.is_empty() || name.chars().count() > MAX_FAVORITE_NAME_CHARS {
        return Err(Error::InvalidFavoriteName);
    }
    let url = parse_web_url(&input.url)?.to_string();
    let landing = match input.landing.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(landing) => Some(landing_on_site(&url, landing).ok_or(Error::InvalidLanding)?),
    };
    let folder = match input.folder.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(folder) if folder.chars().count() > MAX_FAVORITE_NAME_CHARS => {
            return Err(Error::InvalidFavoriteName);
        }
        Some(folder) => Some(folder.to_owned()),
    };
    Ok(Favorite {
        id: Uuid::new_v4(),
        name: name.to_owned(),
        url,
        icon: None,
        notify: input.notify,
        landing,
        folder,
        store_id: None,
        separate_sign_in: false,
        lock: input.lock,
    })
}

pub(crate) fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    // A name of its own per write, so two writers of the same file never share a temp file.
    let unique = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp = path.with_extension(format!("json.{}.{unique}.tmp", std::process::id()));
    let written = (|| {
        let mut file = fs::File::create_new(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temp, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accessibility::{ReadingFont, Tint};
    use crate::ai::ProviderKind;
    use crate::dark_mode::{DarkMethod, DarkSchedule, ScheduleKind, SiteDarkMode};

    #[test]
    fn remembered_http_approval_expires_after_two_weeks() {
        let approved_at = 1_000;
        assert!(http_approval_is_current(
            Some(&approved_at),
            approved_at + HTTP_APPROVAL_TTL_SECS - 1
        ));
        assert!(!http_approval_is_current(
            Some(&approved_at),
            approved_at + HTTP_APPROVAL_TTL_SECS
        ));
        assert!(!http_approval_is_current(
            Some(&approved_at),
            approved_at - 1
        ));
        assert!(!http_approval_is_current(None, approved_at));
    }

    #[test]
    fn http_warning_skips_hosts_without_public_certificate_names() {
        assert!(!data_host_needs_warning(Some("localhost")));
        assert!(!data_host_needs_warning(Some("router")));
        assert!(!data_host_needs_warning(Some("192.168.1.1")));
        assert!(data_host_needs_warning(Some("router.example.test")));
    }

    #[test]
    fn system_links_follow_the_global_switch_and_per_site_choice() {
        let (dir, library) = library();
        assert!(library.system_links_allowed("example.com").unwrap());
        assert_eq!(
            library
                .set_system_link_disabled_site("example.com", true)
                .unwrap(),
            vec!["example.com".to_owned()]
        );
        assert!(!library.system_links_allowed("example.com").unwrap());
        assert!(library.system_links_allowed("example.org").unwrap());
        library.set_system_links(false).unwrap();
        assert!(!library.system_links_allowed("example.org").unwrap());
        drop(library);

        let reloaded = reload(&dir);
        assert!(!reloaded.system_links_allowed("example.org").unwrap());
        assert_eq!(
            reloaded
                .set_system_link_disabled_site("example.com", false)
                .unwrap(),
            Vec::<String>::new()
        );
        reloaded.set_system_links(true).unwrap();
        assert!(reloaded.system_links_allowed("example.com").unwrap());
    }

    fn library() -> (tempfile::TempDir, Library) {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::load(dir.path().join("library.json")).unwrap();
        (dir, library)
    }

    fn reload(dir: &tempfile::TempDir) -> Library {
        Library::load(dir.path().join("library.json")).unwrap()
    }

    #[test]
    fn vocabulary_keeps_one_entry_per_word_and_only_the_page_address() {
        let (dir, library) = library();
        let saved = library
            .save_vocabulary(
                " serendipity ",
                "a lucky find",
                "https://example.com/post?token=abc#top",
            )
            .unwrap();
        assert_eq!(saved.word, "serendipity");
        assert_eq!(saved.source_url, "https://example.com/post");
        assert_eq!(saved.level, 1);
        assert!(saved.due_at <= now_millis());
        assert!(matches!(
            library.save_vocabulary("serendipity", "again", "https://example.com/"),
            Err(Error::InvalidVocabulary(_))
        ));
        let reloaded = reload(&dir);
        assert_eq!(reloaded.vocabulary().unwrap(), vec![saved]);
    }

    #[test]
    fn vocabulary_rejects_non_web_sources_bad_levels_and_unknown_ids() {
        let (_dir, library) = library();
        assert!(matches!(
            library.save_vocabulary("ephemeral", "gone soon", "file:///etc/hosts"),
            Err(Error::InvalidVocabulary(_))
        ));
        let saved = library
            .save_vocabulary("lucid", "clear", "https://example.com/")
            .unwrap();
        assert!(matches!(
            library.review_vocabulary(&saved.id, 0, 0),
            Err(Error::InvalidVocabulary(_))
        ));
        assert!(matches!(
            library.review_vocabulary(&saved.id, 6, 0),
            Err(Error::InvalidVocabulary(_))
        ));
        let reviewed = library.review_vocabulary(&saved.id, 3, 42).unwrap();
        assert_eq!((reviewed.level, reviewed.due_at), (3, 42));
        assert!(matches!(
            library.review_vocabulary("missing", 2, 0),
            Err(Error::UnknownVocabulary)
        ));
        assert!(matches!(
            library.delete_vocabulary("missing"),
            Err(Error::UnknownVocabulary)
        ));
        library.delete_vocabulary(&saved.id).unwrap();
        assert!(library.vocabulary().unwrap().is_empty());
    }

    #[test]
    fn snippets_are_normalised_unique_and_persist_with_trigger_settings() {
        let (dir, library) = library();
        let saved = library
            .save_snippet(Snippet {
                id: String::new(),
                name: " Sign-off ".into(),
                trigger: Some(";sig".into()),
                text: "Thanks,\r\nAna".into(),
            })
            .unwrap();
        assert!(!saved.id.is_empty());
        assert_eq!(saved.name, "Sign-off");
        assert_eq!(saved.text, "Thanks,\nAna");
        assert!(
            library
                .save_snippet(Snippet {
                    id: String::new(),
                    name: "Other".into(),
                    trigger: Some(";sig".into()),
                    text: "Other".into(),
                })
                .is_err()
        );
        library.set_snippet_triggers(true).unwrap();
        library
            .set_snippet_trigger_site("example.com", Some(false))
            .unwrap();
        let reloaded = reload(&dir);
        assert_eq!(reloaded.snippets().unwrap(), vec![saved.clone()]);
        assert!(reloaded.snippet_triggers().unwrap());
        assert!(!reloaded.snippet_trigger_sites().unwrap()["example.com"]);
        reloaded
            .set_snippet_trigger_site("example.com", None)
            .unwrap();
        assert!(reload(&dir).snippet_trigger_sites().unwrap().is_empty());
        reloaded.delete_snippet(&saved.id).unwrap();
        assert!(reload(&dir).snippets().unwrap().is_empty());
    }

    #[test]
    fn local_mute_words_are_bounded_unique_and_profile_persisted() {
        let (dir, library) = library();
        library
            .set_local_mute_words(
                "recipe",
                "rule",
                true,
                vec![" Café noir ".into(), "東京".into()],
            )
            .unwrap();
        let saved = reload(&dir).local_mute_words().unwrap();
        assert_eq!(
            saved["recipe"]["rule"],
            LocalMuteWords {
                enabled: true,
                words: vec!["Café noir".into(), "東京".into()],
            }
        );
        assert!(
            library
                .set_local_mute_words("recipe", "rule", true, vec!["Word".into(), "word".into()])
                .is_err()
        );
        assert!(
            library
                .set_local_mute_words(
                    "recipe",
                    "rule",
                    true,
                    vec!["x".repeat(MAX_LOCAL_MUTE_WORD_CHARS + 1)],
                )
                .is_err()
        );
        assert!(
            library
                .set_local_mute_words(
                    "recipe",
                    "rule",
                    true,
                    vec!["word".into(); MAX_LOCAL_MUTE_WORDS + 1],
                )
                .is_err()
        );
        library
            .set_local_mute_words("recipe", "rule", false, Vec::new())
            .unwrap();
        assert!(reload(&dir).local_mute_words().unwrap().is_empty());
    }

    #[test]
    fn forget_settings_are_profile_persisted_and_validate_sites() {
        let (dir, library) = library();
        library
            .set_forget_keep_sites(vec!["example.com".into(), "www.example.com".into()])
            .unwrap();
        library.set_forget_on_exit(true).unwrap();
        library.clear_history().unwrap();
        let loaded = reload(&dir);
        assert_eq!(loaded.forget_keep_sites().unwrap(), vec!["example.com"]);
        assert!(loaded.forget_on_exit().unwrap());
        assert!(loaded.set_forget_keep_sites(vec!["com".into()]).is_err());
    }

    #[test]
    fn auto_clear_idle_minutes_is_profile_persisted_and_limited() {
        let (dir, library) = library();
        library.set_auto_clear_idle_minutes(30, 1_000).unwrap();
        assert!(library.set_auto_clear_idle_minutes(7, 1_000).is_err());
        assert_eq!(reload(&dir).auto_clear_idle_minutes().unwrap(), 30);
    }

    #[test]
    fn auto_clear_countdown_survives_a_restart() {
        let (dir, library) = library();
        library.set_auto_clear_idle_minutes(30, 1_000).unwrap();
        library.note_auto_clear_input(1_600).unwrap();
        assert_eq!(
            reload(&dir).auto_clear_countdown().unwrap(),
            crate::clear_data::Countdown {
                last_input: 1_600,
                cleared: false,
            }
        );
    }

    #[test]
    fn auto_clear_marks_only_the_quiet_spell_it_cleared() {
        let (dir, library) = library();
        library.set_auto_clear_idle_minutes(30, 1_000).unwrap();
        library.note_auto_clear_input(2_000).unwrap();
        library.mark_auto_clear_cleared(1_000).unwrap();
        assert!(!library.auto_clear_countdown().unwrap().cleared);
        library.mark_auto_clear_cleared(2_000).unwrap();
        assert!(reload(&dir).auto_clear_countdown().unwrap().cleared);
    }

    #[test]
    fn forget_known_sites_include_profile_history() {
        let (_, library) = library();
        library
            .add_history("https://news.example.com/article")
            .unwrap();
        assert_eq!(
            library.forget_known_sites().unwrap(),
            vec!["example.com", "google.com"]
        );
    }

    #[test]
    fn backup_moves_only_portable_library_settings_into_the_selected_profile() {
        let (source_dir, source) = library();
        source
            .set_favorites(vec![input("Example", "https://example.com/")])
            .unwrap();
        source.add_history("https://private.example/path").unwrap();
        source
            .set_local_block_list(
                "recipe",
                "accounts",
                LocalBlockList {
                    blocked: vec![BlockedAccount {
                        key: "/@synthetic_blocked".into(),
                        label: "Synthetic blocked creator".into(),
                    }],
                    allowed: vec![BlockedAccount {
                        key: "/@synthetic_allowed".into(),
                        label: "Synthetic favorite creator".into(),
                    }],
                },
            )
            .unwrap();
        source
            .set_local_mute_words("recipe", "rule", true, vec!["sensitive phrase".to_owned()])
            .unwrap();
        let backup = source.backup_data().unwrap();
        let text = backup.to_string();
        assert!(text.contains("Example"));
        assert!(backup.get("ai").is_none());
        for excluded in [
            "private.example",
            "profileId",
            "siteOptions",
            "sensitive phrase",
            "localMuteWords",
            "localBlockLists",
            "synthetic_blocked",
            "synthetic_allowed",
            "password",
            "cookies",
            "usageLock",
            "purchases",
            "forgetOnExit",
            "askBeforeHttp",
        ] {
            assert!(
                !text.contains(excluded),
                "backup unexpectedly contains {excluded}"
            );
        }

        let (_target_dir, target) = library();
        let profile_id = target.profile_id().unwrap();
        target.restore_backup(&backup).unwrap();
        assert_eq!(target.profile_id().unwrap(), profile_id);
        assert_eq!(target.favorites().unwrap()[0].name, "Example");
        assert!(Library::validate_backup(&serde_json::json!({"siteOptions": {}})).is_err());
        assert!(Library::validate_backup(&serde_json::json!({"forgetOnExit": true})).is_err());
        drop(source_dir);
    }

    fn input(name: &str, url: &str) -> FavoriteInput {
        FavoriteInput {
            id: None,
            name: name.into(),
            url: url.into(),
            notify: true,
            lock: false,
            landing: None,
            folder: None,
            separate_sign_in: false,
        }
    }
    #[test]
    fn favorite_store_is_device_local_and_hidden_from_shell_and_backup() {
        let (dir, library) = library();
        let favorite = library
            .set_favorites(vec![FavoriteInput {
                separate_sign_in: true,
                ..input("Account", "https://example.com/")
            }])
            .unwrap()
            .remove(0);
        let store_id = favorite.store_id.unwrap();

        let stored = reload(&dir).favorites().unwrap().remove(0);
        assert_eq!(stored.store_id, Some(store_id));
        assert_eq!(
            library.resolve_store(favorite.id, Mode::Normal).unwrap(),
            Some(store_id)
        );
        assert_eq!(
            library.resolve_store(Uuid::new_v4(), Mode::Normal).unwrap(),
            None
        );
        assert_eq!(
            library.resolve_store(favorite.id, Mode::Incognito).unwrap(),
            None
        );

        let state = serde_json::to_value(library.state().unwrap()).unwrap();
        assert_eq!(state["favorites"][0]["separateSignIn"], true);
        assert!(state["favorites"][0].get("storeId").is_none());
        let backup = library.backup_data().unwrap();
        assert!(backup["favorites"][0].get("storeId").is_none());
    }

    #[test]
    fn favorite_store_ids_cover_site_and_deletion_cases() {
        let (dir, library) = library();
        let favorites = library
            .set_favorites(vec![
                FavoriteInput {
                    separate_sign_in: true,
                    ..input("A", "https://example.com/")
                },
                FavoriteInput {
                    separate_sign_in: true,
                    ..input("B", "https://sub.example.com/")
                },
                FavoriteInput {
                    separate_sign_in: true,
                    ..input("C", "https://other.test/")
                },
            ])
            .unwrap();
        let site_stores = library
            .favorite_store_ids_for_site(Some("example.com"))
            .unwrap();
        assert_eq!(
            site_stores.into_iter().collect::<BTreeSet<_>>(),
            favorites[..2]
                .iter()
                .filter_map(|favorite| favorite.store_id)
                .collect()
        );
        assert_eq!(library.favorite_store_ids().unwrap().len(), 3);

        let retained = [FavoriteInput {
            id: Some(favorites[1].id),
            name: favorites[1].name.clone(),
            url: favorites[1].url.clone(),
            notify: favorites[1].notify,
            lock: favorites[1].lock,
            landing: favorites[1].landing.clone(),
            folder: favorites[1].folder.clone(),
            separate_sign_in: false,
        }];
        library.set_favorites(retained.to_vec()).unwrap();
        let pending = library.lock().unwrap().pending_store_erase.clone();
        assert_eq!(
            pending,
            favorites
                .iter()
                .filter_map(|favorite| favorite.store_id)
                .collect()
        );
        drop(dir);
    }

    #[test]
    fn a_dropped_store_survives_a_restart_until_it_is_erased() {
        let (dir, library) = library();
        let kept = library
            .set_favorites(vec![
                FavoriteInput {
                    separate_sign_in: true,
                    ..input("Kept", "https://kept.test/")
                },
                FavoriteInput {
                    separate_sign_in: true,
                    ..input("Gone", "https://gone.test/")
                },
            ])
            .unwrap();
        let gone = kept[1].store_id.unwrap();
        let keep = kept[0].store_id.unwrap();
        library
            .set_favorites(vec![FavoriteInput {
                id: Some(kept[0].id),
                separate_sign_in: true,
                ..input("Kept", "https://kept.test/")
            }])
            .unwrap();

        let restarted = reload(&dir);
        let mut erased = Vec::new();
        restarted
            .erase_pending_stores(|_, store| {
                erased.push(store);
                Ok(())
            })
            .unwrap();
        assert_eq!(erased, vec![gone]);
        assert!(!erased.contains(&keep));
        assert!(reload(&dir).lock().unwrap().pending_store_erase.is_empty());
    }

    #[test]
    fn a_failed_erase_stays_pending_and_does_not_stop_the_others() {
        let (_dir, library) = library();
        let saved = library
            .set_favorites(vec![
                FavoriteInput {
                    separate_sign_in: true,
                    ..input("A", "https://a.test/")
                },
                FavoriteInput {
                    separate_sign_in: true,
                    ..input("B", "https://b.test/")
                },
            ])
            .unwrap();
        let stores = saved
            .iter()
            .filter_map(|favorite| favorite.store_id)
            .collect::<Vec<_>>();
        library.set_favorites(Vec::new()).unwrap();

        let mut tried = Vec::new();
        let failing = stores[0];
        let result = library.erase_pending_stores(|_, store| {
            tried.push(store);
            if store == failing {
                Err(Error::Connection("in use".into()))
            } else {
                Ok(())
            }
        });
        assert!(matches!(result, Err(Error::Connection(message)) if message == "in use"));
        assert_eq!(tried.len(), 2);
        assert_eq!(
            library.lock().unwrap().pending_store_erase,
            BTreeSet::from([failing])
        );
    }

    #[test]
    fn a_store_left_pending_in_another_profile_is_erased_once_that_profile_is_adopted() {
        let (dir_a, profile_a) = library();
        let saved = profile_a
            .set_favorites(vec![FavoriteInput {
                separate_sign_in: true,
                ..input("A", "https://a.test/")
            }])
            .unwrap();
        let store = saved[0].store_id.unwrap();
        let owner = profile_a.profile_id().unwrap();
        profile_a.set_favorites(Vec::new()).unwrap();
        let (_dir_b, active) = library();

        active.adopt(reload(&dir_a)).unwrap();
        let mut erased = Vec::new();
        active
            .erase_pending_stores(|profile, store| {
                erased.push((profile, store));
                Ok(())
            })
            .unwrap();

        assert_eq!(erased, vec![(owner, store)]);
        assert!(
            reload(&dir_a)
                .lock()
                .unwrap()
                .pending_store_erase
                .is_empty()
        );
    }

    #[test]
    fn a_profile_deleted_after_a_failed_erase_still_names_the_pending_store() {
        let (dir, library) = library();
        let saved = library
            .set_favorites(vec![
                FavoriteInput {
                    separate_sign_in: true,
                    ..input("Kept", "https://kept.test/")
                },
                FavoriteInput {
                    separate_sign_in: true,
                    ..input("Gone", "https://gone.test/")
                },
            ])
            .unwrap();
        let kept = saved[0].store_id.unwrap();
        let gone = saved[1].store_id.unwrap();
        library
            .set_favorites(vec![FavoriteInput {
                id: Some(saved[0].id),
                separate_sign_in: true,
                ..input("Kept", "https://kept.test/")
            }])
            .unwrap();
        let failed = library.erase_pending_stores(|_, _| Err(Error::Connection("in use".into())));
        assert!(failed.is_err());

        let ids = reload(&dir).favorite_store_ids().unwrap();
        assert_eq!(
            ids.into_iter().collect::<BTreeSet<_>>(),
            BTreeSet::from([kept, gone])
        );
    }

    #[test]
    fn a_rejected_save_drops_no_store() {
        let (_dir, library) = library();
        let saved = library
            .set_favorites(vec![FavoriteInput {
                separate_sign_in: true,
                ..input("A", "https://a.test/")
            }])
            .unwrap();
        let rejected = library.set_favorites(vec![FavoriteInput {
            id: Some(saved[0].id),
            separate_sign_in: true,
            ..input("A", "not a url")
        }]);
        assert!(rejected.is_err());
        assert!(library.lock().unwrap().pending_store_erase.is_empty());
        assert_eq!(library.favorites().unwrap()[0].store_id, saved[0].store_id);
    }

    #[test]
    fn version_five_libraries_load_favorites_without_separate_stores() {
        let (dir, _) = library();
        let path = dir.path().join("library.json");
        let mut legacy = default_data();
        legacy.version = 5;
        let expected = legacy.favorites.clone();
        fs::write(&path, serde_json::to_vec(&legacy).unwrap()).unwrap();

        let loaded = reload(&dir);
        assert_eq!(loaded.favorites().unwrap(), expected);
        assert!(
            loaded
                .favorites()
                .unwrap()
                .iter()
                .all(|favorite| { favorite.store_id.is_none() && !favorite.separate_sign_in })
        );
    }

    fn provider(name: &str) -> ProviderInput {
        ProviderInput {
            id: None,
            name: name.into(),
            kind: ProviderKind::Anthropic,
            base_url: "https://api.anthropic.com".into(),
            model: None,
        }
    }

    fn version_2_favorites() -> Vec<Favorite> {
        VERSION_2_FAVORITES
            .iter()
            .map(|(name, url)| Favorite {
                id: Uuid::new_v4(),
                name: (*name).to_owned(),
                url: (*url).to_owned(),
                icon: None,
                notify: true,
                lock: false,
                landing: None,
                folder: None,
                store_id: None,
                separate_sign_in: false,
            })
            .collect()
    }

    #[test]
    fn upgrading_original_favorites_adds_youtube_without_replacing_their_ids() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        let mut saved = default_data();
        saved.version = 2;
        saved.favorites = version_2_favorites();
        let originals = saved.favorites.clone();
        let profile = saved.profile_id;
        fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();

        let state = Library::load(path.clone()).unwrap().state().unwrap();
        assert_eq!(state.profile_id, profile);
        assert_eq!(&state.favorites[..4], originals);
        assert_eq!(state.favorites[4].url, "https://m.youtube.com/");
        let saved: LibraryData = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(saved.version, FORMAT_VERSION);
    }

    #[test]
    fn upgrading_does_not_change_custom_or_empty_favorites() {
        let original = version_2_favorites();
        let mut reordered = original.clone();
        reordered.swap(0, 1);
        let mut renamed = original.clone();
        renamed[0].name = "Photos".into();
        for favorites in [vec![], original[..3].to_vec(), reordered, renamed] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("library.json");
            let mut saved = default_data();
            saved.version = 2;
            saved.favorites = favorites.clone();
            fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();
            assert_eq!(
                Library::load(path).unwrap().state().unwrap().favorites,
                favorites
            );
        }
    }

    #[test]
    fn removing_youtube_is_respected_on_later_launches() {
        let (dir, library) = library();
        let favorites = library
            .state()
            .unwrap()
            .favorites
            .into_iter()
            .filter(|favorite| favorite.name != "YouTube")
            .map(|favorite| input(&favorite.name, &favorite.url))
            .collect();
        let saved = library.set_favorites(favorites).unwrap();
        assert_eq!(reload(&dir).state().unwrap().favorites, saved);
    }

    #[test]
    fn the_profile_id_is_stable_across_reloads() {
        let (dir, library) = library();
        let first = library.state().unwrap().profile_id;
        assert_eq!(reload(&dir).state().unwrap().profile_id, first);
    }

    #[test]
    fn edited_favorites_and_last_url_survive_a_reload() {
        let (dir, library) = library();
        library
            .set_favorites(vec![input(" YouTube ", "https://m.youtube.com")])
            .unwrap();
        library
            .set_last_url(
                "https://m.youtube.com/feed",
                &["https://m.youtube.com/".to_string()],
            )
            .unwrap();
        let state = reload(&dir).state().unwrap();
        assert_eq!(state.favorites.len(), 1);
        assert_eq!(state.favorites[0].name, "YouTube");
        assert_eq!(
            state.last_url.as_deref(),
            Some("https://m.youtube.com/feed")
        );
        assert_eq!(state.last_back, ["https://m.youtube.com/"]);
    }

    fn with_landing(name: &str, url: &str, landing: &str) -> FavoriteInput {
        FavoriteInput {
            landing: Some(landing.into()),
            ..input(name, url)
        }
    }

    #[test]
    fn a_landing_page_on_the_favorites_own_site_is_kept_across_a_reload() {
        let (dir, library) = library();
        let saved = library
            .set_favorites(vec![
                with_landing("YouTube", "https://m.youtube.com/", "/feed/subscriptions"),
                with_landing(
                    "Docs",
                    "https://example.com/",
                    "https://docs.example.com/start",
                ),
                input("Plain", "https://plain.example/"),
                with_landing("Blank", "https://blank.example/", "  "),
            ])
            .unwrap();
        let landings: Vec<_> = saved.iter().map(|f| f.landing.as_deref()).collect();
        assert_eq!(
            landings,
            [
                Some("https://m.youtube.com/feed/subscriptions"),
                Some("https://docs.example.com/start"),
                None,
                None
            ]
        );
        let again = reload(&dir).state().unwrap().favorites;
        assert_eq!(
            again[0].start_url(),
            "https://m.youtube.com/feed/subscriptions"
        );
        assert_eq!(again[2].start_url(), "https://plain.example/");
    }

    #[test]
    fn a_landing_page_cannot_leave_the_favorites_site() {
        let (_dir, library) = library();
        for landing in [
            "https://evil.example/",
            "//evil.example/",
            "javascript:alert(1)",
            "ftp://m.youtube.com/",
            "/\\evil.example",
            "not a url",
        ] {
            let result = library.set_favorites(vec![with_landing(
                "YouTube",
                "https://m.youtube.com/",
                landing,
            )]);
            assert!(matches!(result, Err(Error::InvalidLanding)), "{landing}");
        }
        assert_eq!(library.favorites().unwrap().len(), 1);
    }

    #[test]
    fn incognito_favorites_follow_the_same_landing_rules() {
        let (_dir, library) = library();
        let saved = library
            .set_incognito_favorites(vec![with_landing("A", "https://a.example/", "/inbox")])
            .unwrap();
        assert_eq!(saved[0].landing.as_deref(), Some("https://a.example/inbox"));
        assert!(
            library
                .set_incognito_favorites(vec![with_landing(
                    "A",
                    "https://a.example/",
                    "https://b.example/"
                )])
                .is_err()
        );
    }

    #[test]
    fn a_file_without_landing_pages_loads_unchanged_and_a_foreign_one_is_dropped() {
        let (dir, library) = library();
        library
            .set_favorites(vec![input("A", "https://a.example/")])
            .unwrap();
        let path = dir.path().join("library.json");
        let mut saved: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert!(saved["favorites"][0].get("landing").is_none());
        let before = fs::read_to_string(&path).unwrap();
        assert_eq!(reload(&dir).favorites().unwrap()[0].landing, None);
        assert_eq!(fs::read_to_string(&path).unwrap(), before);

        saved["favorites"][0]["landing"] = "https://evil.example/".into();
        fs::write(&path, saved.to_string()).unwrap();
        assert_eq!(reload(&dir).favorites().unwrap()[0].landing, None);
        let rewritten = fs::read_to_string(&path).unwrap();
        assert!(!rewritten.contains("evil.example"));
    }

    #[test]
    fn the_first_launch_opens_the_first_favorites_landing_page() {
        let (_dir, library) = library();
        library
            .set_favorites(vec![with_landing("A", "https://a.example/", "/inbox")])
            .unwrap();
        assert_eq!(
            library.start_url().unwrap().as_deref(),
            Some("https://a.example/inbox")
        );
    }

    #[test]
    fn folders_are_validated_and_kept_per_set() {
        let (_dir, library) = library();
        let folder = |name: &str, icon: Option<&str>| Folder {
            name: name.to_owned(),
            icon: icon.map(str::to_owned),
            layout: None,
        };
        let saved = library
            .set_folders(
                Mode::Normal,
                vec![
                    folder(" Work ", Some("briefcase")),
                    folder("work", None),
                    folder("Fun", Some(" ")),
                ],
            )
            .unwrap();
        assert_eq!(
            saved,
            vec![folder("Work", Some("briefcase")), folder("Fun", None)]
        );
        assert_eq!(library.state().unwrap().folders, saved);
        assert!(library.folders(Mode::Incognito).unwrap().is_empty());
        assert!(
            library
                .set_folders(Mode::Normal, vec![folder("", None)])
                .is_err()
        );
        for icon in ["💼", "Briefcase", "two words", "9lives", &"a".repeat(25)] {
            assert!(
                library
                    .set_folders(Mode::Normal, vec![folder("A", Some(icon))])
                    .is_err(),
                "{icon}"
            );
        }
    }

    #[test]
    fn emoji_folder_icons_from_earlier_versions_become_drawn_icons() {
        let (dir, library) = library();
        drop(library);
        let path = dir.path().join("library.json");
        let mut saved: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        saved["folders"] = serde_json::json!([
            { "name": "Work", "icon": "💼" },
            { "name": "Fun", "icon": "❤️" },
            { "name": "Odd", "icon": "🦄" },
            { "name": "Kept", "icon": "music" },
        ]);
        saved["incognitoFolders"] = serde_json::json!([{ "name": "Away", "icon": "✈️" }]);
        fs::write(&path, saved.to_string()).unwrap();

        let library = reload(&dir);
        let icons = |folders: Vec<Folder>| -> Vec<Option<String>> {
            folders.into_iter().map(|folder| folder.icon).collect()
        };
        assert_eq!(
            icons(library.folders(Mode::Normal).unwrap()),
            [Some("briefcase"), Some("heart"), None, Some("music")]
                .map(|icon| icon.map(str::to_owned))
        );
        assert_eq!(
            icons(library.folders(Mode::Incognito).unwrap()),
            [Some("plane".to_owned())]
        );
        assert!(!fs::read_to_string(&path).unwrap().contains('💼'));
    }

    #[test]
    fn an_adopted_library_is_read_and_written_in_its_own_file() {
        let (dir, library) = library();
        let first = library.profile_id().unwrap();
        let other = dir.path().join("other").join("library.json");
        let id = Uuid::new_v4();
        Library::create(&other, id, Some("de".into()), Theme::Dark).unwrap();

        library
            .adopt(Library::load(other.clone()).unwrap())
            .unwrap();
        let state = library.state().unwrap();
        assert_eq!(state.profile_id, id);
        assert!(!state.onboarded);
        assert_eq!(state.locale.as_deref(), Some("de"));
        assert_eq!(state.theme, Theme::Dark);

        library
            .set_favorites(vec![input("A", "https://a.example/")])
            .unwrap();
        assert_eq!(Library::load(other).unwrap().favorites().unwrap().len(), 1);
        let untouched = reload(&dir);
        assert_eq!(untouched.profile_id().unwrap(), first);
        assert_eq!(untouched.favorites().unwrap()[0].name, "Google");
    }

    #[test]
    fn favorites_may_be_emptied() {
        let (_dir, library) = library();
        assert!(library.set_favorites(vec![]).unwrap().is_empty());
    }

    #[test]
    fn a_favorites_folder_is_trimmed_kept_across_a_reload_and_blank_means_loose() {
        let (dir, library) = library();
        let filed = |name: &str, url: &str, folder: &str| FavoriteInput {
            folder: Some(folder.into()),
            ..input(name, url)
        };
        library
            .set_favorites(vec![
                filed("Chat", "https://chat.example/", "  Social "),
                filed("Mail", "https://mail.example/", "   "),
                input("News", "https://news.example/"),
            ])
            .unwrap();
        let folders: Vec<_> = reload(&dir)
            .favorites()
            .unwrap()
            .into_iter()
            .map(|favorite| favorite.folder)
            .collect();
        assert_eq!(folders, vec![Some("Social".to_owned()), None, None]);
    }

    #[test]
    fn a_folder_name_longer_than_a_favorite_name_may_be_is_refused() {
        let (_dir, library) = library();
        let long = "x".repeat(MAX_FAVORITE_NAME_CHARS + 1);
        let refused = library.set_favorites(vec![FavoriteInput {
            folder: Some(long),
            ..input("Chat", "https://chat.example/")
        }]);
        assert!(matches!(refused, Err(Error::InvalidFavoriteName)));
    }

    #[test]
    fn a_favorites_notify_choice_survives_a_reload_and_defaults_on() {
        let (dir, library) = library();
        let quiet = FavoriteInput {
            notify: false,
            ..input("Quiet", "https://quiet.example/")
        };
        library
            .set_favorites(vec![quiet, input("Loud", "https://loud.example/")])
            .unwrap();
        let notify: Vec<_> = reload(&dir)
            .state()
            .unwrap()
            .favorites
            .iter()
            .map(|favorite| favorite.notify)
            .collect();
        assert_eq!(notify, [false, true]);

        let saved_before_the_setting = r#"{"id":"67e55044-10b1-426f-9247-bb680e5fe0c8","name":"Old","url":"https://old.example/"}"#;
        assert!(
            serde_json::from_str::<Favorite>(saved_before_the_setting)
                .unwrap()
                .notify
        );
        let from_an_old_shell: FavoriteInput =
            serde_json::from_str(r#"{"name":"Old","url":"https://old.example/"}"#).unwrap();
        assert!(from_an_old_shell.notify);
    }

    #[test]
    fn the_start_page_is_the_last_page_else_the_first_favorite() {
        let (_dir, library) = library();
        assert_eq!(
            library.start_url().unwrap().as_deref(),
            Some("https://www.google.com/")
        );
        library
            .set_last_url("https://m.youtube.com/feed", &[])
            .unwrap();
        assert_eq!(
            library.start_url().unwrap().as_deref(),
            Some("https://m.youtube.com/feed")
        );
        library.set_favorites(vec![]).unwrap();
        library.clear_history().unwrap();
        assert_eq!(library.start_url().unwrap(), None);
    }

    #[test]
    fn the_search_home_start_page_opens_the_picked_engine_whatever_the_last_page() {
        let (dir, library) = library();
        library
            .set_last_url("https://m.youtube.com/feed", &[])
            .unwrap();
        library.set_search_engine(SearchEngine::Google).unwrap();
        library.set_start_page(StartPage::SearchHome).unwrap();
        assert_eq!(
            library.start_url().unwrap().as_deref(),
            Some("https://www.google.com/")
        );
        library.set_favorites(vec![]).unwrap();
        library.clear_history().unwrap();
        let reloaded = reload(&dir);
        assert_eq!(reloaded.state().unwrap().start_page, StartPage::SearchHome);
        assert_eq!(
            reloaded.start_url().unwrap().as_deref(),
            Some("https://www.google.com/")
        );
        library.set_start_page(StartPage::LastPage).unwrap();
        assert_eq!(library.start_url().unwrap(), None);
    }

    #[test]
    fn every_search_home_is_a_web_address() {
        for engine in [
            SearchEngine::DuckDuckGo,
            SearchEngine::Google,
            SearchEngine::Bing,
            SearchEngine::Brave,
            SearchEngine::Ecosia,
            SearchEngine::Startpage,
            SearchEngine::Yahoo,
        ] {
            assert!(parse_web_url(engine.home_url()).is_ok(), "{engine:?}");
        }
    }

    #[test]
    fn a_library_saved_before_the_start_page_opens_the_last_page() {
        let mut saved = serde_json::to_value(default_data()).unwrap();
        saved.as_object_mut().unwrap().remove("startPage");
        let data: LibraryData = serde_json::from_value(saved).unwrap();
        assert_eq!(data.start_page, StartPage::LastPage);
    }

    #[test]
    fn the_command_bar_opens_in_auto_and_the_choice_persists() {
        let (dir, library) = library();
        assert_eq!(
            library.state().unwrap().command_bar_mode,
            CommandBarMode::Auto
        );
        library
            .set_command_bar_mode(CommandBarMode::Search)
            .unwrap();
        assert_eq!(
            reload(&dir).state().unwrap().command_bar_mode,
            CommandBarMode::Search
        );
    }

    #[test]
    fn a_library_saved_before_the_command_bar_mode_opens_in_auto() {
        let mut saved = serde_json::to_value(default_data()).unwrap();
        saved.as_object_mut().unwrap().remove("commandBarMode");
        let data: LibraryData = serde_json::from_value(saved).unwrap();
        assert_eq!(data.command_bar_mode, CommandBarMode::Auto);
    }

    #[test]
    fn the_sheet_shows_find_and_share_until_the_user_chooses_and_the_choice_persists() {
        let (dir, library) = library();
        assert_eq!(
            library.state().unwrap().sheet_tools,
            Some(vec![SheetTool::Find, SheetTool::Share])
        );
        library.set_sheet_tools(vec![SheetTool::Audit]).unwrap();
        assert_eq!(
            reload(&dir).state().unwrap().sheet_tools,
            Some(vec![SheetTool::Audit])
        );
    }

    #[test]
    fn every_tool_the_sheet_offers_can_be_chosen() {
        let (dir, library) = library();
        let every_tool = [
            "find",
            "pickElement",
            "audit",
            "reader",
            "saveOffline",
            "savedPages",
            "snippets",
            "qrCode",
            "rewrite",
            "pageTranslate",
            "share",
            "saveImage",
            "saveMedia",
            "saveFullPage",
            "myDetails",
            "fill",
            "desktop",
            "clearData",
        ];
        let tools: Vec<SheetTool> = serde_json::from_value(serde_json::json!(every_tool)).unwrap();
        library.set_sheet_tools(tools.clone()).unwrap();
        assert_eq!(reload(&dir).state().unwrap().sheet_tools, Some(tools));
    }

    #[test]
    fn a_library_saved_before_sheet_tools_has_no_choice_yet() {
        let mut saved = serde_json::to_value(default_data()).unwrap();
        saved.as_object_mut().unwrap().remove("sheetTools");
        let data: LibraryData = serde_json::from_value(saved).unwrap();
        assert_eq!(data.sheet_tools, None);
    }

    #[test]
    fn a_damaged_last_page_falls_back_to_the_first_favorite() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        let mut saved = default_data();
        saved.last_url = Some("javascript:alert(1)".into());
        fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();
        assert_eq!(
            Library::load(path).unwrap().start_url().unwrap().as_deref(),
            Some("https://www.google.com/")
        );
    }

    #[test]
    fn a_new_library_has_only_the_default_search_engine_as_a_favorite() {
        let (_dir, library) = library();
        let favorites = library.state().unwrap().favorites;
        assert_eq!(favorites.len(), 1);
        assert_eq!(favorites[0].name, "Google");
        assert_eq!(favorites[0].url, "https://www.google.com/");
    }

    #[test]
    fn loading_a_current_library_does_not_rewrite_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        let text = serde_json::to_string(&default_data()).unwrap();
        fs::write(&path, &text).unwrap();
        Library::load(path.clone()).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
    }

    #[test]
    fn favorite_urls_must_be_web_urls_and_nothing_is_saved_on_error() {
        let (_dir, library) = library();
        let before = library.state().unwrap().favorites;
        for url in ["javascript:alert(1)", "file:///etc/passwd", "nope"] {
            assert!(
                library.set_favorites(vec![input("x", url)]).is_err(),
                "{url}"
            );
        }
        assert_eq!(library.state().unwrap().favorites, before);
    }

    #[test]
    fn favorite_names_are_trimmed_and_bounded() {
        let (_dir, library) = library();
        let bad = ["   ", &"x".repeat(21)];
        for name in bad {
            assert!(matches!(
                library.set_favorites(vec![input(name, "https://a.com")]),
                Err(Error::InvalidFavoriteName)
            ));
        }
    }

    #[test]
    fn favorites_have_no_count_limit_and_keep_their_order() {
        let (dir, library) = library();
        let many: Vec<_> = (0..40)
            .map(|i| input(&format!("s{i}"), &format!("https://a{i}.com")))
            .collect();
        assert_eq!(library.set_favorites(many).unwrap().len(), 40);
        let saved = reload(&dir).state().unwrap().favorites;
        assert_eq!(saved.len(), 40);
        assert_eq!(saved[39].name, "s39");
    }

    #[test]
    fn last_url_rejects_non_web_urls() {
        let (_dir, library) = library();
        assert!(library.set_last_url("javascript:1", &[]).is_err());
        assert_eq!(library.state().unwrap().last_url, None);
    }

    #[test]
    fn unreadable_library_files_are_set_aside_and_defaults_take_their_place() {
        let old = r#"{"version":1,"profileId":"6f1a1c1e-0000-4000-8000-00000000000a","favorites":[],"lastUrl":null}"#;
        let mut future = serde_json::to_value(default_data()).unwrap();
        future["version"] = serde_json::json!(FORMAT_VERSION + 1);
        let future = future.to_string();
        for text in ["{not json", old, future.as_str()] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("library.json");
            fs::write(&path, text).unwrap();
            let id = Uuid::new_v4();
            let (library, recovery) = Library::open(path.clone(), id).unwrap();
            let [Recovery::Reset { file, kept }] = recovery.as_slice() else {
                panic!("expected one reset, got {recovery:?}");
            };
            assert_eq!(file, "library.json");
            assert!(kept.starts_with("library.json.corrupt-"));
            assert_eq!(fs::read_to_string(dir.path().join(kept)).unwrap(), text);
            assert_eq!(library.profile_id().unwrap(), id);
            assert!(fs::read_to_string(&path).unwrap().contains(&id.to_string()));
        }
    }

    #[test]
    fn a_favorite_with_an_odd_id_is_repaired_and_an_unreadable_one_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        let (_keep, library) = library();
        let mut file: serde_json::Value =
            serde_json::from_slice(&fs::read(library.path.lock().unwrap().as_path()).unwrap())
                .unwrap();
        file["preloadFavorites"] = true.into();
        file["favorites"] = serde_json::json!([
            {"id": "f1", "name": "ex", "url": "https://example.com/", "notify": false},
            {"id": 7, "name": "num", "url": "https://example.org/"},
            {"id": "11111111-1111-4111-8111-111111111111", "name": "ok", "url": "https://example.net/"},
            {"id": "f2", "url": "https://example.edu/"}
        ]);
        fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();

        let (opened, recovery) = Library::open(path.clone(), Uuid::new_v4()).unwrap();
        assert_eq!(
            recovery,
            [Recovery::FavoritesDropped {
                count: 1,
                backup: "library.json.bak".into(),
            }]
        );
        let favorites = opened.state().unwrap().favorites;
        let names: Vec<_> = favorites.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["ex", "num", "ok"]);
        assert!(!favorites[0].notify);
        assert_eq!(
            favorites[2].id.to_string(),
            "11111111-1111-4111-8111-111111111111"
        );

        let saved = fs::read_to_string(&path).unwrap();
        assert!(!saved.contains("\"f1\"") && !saved.contains("\"f2\""));
        let backup = fs::read_to_string(dir.path().join("library.json.bak")).unwrap();
        assert!(backup.contains("\"f2\""));
        let again = Library::load(path).unwrap().state().unwrap().favorites;
        assert_eq!(
            again.iter().map(|f| f.id).collect::<Vec<_>>(),
            favorites.iter().map(|f| f.id).collect::<Vec<_>>()
        );
    }

    #[test]
    fn the_onboarding_flag_can_be_set_and_reset() {
        let (dir, library) = library();
        assert!(!library.state().unwrap().onboarded);
        library.set_onboarded(true).unwrap();
        assert!(reload(&dir).state().unwrap().onboarded);
        library.set_onboarded(false).unwrap();
        assert!(!reload(&dir).state().unwrap().onboarded);
    }

    #[test]
    fn the_theme_persists_and_defaults_to_system() {
        let (dir, library) = library();
        assert_eq!(library.state().unwrap().theme, Theme::System);
        library.set_theme(Theme::Dark).unwrap();
        assert_eq!(reload(&dir).state().unwrap().theme, Theme::Dark);
    }

    #[test]
    fn the_language_persists_and_defaults_to_the_device_language() {
        let (dir, library) = library();
        assert_eq!(library.state().unwrap().locale, None);
        library.set_locale(Some("si".to_owned())).unwrap();
        assert_eq!(reload(&dir).state().unwrap().locale.as_deref(), Some("si"));
        library.set_locale(None).unwrap();
        assert_eq!(reload(&dir).state().unwrap().locale, None);
    }

    fn urls(bookmarks: &Bookmarks) -> Vec<&str> {
        bookmarks.items.iter().map(|b| b.url.as_str()).collect()
    }

    #[test]
    fn bookmarks_start_empty_keep_the_exact_page_newest_first_and_survive_a_reload() {
        let (dir, library) = library();
        assert_eq!(library.state().unwrap().bookmarks, Bookmarks::default());
        library
            .add_bookmark("https://www.example.com/a/page?x=1", "  A page  ", None)
            .unwrap();
        let saved = library
            .add_bookmark("https://b.example/", "B", None)
            .unwrap();
        assert_eq!(
            saved.items,
            vec![
                Bookmark {
                    url: "https://b.example/".into(),
                    title: "B".into(),
                    folder: None,
                },
                Bookmark {
                    url: "https://www.example.com/a/page?x=1".into(),
                    title: "A page".into(),
                    folder: None,
                },
            ]
        );
        assert_eq!(reload(&dir).state().unwrap().bookmarks, saved);
        let left = library.remove_bookmark("https://b.example/").unwrap();
        assert_eq!(urls(&left), vec!["https://www.example.com/a/page?x=1"]);
        assert_eq!(reload(&dir).state().unwrap().bookmarks, left);
    }

    #[test]
    fn saving_a_saved_page_again_keeps_its_place_and_folder_and_takes_the_new_title() {
        let (_dir, library) = library();
        library.add_bookmark_folder("Read later").unwrap();
        library
            .add_bookmark("https://a.example/", "Old", Some("read later"))
            .unwrap();
        library
            .add_bookmark("https://b.example/", "B", None)
            .unwrap();
        let again = library
            .add_bookmark("https://a.example/", "New", None)
            .unwrap();
        assert_eq!(
            urls(&again),
            vec!["https://b.example/", "https://a.example/"]
        );
        assert_eq!(again.items[1].title, "New");
        assert_eq!(again.items[1].folder.as_deref(), Some("Read later"));
    }

    #[test]
    fn a_bookmark_must_be_a_web_page() {
        let (_dir, library) = library();
        assert!(
            library
                .add_bookmark("javascript:alert(1)", "x", None)
                .is_err()
        );
        assert!(
            library
                .add_bookmark("file:///etc/passwd", "x", None)
                .is_err()
        );
        assert_eq!(library.bookmarks().unwrap(), Bookmarks::default());
    }

    #[test]
    fn a_bookmark_title_is_cleaned_cut_and_never_empty() {
        let (_dir, library) = library();
        let untitled = library
            .add_bookmark("https://www.example.com/", " \n\t ", None)
            .unwrap();
        assert_eq!(untitled.items[0].title, "example.com");
        let long = library
            .add_bookmark("https://a.example/", &"é".repeat(200), None)
            .unwrap();
        assert_eq!(
            long.items[0].title.chars().count(),
            MAX_BOOKMARK_TITLE_CHARS
        );
        let controls = library
            .add_bookmark("https://a.example/", "a\u{0}b\u{7}c", None)
            .unwrap();
        assert_eq!(controls.items[0].title, "abc");
    }

    #[test]
    fn bookmark_folders_are_trimmed_kept_empty_and_unique_ignoring_case() {
        let (dir, library) = library();
        library.add_bookmark_folder("  Recipes ").unwrap();
        library.add_bookmark_folder("recipes").unwrap();
        let saved = library.add_bookmark_folder("Travel").unwrap();
        assert_eq!(saved.folders, vec!["Recipes", "Travel"]);
        assert_eq!(reload(&dir).bookmarks().unwrap().folders, saved.folders);
        assert!(library.add_bookmark_folder("   ").is_err());
        assert!(library.add_bookmark_folder(&"x".repeat(21)).is_err());
        assert!(library.add_bookmark_folder("a\u{7}b").is_err());
    }

    #[test]
    fn a_bookmark_goes_only_into_a_folder_that_exists_and_can_be_moved_out_again() {
        let (_dir, library) = library();
        library.add_bookmark_folder("Work").unwrap();
        assert!(
            library
                .add_bookmark("https://a.example/", "A", Some("Nowhere"))
                .is_err()
        );
        assert!(library.bookmarks().unwrap().items.is_empty());
        library
            .add_bookmark("https://a.example/", "A", None)
            .unwrap();
        let filed = library
            .move_bookmark("https://a.example/", Some(" work "))
            .unwrap();
        assert_eq!(filed.items[0].folder.as_deref(), Some("Work"));
        assert!(
            library
                .move_bookmark("https://a.example/", Some("Nowhere"))
                .is_err()
        );
        let loose = library.move_bookmark("https://a.example/", None).unwrap();
        assert_eq!(loose.items[0].folder, None);
    }

    #[test]
    fn renaming_a_folder_moves_its_bookmarks_and_refuses_a_taken_name() {
        let (_dir, library) = library();
        library.add_bookmark_folder("Work").unwrap();
        library.add_bookmark_folder("Fun").unwrap();
        library
            .add_bookmark("https://a.example/", "A", Some("Work"))
            .unwrap();
        library
            .add_bookmark("https://b.example/", "B", Some("Fun"))
            .unwrap();
        assert!(library.rename_bookmark_folder("Work", "fun").is_err());
        assert!(library.rename_bookmark_folder("Nowhere", "X").is_err());
        let renamed = library.rename_bookmark_folder("work", "Office").unwrap();
        assert_eq!(renamed.folders, vec!["Office", "Fun"]);
        let folder_of = |url: &str| {
            renamed
                .items
                .iter()
                .find(|b| b.url == url)
                .and_then(|b| b.folder.clone())
        };
        assert_eq!(folder_of("https://a.example/").as_deref(), Some("Office"));
        assert_eq!(folder_of("https://b.example/").as_deref(), Some("Fun"));
        let recased = library.rename_bookmark_folder("Office", "OFFICE").unwrap();
        assert_eq!(recased.folders, vec!["OFFICE", "Fun"]);
    }

    #[test]
    fn deleting_a_folder_keeps_its_bookmarks_loose() {
        let (dir, library) = library();
        library.add_bookmark_folder("Work").unwrap();
        library
            .add_bookmark("https://a.example/", "A", Some("Work"))
            .unwrap();
        let left = library.remove_bookmark_folder("WORK").unwrap();
        assert!(left.folders.is_empty());
        assert_eq!(urls(&left), vec!["https://a.example/"]);
        assert_eq!(left.items[0].folder, None);
        assert_eq!(reload(&dir).bookmarks().unwrap(), left);
    }

    #[test]
    fn the_single_bookmark_an_earlier_version_kept_becomes_the_first_bookmark() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        let mut saved = serde_json::to_value(default_data()).unwrap();
        saved["bookmark"] =
            serde_json::json!({ "url": "https://old.example/page", "title": "Old" });
        fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();
        let library = Library::load(path.clone()).unwrap();
        assert_eq!(
            library.state().unwrap().bookmarks.items,
            vec![Bookmark {
                url: "https://old.example/page".into(),
                title: "Old".into(),
                folder: None,
            }]
        );
        let rewritten: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
        assert!(rewritten.get("bookmark").is_none());
        assert_eq!(rewritten["bookmarks"].as_array().map(Vec::len), Some(1));
    }

    #[test]
    fn the_bookmark_button_is_off_until_switched_on() {
        let (dir, library) = library();
        assert!(!library.state().unwrap().bookmark_button);
        library.set_bookmark_button(true).unwrap();
        assert!(reload(&dir).state().unwrap().bookmark_button);
    }

    #[test]
    fn clearing_history_keeps_the_bookmarks_and_their_icons() {
        let (_dir, library) = library();
        library
            .add_bookmark("https://kept.example/page", "Kept", None)
            .unwrap();
        library
            .set_icon("kept.example", "data:image/png;base64,AAAA")
            .unwrap();
        library.clear_history().unwrap();
        assert_eq!(library.bookmarks().unwrap().items.len(), 1);
        assert!(library.icons().unwrap().contains_key("kept.example"));
    }

    #[test]
    fn a_damaged_bookmark_or_folder_is_not_handed_to_the_shell() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        let mut saved = default_data();
        saved.bookmarks = vec![
            Bookmark {
                url: "javascript:alert(1)".into(),
                title: "x".into(),
                folder: None,
            },
            Bookmark {
                url: "https://a.example/".into(),
                title: "A".into(),
                folder: Some("Gone".into()),
            },
        ];
        fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();
        let shown = Library::load(path).unwrap().state().unwrap().bookmarks;
        assert_eq!(urls(&shown), vec!["https://a.example/"]);
        assert_eq!(shown.items[0].folder, None);
    }

    #[test]
    fn the_search_engine_defaults_to_google_and_the_choice_persists() {
        let (dir, library) = library();
        assert_eq!(library.state().unwrap().search_engine, SearchEngine::Google);
        library.set_search_engine(SearchEngine::Brave).unwrap();
        assert_eq!(
            reload(&dir).state().unwrap().search_engine,
            SearchEngine::Brave
        );
    }

    #[test]
    fn accessibility_is_off_by_default_and_the_choices_persist() {
        let (dir, library) = library();
        assert_eq!(
            library.state().unwrap().accessibility,
            Accessibility::default()
        );
        let chosen = Accessibility {
            epilepsy_protection: true,
            font: ReadingFont::OpenDyslexic,
            spacing: true,
            tint: Tint::Mint,
        };
        library.set_accessibility(chosen).unwrap();
        assert_eq!(library.accessibility().unwrap(), chosen);
        assert_eq!(reload(&dir).state().unwrap().accessibility, chosen);
    }

    #[test]
    fn a_library_saved_before_accessibility_existed_loads_with_it_off() {
        let (dir, library) = library();
        library
            .set_accessibility(Accessibility {
                spacing: true,
                ..Accessibility::default()
            })
            .unwrap();
        let path = dir.path().join("library.json");
        let mut saved: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert!(
            saved
                .as_object_mut()
                .unwrap()
                .remove("accessibility")
                .is_some()
        );
        fs::write(&path, saved.to_string()).unwrap();
        drop(library);
        assert_eq!(
            reload(&dir).state().unwrap().accessibility,
            Accessibility::default()
        );
    }

    #[test]
    fn the_video_panel_is_off_by_default_and_the_choices_persist() {
        let (dir, library) = library();
        assert_eq!(
            library.state().unwrap().video_controls,
            VideoControls::default()
        );
        assert!(!library.state().unwrap().video_controls.panel);
        let chosen = VideoControls {
            panel: true,
            height: 40,
            skip: 15,
            auto_advance: true,
            ..VideoControls::default()
        };
        library.set_video_controls(chosen.clone()).unwrap();
        assert_eq!(library.video_controls().unwrap(), chosen);
        assert_eq!(reload(&dir).state().unwrap().video_controls, chosen);
        assert!(
            library
                .set_video_controls(VideoControls {
                    height: 201,
                    ..VideoControls::default()
                })
                .is_err()
        );
    }

    #[test]
    fn a_library_saved_before_video_controls_existed_loads_with_the_defaults() {
        let (dir, library) = library();
        library
            .set_video_controls(VideoControls {
                panel: true,
                ..VideoControls::default()
            })
            .unwrap();
        let path = dir.path().join("library.json");
        let mut saved: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert!(
            saved
                .as_object_mut()
                .unwrap()
                .remove("videoControls")
                .is_some()
        );
        fs::write(&path, saved.to_string()).unwrap();
        drop(library);
        assert_eq!(
            reload(&dir).state().unwrap().video_controls,
            VideoControls::default()
        );
    }

    #[test]
    fn a_site_keeps_its_own_video_choice_until_it_has_none() {
        let (dir, library) = library();
        assert!(library.state().unwrap().video_sites.is_empty());
        let own = SiteVideo {
            panel: Some(false),
            height: Some(48),
            skip: Some(30),
            full_videos: Some(true),
            drag_to_mini: Some(false),
            remember: Some(true),
            loop_off: Some(true),
            auto_advance: Some(false),
            boost: None,
            audio_only: None,
            glow: None,
            max_quality: None,
            subtitles: None,
            subtitle_language: None,
        };
        library.set_site_video("YouTube.com", own.clone()).unwrap();
        assert_eq!(reload(&dir).video_sites().unwrap()["youtube.com"], own);
        assert!(
            library
                .set_site_video(
                    "youtube.com",
                    SiteVideo {
                        height: Some(201),
                        ..SiteVideo::default()
                    }
                )
                .is_err()
        );
        let only_new = SiteVideo {
            auto_advance: Some(true),
            ..SiteVideo::default()
        };
        library
            .set_site_video("vimeo.com", only_new.clone())
            .unwrap();
        assert_eq!(reload(&dir).video_sites().unwrap()["vimeo.com"], only_new);
        assert!(library.set_site_video("https://a.example/", own).is_err());
        library
            .set_site_video("youtube.com", SiteVideo::default())
            .unwrap();
        library
            .set_site_video("vimeo.com", SiteVideo::default())
            .unwrap();
        assert!(reload(&dir).video_sites().unwrap().is_empty());
    }

    #[test]
    fn pro_only_switches_read_as_off_without_pro_and_ad_blocking_stays_free() {
        let (_dir, library) = library();
        library.set_ad_block(true).unwrap();
        library.set_color_picker(true).unwrap();
        library.set_tech_detector(true).unwrap();
        library
            .set_dark_mode(DarkMode {
                enabled: true,
                ..DarkMode::default()
            })
            .unwrap();

        let free = library.state().unwrap().in_effect(false);
        assert!(!free.color_picker && !free.tech_detector);
        assert!(!free.dark_mode.enabled);
        assert!(free.ad_block, "ad blocking stays on without Pro");

        let pro = library.state().unwrap().in_effect(true);
        assert!(pro.color_picker && pro.tech_detector);
        assert!(pro.dark_mode.enabled);
        assert!(library.ad_block_enabled().unwrap(), "saved value is kept");
    }

    #[test]
    fn dark_mode_is_off_by_default_and_the_choices_persist() {
        let (dir, library) = library();
        assert_eq!(library.state().unwrap().dark_mode, DarkMode::default());
        assert!(!library.dark_mode().unwrap().enabled);
        let chosen = DarkMode {
            enabled: true,
            brightness: 80,
            background: "#101010".into(),
            ..DarkMode::default()
        };
        library.set_dark_mode(chosen.clone()).unwrap();
        assert_eq!(library.dark_mode().unwrap(), chosen);
        assert_eq!(reload(&dir).state().unwrap().dark_mode, chosen);
        let upper = DarkMode {
            text: "#FFFFFF".into(),
            ..chosen.clone()
        };
        library.set_dark_mode(upper).unwrap();
        assert_eq!(library.dark_mode().unwrap().text, "#ffffff");
        let bad = DarkMode {
            contrast: 200,
            ..chosen.clone()
        };
        assert!(library.set_dark_mode(bad).is_err());
        assert_eq!(library.dark_mode().unwrap().text, "#ffffff");
    }

    #[test]
    fn a_library_saved_before_dark_mode_existed_loads_with_the_defaults() {
        let (dir, library) = library();
        library
            .set_dark_mode(DarkMode {
                enabled: true,
                ..DarkMode::default()
            })
            .unwrap();
        library
            .set_site_dark(
                "a.example",
                SiteDark {
                    mode: Some(SiteDarkMode::On),
                    ..SiteDark::default()
                },
            )
            .unwrap();
        let path = dir.path().join("library.json");
        let mut saved: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        let object = saved.as_object_mut().unwrap();
        assert!(object.remove("darkMode").is_some());
        assert!(object.remove("darkSites").is_some());
        fs::write(&path, saved.to_string()).unwrap();
        drop(library);
        let reloaded = reload(&dir);
        assert_eq!(reloaded.state().unwrap().dark_mode, DarkMode::default());
        assert!(reloaded.dark_sites().unwrap().is_empty());
    }

    #[test]
    fn a_site_keeps_its_own_dark_choice_until_it_has_none() {
        let (dir, library) = library();
        assert!(library.state().unwrap().dark_sites.is_empty());
        let own = SiteDark {
            mode: Some(SiteDarkMode::Off),
            method: Some(DarkMethod::Static),
            brightness: Some(90),
            text: Some("#ABCDEF".into()),
            schedule: Some(DarkSchedule {
                kind: ScheduleKind::Time,
                from: "20:00".into(),
                to: "06:00".into(),
            }),
            text_stroke: Some(2),
            images: Some(false),
            ..SiteDark::default()
        };
        library.set_site_dark("YouTube.com", own.clone()).unwrap();
        let stored = reload(&dir).dark_sites().unwrap()["youtube.com"].clone();
        assert_eq!(stored.text.as_deref(), Some("#abcdef"));
        assert_eq!(stored, own.clone().normalized());
        assert!(
            library
                .set_site_dark("https://a.example/", own.clone())
                .is_err()
        );
        for bad in [
            SiteDark {
                brightness: Some(151),
                ..SiteDark::default()
            },
            SiteDark {
                background: Some("red".into()),
                ..SiteDark::default()
            },
            SiteDark {
                schedule: Some(DarkSchedule {
                    from: "25:00".into(),
                    ..DarkSchedule::default()
                }),
                ..SiteDark::default()
            },
        ] {
            assert!(library.set_site_dark("youtube.com", bad).is_err());
        }
        assert_eq!(reload(&dir).dark_sites().unwrap()["youtube.com"], stored);
        library
            .set_site_dark("youtube.com", SiteDark::default())
            .unwrap();
        assert!(reload(&dir).dark_sites().unwrap().is_empty());
    }
    #[test]
    fn a_usage_reminder_turns_sites_grey_without_overriding_the_readers_choice() {
        let (dir, library) = library();
        library
            .set_usage_grayscale(&["youtube.com".into(), "reddit.com".into()])
            .unwrap();
        let sites = library.grayscale_script_sites().unwrap();
        assert_eq!(sites["youtube.com"], SiteDarkMode::On);
        assert_eq!(sites["reddit.com"], SiteDarkMode::On);
        assert!(library.grayscale_sites().unwrap().is_empty());

        library
            .set_site_grayscale("youtube.com", Some(SiteDarkMode::Off))
            .unwrap();
        assert_eq!(
            library.grayscale_script_sites().unwrap()["youtube.com"],
            SiteDarkMode::Off
        );

        library.set_usage_grayscale(&[]).unwrap();
        assert_eq!(library.grayscale_script_sites().unwrap().len(), 1);
        assert!(library.set_usage_grayscale(&["not a site".into()]).is_err());
        assert!(reload(&dir).grayscale_script_sites().unwrap().len() == 1);
    }

    #[test]
    fn grayscale_is_off_until_chosen_and_site_choices_survive_reload() {
        let (dir, library) = library();
        assert!(!library.grayscale().unwrap().enabled);
        assert!(library.grayscale_sites().unwrap().is_empty());
        let chosen = Grayscale {
            enabled: true,
            schedule: DarkSchedule {
                kind: ScheduleKind::Time,
                from: "22:00".into(),
                to: "06:00".into(),
            },
        };
        library.set_grayscale(chosen.clone()).unwrap();
        assert_eq!(reload(&dir).grayscale().unwrap(), chosen);
        let bad = Grayscale {
            schedule: DarkSchedule {
                from: "9pm".into(),
                ..chosen.schedule.clone()
            },
            ..chosen.clone()
        };
        assert!(library.set_grayscale(bad).is_err());
        assert_eq!(library.grayscale().unwrap(), chosen);
        library
            .set_site_grayscale("YouTube.com", Some(SiteDarkMode::On))
            .unwrap();
        assert_eq!(
            reload(&dir).grayscale_sites().unwrap()["youtube.com"],
            SiteDarkMode::On
        );
        assert!(
            library
                .set_site_grayscale("https://a.example/", Some(SiteDarkMode::Off))
                .is_err()
        );
        library.set_site_grayscale("youtube.com", None).unwrap();
        assert!(reload(&dir).grayscale_sites().unwrap().is_empty());
    }

    #[test]
    fn hover_preview_is_off_until_changed_and_site_choices_survive_reload() {
        let (dir, library) = library();
        assert_eq!(library.hover_preview().unwrap(), HoverPreviewMode::Off);
        assert!(library.hover_preview_sites().unwrap().is_empty());
        library.set_hover_preview(HoverPreviewMode::Hover).unwrap();
        assert_eq!(
            reload(&dir).hover_preview().unwrap(),
            HoverPreviewMode::Hover
        );
        library
            .set_site_hover_preview("Example.com", Some(HoverPreviewMode::Key))
            .unwrap();
        assert_eq!(
            reload(&dir).hover_preview_sites().unwrap()["example.com"],
            HoverPreviewMode::Key
        );
        assert!(
            library
                .set_site_hover_preview("https://a.example/", Some(HoverPreviewMode::Off))
                .is_err()
        );
        library.set_site_hover_preview("example.com", None).unwrap();
        assert!(reload(&dir).hover_preview_sites().unwrap().is_empty());
    }

    #[test]
    fn autoplay_is_allow_until_changed_and_site_choices_survive_reload() {
        let (dir, library) = library();
        assert_eq!(library.autoplay().unwrap(), AutoplayMode::Allow);
        assert!(library.autoplay_sites().unwrap().is_empty());
        library.set_autoplay(AutoplayMode::Ask).unwrap();
        assert_eq!(reload(&dir).autoplay().unwrap(), AutoplayMode::Ask);
        library
            .set_site_autoplay("YouTube.com", Some(AutoplayMode::Allow))
            .unwrap();
        assert_eq!(
            reload(&dir).autoplay_sites().unwrap()["youtube.com"],
            AutoplayMode::Allow
        );
        assert!(
            library
                .set_site_autoplay("https://a.example/", Some(AutoplayMode::Ask))
                .is_err()
        );
        library.set_site_autoplay("youtube.com", None).unwrap();
        assert!(reload(&dir).autoplay_sites().unwrap().is_empty());
    }

    #[test]
    fn gpc_is_off_until_changed_and_site_choices_survive_reload() {
        let (dir, library) = library();
        assert_eq!(library.gpc().unwrap(), GpcMode::Off);
        assert!(library.gpc_sites().unwrap().is_empty());
        library.set_gpc(GpcMode::On).unwrap();
        assert_eq!(reload(&dir).gpc().unwrap(), GpcMode::On);
        library
            .set_site_gpc("YouTube.com", Some(GpcMode::Off))
            .unwrap();
        assert_eq!(
            reload(&dir).gpc_sites().unwrap()["youtube.com"],
            GpcMode::Off
        );
        assert!(
            library
                .set_site_gpc("https://a.example/", Some(GpcMode::On))
                .is_err()
        );
        library.set_site_gpc("youtube.com", None).unwrap();
        assert!(reload(&dir).gpc_sites().unwrap().is_empty());
    }

    #[test]
    fn page_zoom_is_saved_per_site_and_survives_reload() {
        let (dir, library) = library();
        assert_eq!(library.page_zoom("example.com").unwrap(), 100);
        library.set_page_zoom("example.com", 130).unwrap();
        assert_eq!(reload(&dir).page_zoom("example.com").unwrap(), 130);
        assert_eq!(reload(&dir).page_zoom("www.example.com").unwrap(), 130);
        assert_eq!(library.page_zoom("another.example").unwrap(), 100);
        library.set_page_zoom("example.com", 100).unwrap();
        assert_eq!(reload(&dir).page_zoom("example.com").unwrap(), 100);
        assert!(library.set_page_zoom("example.com", 145).is_err());
        assert!(library.set_page_zoom("https://example.com", 150).is_err());
    }

    #[test]
    fn ad_blocking_is_on_by_default_and_the_choice_persists() {
        let (dir, library) = library();
        assert!(library.state().unwrap().ad_block);
        library.set_ad_block(false).unwrap();
        assert!(!library.ad_block_enabled().unwrap());
        assert!(!reload(&dir).state().unwrap().ad_block);
    }

    #[test]
    fn preloading_favorites_is_on_by_default_and_remembered() {
        let (dir, library) = library();
        assert!(library.state().unwrap().preload_favorites);
        library.set_preload_favorites(false).unwrap();
        assert!(!reload(&dir).state().unwrap().preload_favorites);
    }

    #[test]
    fn popup_blocking_is_on_by_default_and_needs_ad_blocking() {
        let (dir, library) = library();
        assert!(library.popup_blocking_enabled().unwrap());
        library.set_block_popups(false).unwrap();
        assert!(!library.popup_blocking_enabled().unwrap());
        assert!(!reload(&dir).state().unwrap().block_popups);
        library.set_block_popups(true).unwrap();
        library.set_ad_block(false).unwrap();
        assert!(!library.popup_blocking_enabled().unwrap());
    }

    #[test]
    fn a_library_saved_before_ad_blocking_existed_loads_with_it_on() {
        let (dir, library) = library();
        let path = dir.path().join("library.json");
        let mut saved: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert!(saved.as_object_mut().unwrap().remove("adBlock").is_some());
        fs::write(&path, saved.to_string()).unwrap();
        drop(library);
        assert!(reload(&dir).state().unwrap().ad_block);
    }

    #[test]
    fn the_back_button_is_off_by_default_and_the_choice_persists() {
        let (dir, library) = library();
        assert!(!library.state().unwrap().back_button);
        library.set_back_button(true).unwrap();
        assert!(reload(&dir).state().unwrap().back_button);
    }

    #[test]
    fn the_reference_overlay_switch_is_off_by_default_and_persists() {
        let (dir, library) = library();
        assert!(!library.state().unwrap().reference_overlay);
        library.set_reference_overlay(true).unwrap();
        assert!(reload(&dir).state().unwrap().reference_overlay);
    }

    #[test]
    fn the_color_picker_tech_detector_and_collectors_button_are_off_by_default_and_persist() {
        let (dir, library) = library();
        let state = library.state().unwrap();
        assert!(!state.color_picker && !state.tech_detector && !state.collectors_button);
        library.set_color_picker(true).unwrap();
        library.set_tech_detector(true).unwrap();
        library.set_collectors_button(true).unwrap();
        let state = reload(&dir).state().unwrap();
        assert!(state.color_picker && state.tech_detector && state.collectors_button);
    }

    #[test]
    fn the_reload_button_is_off_by_default_and_persists() {
        let (dir, library) = library();
        assert!(!library.state().unwrap().reload_button);
        library.set_reload_button(true).unwrap();
        assert!(reload(&dir).state().unwrap().reload_button);
    }

    #[test]
    fn downloads_are_counted_until_the_user_says_no_and_the_choice_persists() {
        let (dir, library) = library();
        assert!(library.count_downloads().unwrap());
        library.set_count_downloads(false).unwrap();
        assert!(!reload(&dir).count_downloads().unwrap());
        assert!(!reload(&dir).state().unwrap().count_downloads);
    }

    #[test]
    fn fan_buttons_can_be_hidden_and_shown_again_but_settings_cannot() {
        let (dir, library) = library();
        assert!(library.state().unwrap().fan_hidden.is_empty());
        library.set_fan_button_hidden("tabs", true).unwrap();
        library.set_fan_button_hidden("darkMode", true).unwrap();
        assert_eq!(
            reload(&dir).state().unwrap().fan_hidden,
            ["darkMode", "tabs"]
        );
        library.set_fan_button_hidden("tabs", false).unwrap();
        assert_eq!(reload(&dir).state().unwrap().fan_hidden, ["darkMode"]);
        for fixed in ["settings", "incognito"] {
            assert!(matches!(
                library.set_fan_button_hidden(fixed, true),
                Err(Error::UnknownFanButton)
            ));
        }
    }

    #[test]
    fn the_ai_snapshot_modes_default_safely_and_persist() {
        let (dir, library) = library();
        let state = library.state().unwrap();
        assert!(state.ai_preview);
        assert!(!state.ai_compact_snapshot);
        library.set_ai_preview(false).unwrap();
        library.set_ai_compact_snapshot(true).unwrap();
        let state = reload(&dir).state().unwrap();
        assert!(!state.ai_preview);
        assert!(state.ai_compact_snapshot);
    }

    #[test]
    fn a_file_saved_before_ai_snapshot_modes_defaults_both_safely() {
        let (dir, library) = library();
        let path = dir.path().join("library.json");
        let mut saved: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert!(saved.as_object_mut().unwrap().remove("aiPreview").is_some());
        assert!(
            saved
                .as_object_mut()
                .unwrap()
                .remove("aiCompactSnapshot")
                .is_some()
        );
        fs::write(&path, saved.to_string()).unwrap();
        drop(library);
        let state = reload(&dir).state().unwrap();
        assert!(state.ai_preview);
        assert!(!state.ai_compact_snapshot);
    }

    #[test]
    fn icons_are_cached_by_host_and_shown_on_matching_favorites() {
        let (dir, library) = library();
        library
            .set_favorites(vec![input("Reddit", "https://www.reddit.com/")])
            .unwrap();
        let urls = vec!["https://www.reddit.com/".to_owned()];
        assert!(
            library
                .missing_icons(&urls)
                .unwrap()
                .iter()
                .any(|(host, _)| host == "www.reddit.com")
        );
        library
            .set_icon("www.reddit.com", "data:image/png;base64,AAAA")
            .unwrap();
        let reddit = reload(&dir)
            .favorites()
            .unwrap()
            .into_iter()
            .find(|f| f.name == "Reddit")
            .unwrap();
        assert_eq!(reddit.icon.as_deref(), Some("data:image/png;base64,AAAA"));
        assert!(
            library
                .missing_icons(&urls)
                .unwrap()
                .iter()
                .all(|(host, _)| host != "www.reddit.com")
        );
    }

    #[test]
    fn one_icon_serves_every_host_of_the_same_site() {
        let (_dir, library) = library();
        library
            .set_favorites(vec![input("Reddit", "https://www.reddit.com/")])
            .unwrap();
        library
            .set_icon("reddit.com", "data:image/png;base64,AAAA")
            .unwrap();
        let urls = vec!["https://www.reddit.com/r/".to_owned()];
        assert!(library.missing_icons(&urls).unwrap().is_empty());
        let icons = library.icons_for(&urls).unwrap();
        assert_eq!(
            icons.get("www.reddit.com").map(String::as_str),
            Some("data:image/png;base64,AAAA")
        );
    }

    #[test]
    fn only_small_png_data_urls_are_accepted_as_icons() {
        let (_dir, library) = library();
        let urls = vec!["https://www.reddit.com/".to_owned()];
        let before = library.missing_icons(&urls).unwrap();
        library
            .set_icon("www.reddit.com", "https://evil.example/x.png")
            .unwrap();
        library
            .set_icon(
                "www.reddit.com",
                &format!("{ICON_PREFIX}{}", "A".repeat(MAX_ICON_CHARS)),
            )
            .unwrap();
        assert_eq!(library.missing_icons(&urls).unwrap(), before);
    }

    #[test]
    fn clearing_history_drops_the_icons_of_sites_the_user_no_longer_has() {
        let (dir, library) = library();
        library.add_history("https://a.example/").unwrap();
        library
            .set_icon("a.example", "data:image/png;base64,AAAA")
            .unwrap();
        assert!(!library.icons().unwrap().is_empty());
        library.clear_history().unwrap();
        assert!(library.icons().unwrap().is_empty());
        assert!(reload(&dir).icons().unwrap().is_empty());
    }

    #[test]
    fn a_favorites_icon_survives_clearing_the_history() {
        let (_dir, library) = library();
        library
            .set_favorites(vec![input("Reddit", "https://www.reddit.com/")])
            .unwrap();
        library
            .set_icon("www.reddit.com", "data:image/png;base64,AAAA")
            .unwrap();
        library.clear_history().unwrap();
        assert!(library.icons().unwrap().contains_key("www.reddit.com"));
    }

    #[test]
    fn providers_hold_no_key_and_the_first_becomes_active() {
        let (dir, library) = library();
        let first = library.upsert_provider(provider("Claude")).unwrap();
        let second = library.upsert_provider(provider("Other")).unwrap();
        let settings = reload(&dir).ai_settings().unwrap();
        assert_eq!(settings.providers.len(), 2);
        assert_eq!(settings.active_id, Some(first.id));
        assert!(
            !fs::read_to_string(dir.path().join("library.json"))
                .unwrap()
                .contains("apiKey")
        );
        library.set_active_provider(Some(second.id)).unwrap();
        assert_eq!(library.ai_settings().unwrap().active_id, Some(second.id));
    }

    #[test]
    fn updating_a_provider_keeps_its_id_and_deleting_moves_the_active_one() {
        let (_dir, library) = library();
        let first = library.upsert_provider(provider("Claude")).unwrap();
        let second = library.upsert_provider(provider("Other")).unwrap();
        let mut edit = provider("Renamed");
        edit.id = Some(first.id);
        assert_eq!(library.upsert_provider(edit).unwrap().id, first.id);
        assert_eq!(library.provider(first.id).unwrap().name, "Renamed");
        library.delete_provider(first.id).unwrap();
        assert_eq!(library.ai_settings().unwrap().active_id, Some(second.id));
        assert!(matches!(
            library.delete_provider(first.id),
            Err(Error::ProviderNotFound)
        ));
    }

    #[test]
    fn the_provider_count_is_capped() {
        let (_dir, library) = library();
        for i in 0..MAX_PROVIDERS {
            library.upsert_provider(provider(&format!("p{i}"))).unwrap();
        }
        assert!(matches!(
            library.upsert_provider(provider("one too many")),
            Err(Error::TooManyProviders(_))
        ));
    }

    #[test]
    fn site_toggles_persist_per_site_and_leave_other_options_alone() {
        let (dir, library) = library();
        assert!(library.site_options(Mode::Normal).unwrap().is_empty());
        library
            .set_site_option(Mode::Normal, "a.default", "x", OptionValue::Toggle(true))
            .unwrap();
        library
            .set_site_option(Mode::Normal, "a.default", "y", OptionValue::Toggle(false))
            .unwrap();
        library
            .set_site_option(Mode::Normal, "b.default", "x", OptionValue::Toggle(false))
            .unwrap();
        let choices = reload(&dir).site_options(Mode::Normal).unwrap();
        assert_eq!(choices["a.default"]["x"], OptionValue::Toggle(true));
        assert_eq!(choices["a.default"]["y"], OptionValue::Toggle(false));
        assert_eq!(choices["b.default"]["x"], OptionValue::Toggle(false));
    }

    #[test]
    fn ad_blocking_exceptions_persist_by_site_and_can_be_removed() {
        let (dir, library) = library();
        library
            .set_ad_block_disabled_site("example.com", true)
            .unwrap();
        assert_eq!(
            reload(&dir).ad_block_disabled_sites().unwrap(),
            ["example.com"]
        );
        library
            .set_ad_block_disabled_site("example.com", false)
            .unwrap();
        assert!(reload(&dir).ad_block_disabled_sites().unwrap().is_empty());
    }

    #[test]
    fn assistant_rewrite_follows_global_and_per_site_switches() {
        let (dir, library) = library();
        assert!(
            library
                .assistant_rewrite_allowed("www.example.com")
                .unwrap()
        );
        library
            .set_assistant_rewrite_disabled_site("example.com", true)
            .unwrap();
        assert!(
            !library
                .assistant_rewrite_allowed("www.example.com")
                .unwrap()
        );
        assert!(library.assistant_rewrite_allowed("other.example").unwrap());
        library.set_assistant_rewrite(false).unwrap();
        assert!(!library.assistant_rewrite_allowed("other.example").unwrap());
        assert!(!reload(&dir).assistant_rewrite_enabled().unwrap());
    }

    #[test]

    fn page_translation_exclusions_persist_by_site_and_can_be_removed() {
        let (dir, library) = library();
        library
            .set_page_translate_excluded_site("example.com", true)
            .unwrap();
        assert_eq!(
            reload(&dir).page_translate_excluded_sites().unwrap(),
            ["example.com"]
        );
        library
            .set_page_translate_excluded_site("example.com", false)
            .unwrap();
        assert!(
            reload(&dir)
                .page_translate_excluded_sites()
                .unwrap()
                .is_empty()
        );
    }
    #[test]
    fn switching_a_site_is_computed_before_it_is_saved_and_rejects_bad_names() {
        let (_dir, library) = library();
        library
            .set_ad_block_disabled_site("b.example", true)
            .unwrap();
        assert_eq!(
            library
                .ad_block_disabled_sites_with("A.example", true)
                .unwrap(),
            ["a.example", "b.example"]
        );
        assert_eq!(library.ad_block_disabled_sites().unwrap(), ["b.example"]);
        assert!(
            library
                .ad_block_disabled_sites_with("not a site", true)
                .is_err()
        );
    }

    #[test]
    fn cookie_notices_are_opt_in_and_persist() {
        let (dir, library) = library();
        assert!(!library.cookie_notices_enabled().unwrap());
        library.set_cookie_notices(true).unwrap();
        assert!(reload(&dir).cookie_notices_enabled().unwrap());
    }

    #[test]
    fn block_categories_are_per_profile_and_persist() {
        let (dir, library) = library();
        assert!(library.block_categories().unwrap().is_empty());
        library
            .set_block_category(BlockCategory::Adult, true)
            .unwrap();
        let reloaded = reload(&dir);
        assert_eq!(reloaded.block_categories().unwrap(), [BlockCategory::Adult]);
    }

    #[test]
    fn user_filters_are_empty_until_written_and_persist() {
        let (dir, library) = library();
        assert_eq!(library.user_filters().unwrap(), "");
        assert!(!library.state().unwrap().user_filters);
        library.set_user_filters("||ads.example.com^").unwrap();
        let reloaded = reload(&dir);
        assert_eq!(reloaded.user_filters().unwrap(), "||ads.example.com^");
        assert!(reloaded.state().unwrap().user_filters);
    }

    #[test]
    fn user_filters_over_the_limit_are_refused_and_change_nothing() {
        let (_dir, library) = library();
        library.set_user_filters("||keep.example.com^").unwrap();
        let too_long = "a".repeat(crate::user_filters::MAX_BYTES + 1);
        assert!(library.set_user_filters(&too_long).is_err());
        assert_eq!(library.user_filters().unwrap(), "||keep.example.com^");
    }

    #[test]
    fn a_choice_persists_and_booleans_saved_by_earlier_versions_still_load() {
        let (dir, library) = library();
        library
            .set_site_option(
                Mode::Normal,
                "a.default",
                "media",
                OptionValue::Choice("blur".into()),
            )
            .unwrap();
        let path = dir.path().join("library.json");
        let mut json: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        json["siteOptions"]["a.default"]["old"] = serde_json::Value::Bool(true);
        fs::write(&path, json.to_string()).unwrap();
        let choices = reload(&dir).site_options(Mode::Normal).unwrap();
        assert_eq!(
            choices["a.default"]["media"],
            OptionValue::Choice("blur".into())
        );
        assert_eq!(choices["a.default"]["old"], OptionValue::Toggle(true));
    }

    #[test]
    fn incognito_toggles_are_a_separate_set_that_persists() {
        let (dir, library) = library();
        library
            .set_site_option(Mode::Normal, "a.default", "x", OptionValue::Toggle(true))
            .unwrap();
        library
            .set_site_option(
                Mode::Incognito,
                "a.default",
                "x",
                OptionValue::Toggle(false),
            )
            .unwrap();
        library
            .set_site_option(Mode::Incognito, "b.default", "y", OptionValue::Toggle(true))
            .unwrap();
        let reloaded = reload(&dir);
        let normal = reloaded.site_options(Mode::Normal).unwrap();
        let incognito = reloaded.site_options(Mode::Incognito).unwrap();
        assert_eq!(normal["a.default"]["x"], OptionValue::Toggle(true));
        assert!(!normal.contains_key("b.default"));
        assert_eq!(incognito["a.default"]["x"], OptionValue::Toggle(false));
        assert_eq!(incognito["b.default"]["y"], OptionValue::Toggle(true));
    }

    #[test]
    fn incognito_favorites_are_validated_kept_apart_and_never_in_the_startup_state() {
        let (dir, library) = library();
        let normal = library.state().unwrap().favorites;
        let saved = library
            .set_incognito_favorites(vec![input(" Secret ", "https://secret.example")])
            .unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].name, "Secret");
        assert_eq!(saved[0].url, "https://secret.example/");
        assert_eq!(library.state().unwrap().favorites, normal);
        assert_eq!(reload(&dir).incognito_favorites().unwrap(), saved);
        assert!(matches!(
            library.set_incognito_favorites(vec![input("", "https://a.example")]),
            Err(Error::InvalidFavoriteName)
        ));
        assert!(
            library
                .set_incognito_favorites(vec![input("Bad", "javascript:alert(1)")])
                .is_err()
        );
        assert_eq!(library.incognito_favorites().unwrap(), saved);
    }

    #[test]
    fn an_incognito_favorites_icon_survives_clearing_the_history() {
        let (_dir, library) = library();
        library
            .set_incognito_favorites(vec![input("Secret", "https://secret.example/")])
            .unwrap();
        let icon = format!("{ICON_PREFIX}AAAA");
        library.set_icon("secret.example", &icon).unwrap();
        library.clear_history().unwrap();
        let favorites = library.incognito_favorites().unwrap();
        assert_eq!(favorites[0].icon.as_deref(), Some(icon.as_str()));
    }

    #[test]
    fn the_bottom_margin_defaults_to_zero_is_bounded_and_persists() {
        let (dir, library) = library();
        assert_eq!(library.state().unwrap().bottom_margin, 0);
        library.set_bottom_margin(48).unwrap();
        assert!(matches!(
            library.set_bottom_margin(MAX_BOTTOM_MARGIN + 1),
            Err(Error::InvalidMargin(_))
        ));
        assert_eq!(reload(&dir).bottom_margin().unwrap(), 48);
    }

    #[test]
    fn background_media_is_off_by_default_per_site_and_persists() {
        let (dir, library) = library();
        assert!(library.state().unwrap().background_media_sites.is_empty());
        library.set_background_media("Instagram.com", true).unwrap();
        library.set_background_media("music.example", true).unwrap();
        assert_eq!(
            reload(&dir).background_media_sites().unwrap(),
            vec!["instagram.com".to_string(), "music.example".to_string()]
        );
        let left = library
            .set_background_media("instagram.com", false)
            .unwrap();
        assert_eq!(left, vec!["music.example".to_string()]);
    }

    #[test]
    fn background_media_refuses_a_site_that_is_not_a_domain() {
        let (_dir, library) = library();
        for bad in [
            "",
            " ",
            "a b.example",
            "https://a.example/",
            "-a.example",
            "a.example.",
        ] {
            assert!(
                matches!(
                    library.set_background_media(bad, true),
                    Err(Error::UnknownSite)
                ),
                "{bad:?}"
            );
        }
        assert!(library.background_media_sites().unwrap().is_empty());
    }

    #[test]
    fn picture_in_picture_is_off_by_default_per_site_and_persists() {
        let (dir, library) = library();
        assert!(library.state().unwrap().picture_in_picture_sites.is_empty());
        library.set_picture_in_picture("YouTube.com", true).unwrap();
        library.set_picture_in_picture("vimeo.com", true).unwrap();
        assert_eq!(
            reload(&dir).picture_in_picture_sites().unwrap(),
            vec!["vimeo.com".to_string(), "youtube.com".to_string()]
        );
        let left = library
            .set_picture_in_picture("youtube.com", false)
            .unwrap();
        assert_eq!(left, vec!["vimeo.com".to_string()]);
        assert!(matches!(
            library.set_picture_in_picture("https://a.example/", true),
            Err(Error::UnknownSite)
        ));
    }

    #[test]
    fn site_permission_choices_persist_per_profile_and_can_be_revoked() {
        let (dir, library) = library();
        assert!(library.site_permissions().unwrap().is_empty());

        library
            .set_site_permission("media.youtube.com", SitePermissionKind::Camera, false)
            .unwrap();
        library
            .set_site_permission("youtube.com", SitePermissionKind::Microphone, true)
            .unwrap();

        let loaded = reload(&dir);
        assert_eq!(
            loaded.site_permissions().unwrap(),
            vec![
                SitePermissionGrant {
                    site: "youtube.com".into(),
                    kind: SitePermissionKind::Camera,
                    allowed: false,
                },
                SitePermissionGrant {
                    site: "youtube.com".into(),
                    kind: SitePermissionKind::Microphone,
                    allowed: true,
                },
            ]
        );
        loaded
            .remove_site_permission("youtube.com", SitePermissionKind::Microphone)
            .unwrap();
        assert_eq!(
            reload(&dir).site_permissions().unwrap(),
            vec![SitePermissionGrant {
                site: "youtube.com".into(),
                kind: SitePermissionKind::Camera,
                allowed: false,
            }]
        );
    }

    #[test]
    fn a_site_margin_can_be_set_and_returned_to_the_shared_one() {
        let (dir, library) = library();
        library
            .set_site_bottom_margin("a.default", Some(24))
            .unwrap();
        assert_eq!(reload(&dir).site_bottom_margins().unwrap()["a.default"], 24);
        assert!(
            library
                .set_site_bottom_margin("a.default", Some(999))
                .is_err()
        );
        library.set_site_bottom_margin("a.default", None).unwrap();
        assert!(reload(&dir).site_bottom_margins().unwrap().is_empty());
    }

    #[test]
    fn reference_settings_are_kept_per_site_and_survive_a_reload() {
        let (dir, library) = library();
        let settings = Settings {
            opacity: 80,
            blend: crate::reference_overlay::Blend::Difference,
        };
        library
            .set_reference_settings("example.com", Some(settings))
            .unwrap();
        assert_eq!(library.reference_settings("example.com").unwrap(), settings);
        assert_eq!(
            library.reference_settings("other.org").unwrap(),
            Settings::default()
        );
        assert_eq!(
            reload(&dir).reference_settings("example.com").unwrap(),
            settings
        );
        assert!(
            library
                .set_reference_settings(
                    "example.com",
                    Some(Settings {
                        opacity: 101,
                        ..settings
                    })
                )
                .is_err()
        );
        library.set_reference_settings("example.com", None).unwrap();
        assert_eq!(
            library.reference_settings("example.com").unwrap(),
            Settings::default()
        );
    }

    #[test]
    fn a_library_saved_before_site_options_existed_loads_with_defaults() {
        let (dir, library) = library();
        library.set_bottom_margin(8).unwrap();
        let path = dir.path().join("library.json");
        let mut json: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        for key in [
            "siteOptions",
            "bottomMargin",
            "siteBottomMargins",
            "incognitoSiteOptions",
            "incognitoFavorites",
        ] {
            json.as_object_mut().unwrap().remove(key);
        }
        fs::write(&path, json.to_string()).unwrap();
        let reloaded = reload(&dir);
        assert!(reloaded.site_options(Mode::Normal).unwrap().is_empty());
        assert!(reloaded.site_options(Mode::Incognito).unwrap().is_empty());
        let names: Vec<_> = reloaded
            .incognito_favorites()
            .unwrap()
            .into_iter()
            .map(|favorite| favorite.name)
            .collect();
        assert_eq!(names, ["Google"]);
        assert_eq!(reloaded.bottom_margin().unwrap(), 0);
    }

    #[test]
    fn history_lists_newest_first_and_moves_a_repeat_to_the_front() {
        let (dir, library) = library();
        library.add_history("https://a.example/").unwrap();
        library.add_history("https://b.example/").unwrap();
        let history = library.add_history("https://a.example/").unwrap();
        assert_eq!(history, ["https://a.example/", "https://b.example/"]);
        assert_eq!(reload(&dir).state().unwrap().history, history);
    }

    #[test]
    fn history_is_capped_and_drops_the_oldest() {
        let (_dir, library) = library();
        for i in 0..=MAX_HISTORY {
            library
                .add_history(&format!("https://{i}.example/"))
                .unwrap();
        }
        let history = library.state().unwrap().history;
        assert_eq!(history.len(), MAX_HISTORY);
        assert_eq!(history[0], format!("https://{MAX_HISTORY}.example/"));
        assert!(!history.contains(&"https://0.example/".to_owned()));
    }

    #[test]
    fn history_rejects_non_web_addresses_and_stays_unchanged() {
        let (_dir, library) = library();
        library.add_history("https://a.example/").unwrap();
        assert!(library.add_history("javascript:alert(1)").is_err());
        assert_eq!(library.state().unwrap().history, ["https://a.example/"]);
    }

    #[test]
    fn removing_a_history_entry_keeps_the_others_in_order() {
        let (dir, library) = library();
        library.add_history("https://a.example/").unwrap();
        library.add_history("https://b.example/").unwrap();
        library.add_history("https://c.example/").unwrap();
        let history = library.remove_history("https://b.example/").unwrap();
        assert_eq!(history, ["https://c.example/", "https://a.example/"]);
        assert_eq!(reload(&dir).state().unwrap().history, history);
        assert_eq!(
            library.remove_history("https://zzz.example/").unwrap(),
            history
        );
    }

    #[test]
    fn clearing_history_forgets_the_last_page_but_keeps_favorites() {
        let (dir, library) = library();
        library.add_history("https://a.example/").unwrap();
        library.set_last_url("https://a.example/", &[]).unwrap();
        let favorites = library.state().unwrap().favorites;
        library.clear_history().unwrap();
        let state = reload(&dir).state().unwrap();
        assert!(state.history.is_empty());
        assert_eq!(state.last_url, None);
        assert_eq!(state.favorites, favorites);
    }

    #[test]
    fn a_version_three_library_loads_with_empty_history() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        let mut saved = serde_json::to_value(default_data()).unwrap();
        saved["version"] = 3.into();
        saved.as_object_mut().unwrap().remove("history");
        fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();
        let library = Library::load(path.clone()).unwrap();
        assert!(library.state().unwrap().history.is_empty());
        let saved: LibraryData = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(saved.version, FORMAT_VERSION);
    }
    #[test]
    fn concurrent_writes_to_one_file_never_share_a_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recipe.json");
        let writers: Vec<_> = (0..16)
            .map(|n| {
                let path = path.clone();
                std::thread::spawn(move || {
                    let body = format!("{{\"n\":{n}}}").repeat(2000);
                    write_atomically(&path, body.as_bytes()).unwrap();
                    body
                })
            })
            .collect();
        let bodies: Vec<String> = writers.into_iter().map(|w| w.join().unwrap()).collect();
        let stored = fs::read_to_string(&path).unwrap();
        assert!(
            bodies.contains(&stored),
            "the file is exactly one writer's content"
        );
        let leftovers = fs::read_dir(dir.path()).unwrap().count();
        assert_eq!(leftovers, 1, "no temp file is left behind");
    }
    #[test]
    fn blocked_accounts_persist_per_rule_and_leave_the_allowed_list() {
        let dir = tempfile::tempdir().unwrap();
        let library = reload(&dir);
        let ann = |label: &str| BlockedAccount {
            key: "@ann".into(),
            label: label.into(),
        };
        library
            .block_account("recipe", "accounts", ann("  Ann\u{7} "))
            .unwrap();
        library
            .block_account("recipe", "accounts", ann(""))
            .unwrap();
        let lists = reload(&dir).local_block_lists().unwrap();
        assert_eq!(lists["recipe"]["accounts"].blocked, vec![ann("Ann")]);
        assert!(lists["recipe"]["accounts"].allowed.is_empty());

        library
            .set_local_block_list(
                "recipe",
                "accounts",
                LocalBlockList {
                    blocked: Vec::new(),
                    allowed: vec![ann("Ann")],
                },
            )
            .unwrap();
        library
            .block_account("recipe", "accounts", ann("Ann"))
            .unwrap();
        let list = &reload(&dir).local_block_lists().unwrap()["recipe"]["accounts"];
        assert_eq!(list.blocked, vec![ann("Ann")]);
        assert!(list.allowed.is_empty());
    }

    #[test]
    fn an_imported_block_list_keeps_existing_labels_and_adds_new_accounts() {
        let dir = tempfile::tempdir().unwrap();
        let library = reload(&dir);
        let account = |key: &str, label: &str| BlockedAccount {
            key: key.into(),
            label: label.into(),
        };
        library
            .set_local_block_list(
                "recipe",
                "channels",
                LocalBlockList {
                    blocked: vec![account("@ann", "Ann")],
                    allowed: vec![account("@bob", "Bob")],
                },
            )
            .unwrap();
        let merged = library
            .merge_local_block_lists(
                "recipe",
                vec![(
                    "channels".into(),
                    LocalBlockList {
                        blocked: vec![account("@ann", "Renamed"), account("@cat", "Cat")],
                        allowed: vec![account("@dan", "Dan")],
                    },
                )],
            )
            .unwrap();
        let list = &merged["channels"];
        assert_eq!(
            list.blocked,
            vec![account("@ann", "Ann"), account("@cat", "Cat")]
        );
        assert_eq!(
            list.allowed,
            vec![account("@bob", "Bob"), account("@dan", "Dan")]
        );
        assert_eq!(reload(&dir).local_block_lists().unwrap()["recipe"], merged);
    }

    #[test]
    fn a_block_list_file_round_trips_and_a_bad_one_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let library = reload(&dir);
        let ann = BlockedAccount {
            key: "@ann".into(),
            label: "Ann".into(),
        };
        library
            .set_local_block_list(
                "recipe",
                "channels",
                LocalBlockList {
                    blocked: vec![ann.clone()],
                    allowed: Vec::new(),
                },
            )
            .unwrap();
        let text = library.export_local_block_lists("recipe").unwrap();
        let file = parse_block_list_file(&text).unwrap();
        assert_eq!(file.recipe, "recipe");

        let other_dir = tempfile::tempdir().unwrap();
        let other = reload(&other_dir);
        let rules = file
            .lists
            .into_iter()
            .map(|rule| {
                (
                    rule.rule,
                    LocalBlockList {
                        blocked: rule.blocked,
                        allowed: rule.allowed,
                    },
                )
            })
            .collect();
        other.merge_local_block_lists("recipe", rules).unwrap();
        assert_eq!(
            other.local_block_lists().unwrap()["recipe"]["channels"].blocked,
            vec![ann]
        );

        let wrong_version = text.replace("\"version\": 1", "\"version\": 2");
        assert!(parse_block_list_file(&wrong_version).is_err());
        let unknown_field = text.replace("\"recipe\"", "\"extra\": true, \"recipe\"");
        assert!(parse_block_list_file(&unknown_field).is_err());
        let too_large = " ".repeat(MAX_BLOCK_LIST_FILE_BYTES + 1);
        assert!(parse_block_list_file(&too_large).is_err());
    }

    #[test]
    fn a_merge_past_the_key_limit_stores_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let library = reload(&dir);
        let full: Vec<BlockedAccount> = (0..MAX_LOCAL_BLOCK_KEYS)
            .map(|index| BlockedAccount {
                key: format!("@{index}"),
                label: index.to_string(),
            })
            .collect();
        library
            .set_local_block_list(
                "recipe",
                "channels",
                LocalBlockList {
                    blocked: full,
                    allowed: Vec::new(),
                },
            )
            .unwrap();
        let extra = BlockedAccount {
            key: "@extra".into(),
            label: "Extra".into(),
        };
        let rules = vec![(
            "channels".into(),
            LocalBlockList {
                blocked: vec![extra],
                allowed: Vec::new(),
            },
        )];
        assert!(library.merge_local_block_lists("recipe", rules).is_err());
        assert_eq!(
            reload(&dir).local_block_lists().unwrap()["recipe"]["channels"]
                .blocked
                .len(),
            MAX_LOCAL_BLOCK_KEYS
        );
    }

    #[test]
    fn a_refused_block_account_stores_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let library = reload(&dir);
        let bad_keys = [
            String::new(),
            "@a\nb".to_owned(),
            "k".repeat(MAX_BLOCK_KEY_CHARS + 1),
        ];
        for key in bad_keys {
            let account = BlockedAccount {
                key,
                label: String::new(),
            };
            assert!(library.block_account("other", "accounts", account).is_err());
        }
        assert!(!library.local_block_lists().unwrap().contains_key("other"));

        let full: Vec<BlockedAccount> = (0..MAX_LOCAL_BLOCK_KEYS)
            .map(|index| BlockedAccount {
                key: format!("@user{index}"),
                label: format!("@user{index}"),
            })
            .collect();
        library
            .set_local_block_list(
                "recipe",
                "accounts",
                LocalBlockList {
                    blocked: full.clone(),
                    allowed: Vec::new(),
                },
            )
            .unwrap();
        let extra = BlockedAccount {
            key: "@one-more".into(),
            label: String::new(),
        };
        assert!(library.block_account("recipe", "accounts", extra).is_err());
        assert_eq!(
            reload(&dir).local_block_lists().unwrap()["recipe"]["accounts"].blocked,
            full
        );
    }

    #[test]
    fn focus_modes_persist_per_profile_and_can_be_edited_or_removed() {
        let (dir, library) = library();
        let options = OptionChoices::from([(
            "recipe".to_owned(),
            BTreeMap::from([("toggle".to_owned(), OptionValue::Toggle(true))]),
        )]);
        let saved = library
            .save_focus_mode(None, " Reading ", options.clone())
            .unwrap();
        let id = saved[0].id.clone();
        assert_eq!(saved[0].name, "Reading");
        assert_eq!(reload(&dir).focus_modes().unwrap(), saved);

        let updated = library
            .save_focus_mode(Some(&id), "Work", OptionChoices::new())
            .unwrap();
        assert_eq!(updated[0].id, id);
        assert_eq!(updated[0].name, "Work");
        assert!(updated[0].options.is_empty());
        assert!(matches!(
            library.save_focus_mode(None, "work", OptionChoices::new()),
            Err(Error::InvalidFocusMode)
        ));

        assert!(library.remove_focus_mode(&id).unwrap().is_empty());
        assert!(reload(&dir).focus_modes().unwrap().is_empty());
        assert!(matches!(
            library.remove_focus_mode(&id),
            Err(Error::UnknownFocusMode)
        ));
    }

    #[test]
    fn older_profile_libraries_load_without_focus_modes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        let mut saved = serde_json::to_value(default_data()).unwrap();
        saved.as_object_mut().unwrap().remove("focusModes");
        fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();

        let library = Library::load(path).unwrap();
        assert!(library.focus_modes().unwrap().is_empty());
    }
}
