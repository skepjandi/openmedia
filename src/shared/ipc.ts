import { invoke } from "@tauri-apps/api/core";
import { onBackButtonPress } from "@tauri-apps/api/app";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { SheetTool } from "./sheetTools";
import type { VideoPanelLabels } from "./videoControls";
export type BlockCategory = "adult" | "gambling" | "socialWidgets";

export type Theme = "system" | "light" | "dark";

/** The engine the command bar searches with; the address of each is in `searchEngines.ts`. */
export type SearchEngine =
  "duckDuckGo" | "google" | "bing" | "brave" | "ecosia" | "startpage" | "yahoo";

export interface CustomSearchEngine {
  name: string;
  nickname: string;
  urlTemplate: string;
}

/** A reading font for pages and the app: `off` leaves each page's own. */
/** The fan buttons Settings can hide. Settings and Incognito are not among them. */
export const FAN_BUTTON_KEYS = [
  "stats",
  "tabs",
  "history",
  "profiles",
  "controls",
  "darkMode",
] as const;
export type FanButtonKey = (typeof FAN_BUTTON_KEYS)[number];

export type ReadingFont = "off" | "opendyslexic" | "hyperlegible";

/** A pastel laid over the page to cut glare. */
export type Tint = "off" | "cream" | "mint" | "blue";

/** Epilepsy protection and the reading aids for dyslexia; all off until chosen. */
export interface Accessibility {
  /** Stops animation, transitions, autoplaying video and animated GIFs. */
  epilepsyProtection: boolean;
  font: ReadingFont;
  /** Wider letters, words and lines. */
  spacing: boolean;
  tint: Tint;
}

/** What the user chose for the video in view in a full-screen feed, for every site without a choice of its own. */
export interface VideoControls {
  /** OpenMedia's panel on a tap (pause, skip back and forward, mute, speed, seek bar) in place of the site's own tap. Off until switched on. */
  panel: boolean;
  /** Pixels between the panel and the bottom of the page. */
  height: number;
  /** Seconds the back and forward buttons, and a double tap on either side of the video, jump: 5, 10, 15 or 30. */
  skip: number;
  /** The panel on watch pages too, in place of the site's own player controls. Off by default. */
  fullVideos: boolean;
  /** Dragging the video down on a watch page shrinks it into the small player. On by default; works with the panel off. */
  dragToMini: boolean;
  /** The speed and sound last chosen, applied to the next video. */
  remember: boolean;
  /** Stops a video from restarting by itself when it ends. */
  loopOff: boolean;
  /** Scrolls on to the next video when one ends. */
  autoAdvance: boolean;
  /** Lets the reader raise the sound above 100%, up to 300%, through a limiter. Off until switched on. */
  boost: boolean;
  /** Hides the video picture and asks the player for its lowest quality, so only the sound is left. Off until switched on. */
  audioOnly: boolean;
  /** The playing video's picture, blurred, behind it on a desktop or a tablet. Off until switched on. */
  glow: boolean;
  /** The highest video quality the player may play, in pixels; 0 leaves the choice to the player. Off until set. */
  maxQuality: number;
  /** Translate caption cues into a second subtitle line. Off until switched on. */
  subtitles: boolean;
  /** Default language for translated subtitle cues. */
  subtitleLanguage: string;
}

/** One site's own choice (by registrable domain); a field that is missing follows the shared one. */
export interface SiteVideo {
  /** `false` gives the site its own controls back. */
  panel?: boolean;
  height?: number;
  skip?: number;
  fullVideos?: boolean;
  dragToMini?: boolean;
  /** The speed and sound last chosen, applied to the next video. */
  remember?: boolean;
  /** Stops a video from restarting by itself when it ends. */
  loopOff?: boolean;
  /** Scrolls on to the next video when one ends. */
  autoAdvance?: boolean;
  /** Raises the sound above 100% when on, for this site. */
  boost?: boolean;
  /** Hides the video picture and asks the player for its lowest quality, when on, for this site. */
  audioOnly?: boolean;
  /** The playing video's picture, blurred, behind it, for this site. */
  glow?: boolean;
  /** The highest video quality the player may play, in pixels, for this site; 0 leaves it to the player. */
  maxQuality?: number;
  /** Enables bilingual subtitles for this site. */
  subtitles?: boolean;
  subtitleLanguage?: string;
}

export type DarkMethod = "dynamic" | "filter" | "filterplus" | "static";
export type DarkScheduleKind = "always" | "system" | "time";

/** When dark mode is active. `from` and `to` are `HH:MM` in the device's local time and only matter for `time`. */
export interface DarkSchedule {
  kind: DarkScheduleKind;
  from: string;
  to: string;
}

/** How pages are darkened, for every site without a choice of its own. */
export interface DarkMode {
  enabled: boolean;
  method: DarkMethod;
  /** Percent, 50 to 150. */
  brightness: number;
  /** Percent, 50 to 150. */
  contrast: number;
  /** Percent, 0 to 100. */
  sepia: number;
  /** Percent, 0 to 100. */
  grayscale: number;
  /** `#rrggbb`, lowercase. */
  background: string;
  /** `#rrggbb`, lowercase. */
  text: string;
  schedule: DarkSchedule;
  /** Leaves a page that is already dark alone. */
  skipDarkPages: boolean;
  /** Dark scrollbars, form controls and default colours. */
  systemControls: boolean;
  scrollbars: boolean;
  /** Inverts dark transparent icons and tones down large light diagrams. */
  images: boolean;
  /** Tenths of a pixel, 0 to 10. */
  textStroke: number;
}

/** Whether a page may start media the reader did not start: `allow` lets it, `ask` pauses it until a tap or key press. */
export type AutoplayMode = "allow" | "ask";

/** When the hover preview of a picture or video shows: never, as the pointer rests on it, or while Shift is held. */
export type HoverPreviewMode = "off" | "hover" | "key";

/** Whether pages are told the reader opts out of the sale or sharing of their data (Global Privacy Control). */
export type GpcMode = "off" | "on";
/** The most text of "My filters" the app keeps, in bytes. */
export const USER_FILTERS_MAX_BYTES = 256 * 1024;

/** What a text of the reader's own filter rules turned into. */
export interface UserFiltersReport {
  /** Lines that are block or hide rules. */
  accepted: number;
  /** Lines left out: scripts, redirects, header changes and procedural rules. */
  refused: number;
  /** Rules the browser engine ends up with. */
  rules: number;
}

/** What the converter did with one line of a UserCSS style. */
export type UserCssStatus = "converted" | "skipped" | "note";

/** One line of the report a UserCSS style converts with. */
export interface UserCssLine {
  status: UserCssStatus;
  text: string;
}

/** A UserCSS style as a recipe, when anything in it could be converted, with the report of what was left out. */
export interface UserCssConversion {
  recipe: Record<string, unknown> | null;
  report: UserCssLine[];
}

export interface UserScriptFinding {
  code: string;
  message: string;
  line: number;
  column: number;
}

export type UserScriptStatus = "kept" | "dropped" | "warning";
export interface UserScriptLine {
  status: UserScriptStatus;
  text: string;
}

export interface UserScriptConversion {
  importId: string;
  recipe: Record<string, unknown> | null;
  report: UserScriptLine[];
  findings: UserScriptFinding[];
}
export interface PreparedUserCss {
  id: string;
  providerName: string;
  model: string | null;
  chars: number;
  payload: string;
  tokenEstimate: number;
}

export interface UserCssProposal {
  recipe: Record<string, unknown>;
}

export interface PreparedUserscriptReview {
  id: string;
  providerName: string;
  model: string | null;
  chars: number;
  payload: string;
  tokenEstimate: number;
}

/** The grayscale look, which works without dark mode: pages in black and white, always or on a schedule. */
export interface Grayscale {
  enabled: boolean;
  schedule: DarkSchedule;
}

/** One site's own dark mode choice (by registrable domain); a field that is missing follows the shared one. */
export interface SiteDark {
  /** `on` forces dark mode on whatever the schedule says; `off` keeps it off. */
  mode?: "on" | "off";
  method?: DarkMethod;
  /** Percent, 50 to 150. */
  brightness?: number;
  /** Percent, 50 to 150. */
  contrast?: number;
  /** Percent, 0 to 100. */
  sepia?: number;
  /** Percent, 0 to 100. */
  grayscale?: number;
  /** `#rrggbb`. */
  background?: string;
  /** `#rrggbb`. */
  text?: string;
  /** Replaces the shared schedule as a whole. */
  schedule?: DarkSchedule;
  skipDarkPages?: boolean;
  systemControls?: boolean;
  scrollbars?: boolean;
  images?: boolean;
  /** Tenths of a pixel, 0 to 10. */
  textStroke?: number;
}
/** What the app opens at launch: the last page (else the first favorite), or the search engine's home page. */
export type StartPage = "lastPage" | "searchHome";

/** What the command bar's input type switch has selected: how typed text is routed. */
export type InputMode = "auto" | "link" | "search" | "chat";

export interface Favorite {
  id: string;
  name: string;
  url: string;
  /** A small PNG data URL fetched from the site itself, when known. */
  icon?: string;
  /** Whether a rise in the page's unread count raises a local notification. */
  notify: boolean;
  /** Where a new session of this favorite starts instead of `url`; always on the favorite's own site. */
  landing?: string;
  /** The folder it is filed in; favorites that share a name share a folder. Loose when absent. */
  folder?: string;
  /** Whether the page waits for the owner's check before it shows; see `favoriteLock`. */
  lock?: boolean;
  /** True when Rust selected a device-local data store for this favorite. */
  separateSignIn?: boolean;
}

/** A page saved to remember: free, and opened exactly where it was saved. Never on the fan's dial. */
export interface Bookmark {
  url: string;
  title: string;
  /** The bookmark folder it is filed in; loose when absent. */
  folder?: string;
}

/** The bookmarks, newest first, and the folders they may be filed in (empty ones included). */
export interface Bookmarks {
  items: Bookmark[];
  folders: string[];
}

export interface FavoriteInput {
  name: string;
  /** Existing favorite identity; omitted for a new/imported favorite. Rust owns store identity. */
  id?: string;
  url: string;
  /** Left out, it is on: Rust's default, and what every new favorite gets. */
  notify?: boolean;
  /** An address or a path on the favorite's site; left out or null, the favorite opens `url`. */
  landing?: string | null;
  /** A folder name; left out, blank or null, the favorite is loose. */
  folder?: string | null;
  /** Left out or false, the favorite opens with no check; true asks the owner before it shows. */
  lock?: boolean;
  /** Requests an empty, Rust-owned store for this favorite. */
  separateSignIn?: boolean;
}

/** How a split divides its room: `row` puts the halves side by side, `column` stacks them. */
export type TileDirection = "row" | "column";

/** A window layout: a page by the address it opens, or two halves of a rectangle. */
export type Tiles =
  | { kind: "pane"; url: string }
  | { kind: "split"; direction: TileDirection; ratio: number; first: Tiles; second: Tiles };

/** A folder the user manages: a name and, when chosen, an emoji icon. Without one it shows what is in it. */
export interface Folder {
  name: string;
  icon?: string;
  /** How the desktop window manager arranges its favorites when it is dropped on the page; each window is a favorite of the folder by its `url`. Absent opens a default arrangement. */
  layout?: Tiles;
}

export interface AppState {
  profileId: string;
  favorites: Favorite[];
  /** The folders, including empty ones; favorites name the folder they are in. */
  folders: Folder[];
  /** Addresses the user typed, newest first. */
  history: string[];
  lastUrl: string | null;
  /** The pages behind `lastUrl`, oldest first. */
  lastBack: string[];
  onboarded: boolean;
  theme: Theme;
  adBlock: boolean;
  /** The optional bundled cookie-notice filter group. */
  cookieNotices: boolean;
  /** Optional filter groups selected for this profile. */
  blockCategories: BlockCategory[];
  /** Number of bundled seed rules in each optional category. */
  blockCategoryRuleCounts: Record<BlockCategory, number>;
  /** Whether the reader has written filter rules of their own ("My filters"). */
  userFilters: boolean;
  /** Drops pop-ups and redirects that are no sign-in; in force only while `adBlock` is on. */
  blockPopups: boolean;
  /** Warn before an HTTP connection to a public, cert-capable hostname. */
  askBeforeHttp: boolean;
  /** Opens the most used favorites quietly once the first page has loaded. */
  preloadFavorites: boolean;
  /** Pixels kept clear under every page that has no margin of its own. */
  bottomMargin: number;
  /** The sites (registrable domains) whose media keeps playing while hidden or in the background. */
  backgroundMediaSites: string[];
  /** The sites (registrable domains) whose videos may open in a picture-in-picture window. */
  pictureInPictureSites: string[];
  /** The sites (registrable domains) asked for their desktop page. Off for every other site. */
  desktopSites: string[];
  /** The registrable domains where ad blocking is disabled. */
  adBlockDisabledSites: string[];
  assistantRewrite?: boolean;
  assistantRewriteDisabledSites?: string[];
  pageTranslateExcludedSites?: string[];
  /** Whether a page may hand a mail, phone or SMS link to another app, after the user confirms. */
  systemLinks: boolean;
  /** The registrable domains where a page's mail, phone and SMS links are never handed off. */
  systemLinkDisabledSites: string[];
  backButton: boolean;
  /** Sites retained when profile site data is forgotten. */
  forgetKeepSites: string[];
  /** Whether to clear this profile's site data before its next app session. */
  forgetOnExit: boolean;
  /** Minutes of shell idle time before this profile's site cache is cleared; 0 is off. */
  autoClearIdleMinutes: number;
  /** The color picker on the floating button's fan. On unless the user turned it off. */
  colorPicker: boolean;
  /** The technology detector on the fan. Off unless the user turned it on. */
  techDetector: boolean;
  referenceOverlay: boolean;
  /** A button on the fan that opens Collectors. Off unless the user turned it on. */
  collectorsButton: boolean;
  /** The bookmark button on the fan. Off unless the user turned it on. */
  bookmarkButton: boolean;
  /** A Stop / Reload button in the floating menu. Off until the user turns it on. */
  reloadButton: boolean;
  /** Whether adding a recipe or collector adds one to its public download count. On by default. */
  countDownloads: boolean;
  /** The fan buttons (`FanButtonKey`) the user hid. Settings is never one of them. */
  fanHidden: FanButtonKey[];
  aiPreview: boolean;
  aiCompactSnapshot: boolean;
  /** The language the user picked, as a BCP 47 tag; null follows the device's language. */
  locale: string | null;
  searchEngine: SearchEngine;
  accessibility: Accessibility;
  customSearchEngines: CustomSearchEngine[];
  activeCustomSearchEngine: string | null;
  videoControls: VideoControls;
  /** Per-site video controls choices by registrable domain. */
  videoSites: Record<string, SiteVideo>;
  darkMode: DarkMode;
  /** Per-site page zoom percentages. */
  pageZooms: Record<string, number>;
  /** Per-site dark mode choices. */
  darkSites: Record<string, SiteDark>;
  /** The grayscale look for pages; off until switched on. */
  grayscale: Grayscale;
  /** Per-site grayscale choices: `on` or `off`; a site without one follows `grayscale`. */
  grayscaleSites: Record<string, "on" | "off">;
  /** Autoplay for pages: `allow` lets media start on its own, `ask` pauses it until the reader taps. */
  autoplay: AutoplayMode;
  /** Per-site autoplay choices; a site without one follows `autoplay`. */
  autoplaySites: Record<string, AutoplayMode>;
  /** When the hover preview shows on desktop: `off` (the default), `hover` or `key`. */
  hoverPreview: HoverPreviewMode;
  /** Per-site hover preview choices; a site without one follows `hoverPreview`. */
  hoverPreviewSites: Record<string, HoverPreviewMode>;
  /** Global Privacy Control for pages: `on` lets pages read the signal, `off` (the default) sends nothing. */
  gpc: GpcMode;
  /** Per-site Global Privacy Control choices; a site without one follows `gpc`. */
  gpcSites: Record<string, GpcMode>;
  bookmarks: Bookmarks;
  startPage: StartPage;
  /** What the command bar has selected when it opens. */
  commandBarMode: InputMode;
  /** Which tools the command sheet shows inline; null keeps every tool inline (see `set_sheet_tools` in Rust). */
  sheetTools: SheetTool[] | null;
}

/** The page Rust already started loading at launch; the shell takes it over. */
export interface BootSession {
  id: string;
  url: string;
}

/** One set of everything the user keeps, with its own site sign-ins; see `profiles.rs`. */
export interface Profile {
  id: string;
  /** Absent for the first profile until it is named; the shell shows a default name. */
  name?: string;
  /** A drawn icon, by name (`glyphs.tsx`). */
  icon?: string;
  /** Reader-entered proxy URL. Proxy credentials never appear in this object. */
  proxyUrl?: string;
}

export interface ProfileList {
  active: string;
  profiles: Profile[];
  proxySupported: boolean;
}

export interface ProfileInput {
  name: string;
  icon?: string;
}

/** `get_state`: the saved state plus the page opened for it, if there is one. */
export interface Startup extends AppState {
  bootSession: BootSession | null;
  profiles: ProfileList;
  /** The page is a view beside the shell, not a layer under it: the shell lays out around it. */
  desktop: boolean;
  /** Failure from the process's "Forget on exit" attempt. */
  forgetWarning: string | null;
  recovery: Recovery[];
}

/** Something the app set aside or dropped while it read a state file, shown to the user once. */
export type Recovery =
  | { kind: "reset"; file: string; kept: string }
  | { kind: "favoritesDropped"; count: number; backup: string };

export type OptionGroup = "annoyance" | "content";

/** One state of a choice option, such as Show, Blur or Hide. */
export interface OptionChoice {
  id: string;
  label: string;
}

/** An on/off switch is a boolean; a choice option holds the id of one of its choices. */
export type OptionValue = boolean | string;

/**
 * One setting for a site. `value` already reflects the user's choice or the site's default.
 * `choices` is empty for an on/off switch; otherwise it lists the states in order, and the first
 * one leaves the page alone.
 */
export interface SiteOption {
  id: string;
  label: string;
  description: string;
  group: OptionGroup;
  choices: OptionChoice[];
  value: OptionValue;
  default: OptionValue;
}

/** One page of a hub: the label on its tab and the address it opens. */
export interface HubTab {
  label: string;
  url: string;
}

/** A recipe that opens as several pages at once, each on a site of its own. */
export interface Hub {
  tabs: HubTab[];
}

/** How often a rule that expects a match found nothing; counts only, kept on this device. */
export interface RuleHealthStatus {
  ruleId: string;
  ruleLabel: string;
  /** The recipe `match` pattern the count belongs to. */
  scope: string;
  scopeIndex: number;
  zeroes: number;
  /** Zero matches on enough page loads in a row to be worth a look; never proof. */
  stale: boolean;
  dismissed: boolean;
  disabled: boolean;
}

/** One account a `blockList` rule hides or keeps visible: its page key and the label to show. */
export interface BlockedAccount {
  key: string;
  label: string;
}

/** One `blockList` rule's accounts, as Settings shows them. */
export interface BlockListSettings {
  id: string;
  label: string;
  blocked: BlockedAccount[];
  allowed: BlockedAccount[];
}

export interface SiteSettings {
  recipeId: string;
  name: string;
  /** Where a favorite of this site opens; null means it cannot be favorited. */
  homepage: string | null;
  /** Whether any favorite opens this site. */
  favorite: boolean;
  options: SiteOption[];
  /** Local mute-word settings for text-aware hide/CSS rules. */
  muteTargets: { id: string; label: string; enabled: boolean; words: string[] }[];
  /** The reader's block lists, one per `blockList` rule, with the accounts each one hides. */
  blockLists: BlockListSettings[];
  /** The site's own bottom margin, or null to use the shared one. */
  bottomMargin: number | null;
  /** Who the recipe is from; `imported` (a pasted bundle or the recipe library) can be removed. */
  origin: "user" | "ai" | "imported";
  /** Who made the recipe (its `meta.author`); null when it names no one. */
  author: string | null;
  /** The pages this recipe opens as tabs; null for an ordinary recipe. */
  hub: Hub | null;
  /** Changes when a repair or undo edits one of the recipe's rules. */
  recipeVersion: string;
  health: RuleHealthStatus[];
  /** Rules whose last repair can be undone. */
  repairedRules: string[];
}
/** Explicit recipe option values saved as a per-profile focus preset. */
export type FocusModeOptions = Record<string, Record<string, OptionValue>>;

export interface FocusMode {
  id: string;
  name: string;
  options: FocusModeOptions;
}

export type ProviderKind = "anthropic" | "openAiCompatible" | "chatGptPlan";

/** A provider as the shell sees it. There is no key field: keys never come back from Rust. */
export interface Provider {
  id: string;
  name: string;
  kind: ProviderKind;
  baseUrl: string;
  model: string | null;
  hasKey: boolean;
}

export interface ProviderInput {
  id?: string;
  name: string;
  kind: ProviderKind;
  baseUrl: string;
  model?: string | null;
}

export interface AiState {
  providers: Provider[];
  activeId: string | null;
}

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** A picture of a page (a `data:` URL) and where the page was, in the shell's pixels. */
export interface PageShot extends Rect {
  image: string;
}

export type FailureReason =
  | "offline"
  | "cannotFindServer"
  | "timedOut"
  | "connectionReset"
  | "secureConnectionFailed"
  | "localNetworkBlocked";

export interface SiteViewSessionError {
  session: string;
  reason: FailureReason;
  /** The address that did not load, when the system told. */
  url?: string | null;
}

export interface SiteViewState {
  session: string;
  url: string | null;
  title: string | null;
  loading: boolean;
  canGoBack: boolean;
  /** Native estimate from zero to one while a main-frame navigation is in flight. */
  progress: number;
  canGoForward: boolean;
  /** The page is playing sound or video the reader can hear. */
  playing: boolean;
  /** The page has drawn its first content and is showing. */
  painted: boolean;
  /** The registrable domain the session is pinned to. */
  scope: string;
}
export interface HttpRequest {
  session: string;
  url: string;
}

/** The native app's version and whether this build can replace itself. */
export interface AppInfo {
  version: string;
  /** False for store builds, which the store updates. */
  selfUpdate: boolean;
}

export interface AppUpdate {
  version: string;
  notes: string | null;
}

export type TechCategory =
  "framework" | "platform" | "analytics" | "service" | "design" | "delivery";

/** A technology the page shows signs of. Names come from Rust's own table, never from the page. */
export interface DetectedTech {
  name: string;
  category: TechCategory;
}

/** Asks what the page in front is built with. */
export const techDetect = {
  run: () => invoke<DetectedTech[]>("tech_detect"),
};

/** What the picking layer on the page has found; `hex` is `#rrggbb`, lowercase. While waiting it is the color under the loupe. */
export type ColorReading =
  | { status: "idle" | "cancelled" }
  | { status: "waiting"; hex: string | null }
  | { status: "done"; hex: string };

/** The color picker: a loupe on the page in front, dragged over a color and accepted. */
export const colorPick = {
  start: () => command("color_pick_start"),
  read: () => invoke<ColorReading>("color_pick_read"),
  accept: () => invoke<ColorReading>("color_pick_accept"),
  cancel: () => command("color_pick_cancel"),
};

/** How the reference overlay is drawn over the page; `opacity` is 0 to 100. */
export interface ReferenceSettings {
  opacity: number;
  blend: "normal" | "difference";
}

/** Whether the overlay is on the page in front: `failed` means the page refused to show it. */
export type ReferenceStatus = "idle" | "loading" | "shown" | "failed";

/** The reference-image overlay: a picture pinned over the page, for comparing it with a design. */
export const referenceOverlay = {
  settings: () => invoke<ReferenceSettings>("reference_settings"),
  pick: (settings: ReferenceSettings) => invoke<ReferenceStatus>("reference_pick", { settings }),
  update: (settings: ReferenceSettings) =>
    invoke<ReferenceStatus>("reference_update", { settings }),
  read: () => invoke<ReferenceStatus>("reference_read"),
  stop: () => command("reference_stop"),
};

/** Why the element chosen cannot become a rule. */
export type PickUnusable = "noStableSelector" | "invalid" | "tooBroad" | "notOnPage";

/** An account the page offers to hide: the key a block-list rule reads and how many items show it. */
export interface PickAccount {
  recipeId: string;
  ruleId: string;
  key: string;
  label: string;
  matches: number;
}

/** What the picking layer holds. `selector` is the one Rust vetted; `matches` is counted by Rust on the page. */
export type PickReading =
  | { status: "idle" }
  | { status: "cancelled" }
  | { status: "waiting" }
  | {
      status: "selected";
      selector: string;
      tag: string;
      excerpt: string;
      matches: number;
      broad: boolean;
      canWiden: boolean;
      canNarrow: boolean;
      account: PickAccount | null;
    }
  | {
      status: "unusable";
      reason: PickUnusable;
      tag: string;
      excerpt: string;
      canWiden: boolean;
      canNarrow: boolean;
      account: PickAccount | null;
    };

/** The rule the picker saved: the user's recipe, its switch and the switch's name. */
export interface PickAdded {
  recipeId: string;
  optionId: string;
  label: string;
}

/** The element picker: tap an element on the page in front, review the rule, add or undo it. */
export const elementPicker = {
  /** Resolves with the free plan's recipe limit when adding a rule on this page needs Pro. */
  start: () => invoke<number | null>("picker_start"),
  read: () => invoke<PickReading>("picker_read"),
  widen: () => invoke<PickReading>("picker_widen"),
  narrow: () => invoke<PickReading>("picker_narrow"),
  preview: (enabled: boolean) => command("picker_preview", { enabled }),
  accept: (selector: string) => invoke<PickAdded>("picker_accept", { selector }),
  /** Hides every item of the account on the page from now on; the layer closes. */
  blockAccount: (account: PickAccount) =>
    command("picker_block_account", {
      recipeId: account.recipeId,
      ruleId: account.ruleId,
      key: account.key,
    }),
  undo: () => command("picker_undo"),
  cancel: () => command("picker_cancel"),
};

/** Where a search of the page in front stands. `index` counts from 1 and is 0 with no match. */
export interface FindResult {
  count: number;
  index: number;
  /** The page has more matches than `count` shows. */
  capped: boolean;
}

/** The readability rules the page audit checks; the Rust side emits exactly these names. */
export type PageAuditRule =
  | "low-contrast"
  | "tiny-text"
  | "small-tap-target"
  | "clipped-text"
  | "hidden-text"
  | "skipped-heading"
  | "broken-image"
  | "blank-page";

export type PageAuditSeverity = "high" | "medium" | "low";

export interface PageAuditFinding {
  rule: PageAuditRule;
  severity: PageAuditSeverity;
  /** A CSS selector built from tag names, ids and classes; no text from the page. */
  selector: string;
  /** A fixed sentence with numbers only. */
  detail: string;
}

export interface PageAuditReport {
  scanned: number;
  truncated: boolean;
  counts: Record<PageAuditRule, number>;
  total: number;
  findings: PageAuditFinding[];
}

export type PageAuditHighlight = "cleared" | "missing" | "shown";

export type SitePermissionKind = "camera" | "microphone" | "location";

export interface SitePermissionGrant {
  site: string;
  kind: SitePermissionKind;
  allowed: boolean;
}

export interface SitePermissionDecision {
  session: string;
  site: string;
  kind: SitePermissionKind;
  allowed: boolean;
}

export interface ReaderArticle {
  title: string;
  html: string;
  text: string;
}

export interface OfflinePage {
  id: string;
  url: string;
  savedAt: number;
  article: ReaderArticle;
}

/** Local article snapshots. The command handlers use only the active profile's archive. */
export const offlineReading = {
  list: () => invoke<OfflinePage[]>("offline_pages_list"),
  save: (url: string, article: ReaderArticle) =>
    invoke<OfflinePage>("offline_page_save", { url, article }),
  remove: (id: string) => command("offline_page_remove", { id }),
  forUrl: (url: string) => invoke<OfflinePage | null>("offline_page_for_url", { url }),
};

/** Addresses leaving the shell (copy, share, typed) with the link cleaner's tracking removal applied. */
export const links = {
  clean: (url: string) => invoke<string>("clean_link", { url }),
};

/** A kind of website data the user can clear. */
export type DataKind = "cache" | "cookies" | "storage";

/** What this system can clear; the sheet hides every option that is false. */
export type ClearCapabilities = {
  allSites: boolean;
  oneSite: boolean;
  oneSiteWithSince: boolean;
  chooseKinds: boolean;
  timeRange: boolean;
};

/** Clears the chosen kinds for one site, or for every site when `site` is null. `since` is Unix seconds. */
export type ClearBrowsingRequest = {
  site: string | null;
  kinds: DataKind[];
  since: number | null;
};

/** How much of the page to capture as a picture. */
export type CaptureMode = "visible" | "fullPage";
/** The capture modes this system can make. */
export type CaptureCapabilities = { visible: boolean; fullPage: boolean };
/** What became of a saved page image: written to a chosen file, shared, or cancelled. */
export type SaveOutcome = "saved" | "shared" | "cancelled";

/** Hands a file the shell made to the user: a save dialog on desktop, the share sheet on mobile. */
export async function saveExportFile(fileName: string, content: Blob): Promise<SaveOutcome> {
  const bytes = new Uint8Array(await content.arrayBuffer());
  let binary = "";
  for (let offset = 0; offset < bytes.length; offset += 0x8000) {
    binary += String.fromCharCode(...bytes.subarray(offset, offset + 0x8000));
  }
  return invoke<SaveOutcome>("save_export_file", { fileName, data: btoa(binary) });
}

/** Find in page, and the other actions on the page in front that a browser's menu offers. */
export const pageTools = {
  find: (query: string) => invoke<FindResult>("find_in_page", { query }),
  findStep: (forward: boolean) => invoke<FindResult>("find_in_page_step", { forward }),
  findClear: () => command("find_in_page_clear"),
  /** Measures the page in front for contrast, tiny text, small targets and hidden content. Read-only. */
  audit: () => invoke<PageAuditReport>("page_audit"),
  /** Outlines one audited element on the page in front; an empty selector takes the outline down. */
  auditHighlight: (selector: string) =>
    invoke<PageAuditHighlight>("page_audit_highlight", { selector }),
  /** Opens the system share sheet (phones and tablets; desktop copies the address instead). */
  share: (url: string, title: string | null) => command("share_page", { url, title }),
  /** Opens the platform's local print flow for the active page. */
  print: () => command("print_page"),
  /** Erases the chosen kinds of data for one site, or for every site when `site` is null, then reloads the open page. */
  clearBrowsingData: (request: ClearBrowsingRequest) =>
    command("clear_browsing_data", {
      site: request.site ?? null,
      kinds: request.kinds,
      since: request.since ?? null,
    }),
  /** What this system can clear, so the sheet offers only options it can honour. */
  clearCapabilities: () => invoke<ClearCapabilities>("clear_capabilities"),
  /** Whether automatic idle clearing is available on this system. */
  autoClearSupported: () => invoke<boolean>("auto_clear_supported"),
  /** Records shell input, which restarts the idle timer of the automatic clear. */
  markActive: () => command("mark_active"),
  /** Tells the shell whether a site is playing media, which holds off the automatic clear. */
  setClearMediaPlaying: (playing: boolean) => command("set_clear_media_playing", { playing }),
  permissions: () => invoke<SitePermissionGrant[]>("site_permissions"),
  setPermission: (site: string, kind: SitePermissionKind, allowed: boolean) =>
    command("set_site_permission", { site, kind, allowed }),
  removePermission: (site: string, kind: SitePermissionKind) =>
    command("remove_site_permission", { site, kind }),
  /** Reads the current page locally without changing it or exposing a page-reachable command. */
  readerExtract: () => invoke<ReaderArticle | null>("reader_extract"),
  /** What this system can capture of the page in front as a picture; full page is iOS only. */
  captureCapabilities: () => invoke<CaptureCapabilities>("page_capture_capabilities"),
  /** Captures the page in front as a PNG, then saves it through a dialog or hands it to the share sheet. */
  saveMediaCandidate: () => invoke<MediaCandidate | null>("save_media_candidate"),
  saveMedia: (candidate: MediaCandidate, page: { url: string; title: string }) =>
    invoke<Download[]>("save_media_confirm", {
      candidate,
      pageUrl: page.url,
      pageTitle: page.title,
    }),
  savePageImage: (url: string, mode: CaptureMode) =>
    invoke<SaveOutcome>("save_page_image", { url, mode }),
};

export interface PreparedTranslation {
  id: string;
  providerName: string;
  model: string | null;
  targetLanguage: string;
  payload: string;
  tokenEstimate: number;
}

export const readerTranslation = {
  prepare: (targetLanguage: string) =>
    invoke<PreparedTranslation>("reader_translate_prepare", { targetLanguage }),
  send: (id: string) => invoke<string>("reader_translate_send", { id }),
  cancel: (id: string) => command("reader_translate_cancel", { id }),
};

/** A word-gloss request ready to show before anything is sent. `payload` is exactly what leaves the device. */
export interface PreparedGloss {
  id: string;
  providerName: string;
  model: string | null;
  payload: string;
  tokenEstimate: number;
}

export const wordGloss = {
  prepare: (word: string, sentence: string, locale: string) =>
    invoke<PreparedGloss>("gloss_prepare", { word, sentence, locale }),
  send: (id: string) => invoke<string>("gloss_send", { id }),
  cancel: (id: string) => command("gloss_cancel", { id }),
};

/** A word saved from the reader: its gloss, the page it came from and its review box (1-5) with the next due time in ms. */
export interface VocabWord {
  id: string;
  word: string;
  gloss: string;
  sourceUrl: string;
  savedAt: number;
  level: number;
  dueAt: number;
}

export const vocabulary = {
  list: () => invoke<VocabWord[]>("vocabulary_list"),
  save: (word: string, gloss: string, sourceUrl: string) =>
    invoke<VocabWord>("vocabulary_save", { word, gloss, sourceUrl }),
  review: (id: string, level: number, dueAt: number) =>
    invoke<VocabWord>("vocabulary_review", { id, level, dueAt }),
  remove: (id: string) => command("vocabulary_remove", { id }),
};

export type RewriteAction = "rewrite" | "shorten" | "fixGrammar" | "translate";
export type RewriteScope = "selection" | "field";
export type RewriteOutcome = "written" | "moved" | "changed" | "unsupported";

export interface PreparedRewrite {
  id: string;
  providerName: string;
  model: string | null;
  action: RewriteAction;
  targetLanguage: string | null;
  scope: RewriteScope;
  editable: boolean;
  payload: string;
  tokenEstimate: number;
}

export type PageTranslateMode = "bilingual" | "replace";

export interface PageTranslatePreview {
  id: string;
  providerName: string;
  model: string | null;
  targetLanguage: string;
  mode: PageTranslateMode;
  units: number;
  chars: number;
  skipped: number;
  payload: string;
  tokenEstimate: number;
}

export interface RewriteResult {
  id: string;
  text: string;
}

/** Rewrites the focused field or page selection. Accept is offered only when `editable`. */
export const assistantRewrite = {
  prepare: (action: RewriteAction, targetLanguage: string | null, customInstruction: string) =>
    invoke<PreparedRewrite>("rewrite_prepare", { action, targetLanguage, customInstruction }),
  send: (id: string) => invoke<RewriteResult>("rewrite_send", { id }),
  apply: (id: string) => invoke<RewriteOutcome>("rewrite_apply", { id }),
  cancel: (id: string) => command("rewrite_cancel", { id }),
};

export interface PageTranslateProgress {
  applied: number;
  done: boolean;
}

export const pageTranslate = {
  prepare: (targetLanguage: string, mode: PageTranslateMode) =>
    invoke<PageTranslatePreview>("page_translate_prepare", { targetLanguage, mode }),
  send: (id: string) => invoke<PageTranslateProgress>("page_translate_send", { id }),
  update: () => invoke<PageTranslateProgress>("page_translate_update"),
  stop: () => command("page_translate_stop"),
  setExcludedSite: (site: string, excluded: boolean) =>
    command("set_page_translate_excluded_site", { site, excluded }),
};

export interface VideoSubtitlePreview {
  id: string;
  providerName: string;
  model: string | null;
  cues: number;
  chars: number;
  redacted: number;
  payload: string;
}

export const videoSubtitles = {
  prepare: (targetLanguage: string) =>
    invoke<VideoSubtitlePreview>("video_subtitles_prepare", { targetLanguage }),
  send: (id: string) => invoke<number>("video_subtitles_send", { id }),
  update: () => invoke<PageTranslateProgress>("video_subtitles_update"),
  cancel: (id: string) => command("video_subtitles_cancel", { id }),
  stop: () => command("video_subtitles_stop"),
};

export type PageScroll =
  | "down"
  | "up"
  | "left"
  | "right"
  | "halfDown"
  | "halfUp"
  | "pageDown"
  | "pageUp"
  | "top"
  | "bottom";

/** A menu item the shell asks the desktop menu bar to show, with the keys that run it. */
export interface MenuShortcut {
  id: string;
  label: string;
  group: string;
  accelerator: string | null;
}

/** Desktop keyboard control: the page in front, the keyboard's owner and the menu bar's accelerators. */
export const keyboard = {
  scroll: (scroll: PageScroll) => command("page_scroll", { scroll }),
  /** Gives the keyboard to the page in front, or to the shell so its shortcuts see every key. */
  focus: (target: "page" | "shell") => command("focus_keyboard", { target }),
  setMenuShortcuts: (shortcuts: MenuShortcut[]) => command("set_menu_shortcuts", { shortcuts }),
  onMenuAction: (handler: (id: string) => void): Promise<UnlistenFn> =>
    listen<string>("menu:action", (event) => handler(event.payload)),
};

export interface ImportPreview {
  bookmarks: number;
  history: number;
  passwords: number;
  passwordSites: number;
  /** Saved passwords the browser itself locks; only its own export can bring them. */
  unreadablePasswords: number;
  searchEngine: SearchEngine | null;
  recipes: { recipeId: string; name: string; site: string }[];
  sites: { site: string; name: string }[];
}

export interface ImportChoices {
  recipes: string[];
  sites: string[];
  history: boolean;
  searchEngine: boolean;
  passwords: boolean;
}

export interface ImportResult {
  recipes: number;
  favorites: number;
  history: number;
  searchEngine: boolean;
  passwords: number;
}

/** A browser found on this computer, with the profiles that hold data. */
export interface FolderChoice {
  id: string;
  name: string;
  /** Where the browser keeps its folder, as people write it (`~/Library/...`). */
  hint: string;
}

export interface DetectedBrowser {
  id: string;
  name: string;
  profiles: { id: string; name: string }[];
}

/** Bringing in what another browser held. Passwords never come back from Rust in a preview. */
export const importer = {
  /** Browsers this app can read directly; empty on iOS and in the stores' sandboxes. */
  browsers: () => invoke<DetectedBrowser[]>("import_browsers"),
  /** Reads one profile of a detected browser; the OS may ask to allow its saved passwords. */
  readBrowser: (browser: string, profile: string) =>
    invoke<ImportPreview>("import_from_browser", { browser, profile }),
  /** Browsers whose folder can be chosen, with where each keeps it; empty on mobile. */
  folderChoices: () => invoke<FolderChoice[]>("import_folder_choices"),
  /** Opens the system's folder picker at the browser's folder; null when it is dismissed. */
  readFolder: (browser: string) => invoke<ImportPreview | null>("import_from_folder", { browser }),
  /** Sends one exported file's text; answers with everything read so far. */
  read: (text: string) => invoke<ImportPreview>("import_read", { text }),
  cancel: () => command("import_cancel"),
  apply: (choices: ImportChoices) => invoke<ImportResult>("import_apply", { choices }),
};

/** A saved login without its password. */
export interface VaultLogin {
  id: string;
  site: string;
  origin: string;
  name: string;
  username: string;
  hasTotp: boolean;
}

/** A one-time code and the seconds until it changes. The authenticator key never reaches the shell. */
export interface VaultCode {
  code: string;
  remaining: number;
}

/** What the add and edit forms send. `password` and `totp` are `null` when left empty: kept on edit, none on add. */
export interface VaultLoginForm {
  url: string;
  username: string;
  password: string | null;
  totp: string | null;
}

export interface PasswordOptions {
  length: number;
  lowercase: boolean;
  uppercase: boolean;
  digits: boolean;
  symbols: boolean;
}

export interface VaultFilled {
  username: boolean;
  password: boolean;
}

/** The vault of imported logins. Everything but `countForPage` needs an unlock by the device owner. */
export const vault = {
  /** Asks for Face ID, a fingerprint or the device passcode; `false` when they declined. */
  unlock: (reason: string) => invoke<boolean>("vault_unlock", { reason }),
  lock: () => command("vault_lock"),
  list: () => invoke<VaultLogin[]>("vault_list"),
  /** How many logins are saved for the page's site; a number only, no unlock. */
  countForPage: (url: string) => invoke<number>("vault_count_for_page", { url }),
  matches: (url: string) => invoke<VaultLogin[]>("vault_matches", { url }),
  reveal: (id: string) => invoke<string>("vault_reveal", { id }),
  remove: (id: string) => command("vault_delete", { id }),
  clear: () => command("vault_clear"),
  /** Puts the login in the page's username and password fields; submits nothing. */
  fill: (id: string, url: string) => invoke<VaultFilled>("vault_fill", { id, url }),
  /** Saves a login typed in; returns its id. A login for the same site and username is refused. */
  addLogin: (login: VaultLoginForm) => invoke<string>("vault_add_login", { login }),
  updateLogin: (id: string, login: VaultLoginForm) => command("vault_update_login", { id, login }),
  /** A new password from the system random source, made with the owner check already open. */
  generatePassword: (options: PasswordOptions) =>
    invoke<string>("vault_generate_password", { options }),
  /** The current one-time code of a login that has an authenticator key. */
  totpCode: (id: string) => invoke<VaultCode>("vault_totp_code", { id }),
};

/** What a form field asks for; the value is filled in Rust from the saved identity. */
export type IdentityKind =
  | "firstName"
  | "lastName"
  | "name"
  | "email"
  | "phone"
  | "company"
  | "address1"
  | "address2"
  | "city"
  | "region"
  | "postal"
  | "country";

/** A saved set of personal details for filling forms. Card numbers and passwords are never part of it. */
export interface Identity {
  id: string;
  label: string;
  firstName: string;
  lastName: string;
  email: string;
  phone: string;
  company: string;
  address1: string;
  address2: string;
  city: string;
  region: string;
  postal: string;
  country: string;
}

/** One field of the page's form, in page order. */
export interface IdentityFormField {
  index: number;
  kind: IdentityKind;
  label: string;
}

/** A field the person chose to fill, by its index in `identity.detect`. */
export interface IdentityPick {
  index: number;
  kind: IdentityKind;
}

/** Saved identities. Listing and saving need the device-owner unlock; `sample` is random and stores nothing. */
export const identity = {
  list: () => invoke<Identity[]>("identity_list"),
  save: (saved: Identity) => command("identity_save", { identity: saved }),
  remove: (id: string) => command("identity_delete", { id }),
  sample: () => invoke<Identity>("identity_sample"),
  /** The fields of the form in front of the person on `url`; empty when the page has no form. */
  detect: (url: string) => invoke<IdentityFormField[]>("identity_detect", { url }),
  /** Fills the picked fields on `url`; returns how many were written. Fields that hold text are left alone. */
  fill: (url: string, saved: Identity, picks: IdentityPick[]) =>
    invoke<number>("identity_fill", { url, identity: saved, picks }),
};

/** A text snippet. Its text may hold `{date}`, `{time}` and `{cursor}`. */
export interface Snippet {
  id: string;
  name: string;
  /** A typed trigger such as `;sig`, or absent when the snippet is only offered in Page tools. */
  trigger?: string;
  text: string;
}

export interface SnippetSettings {
  snippets: Snippet[];
  /** Whether typed triggers are on everywhere; a site may override it. */
  triggers: boolean;
  triggerSites: Record<string, boolean>;
}

/** Snippets and their typed triggers. Snippet text never reaches a site; a trigger only expands in its field. */
/** What came of inserting a snippet; `SnippetInsert` in Rust. */
export type SnippetInsert = "inserted" | "noField" | "unsupportedPage";

export const snippets = {
  settings: () => invoke<SnippetSettings>("snippet_settings"),
  save: (snippet: Snippet) => invoke<Snippet>("snippet_save", { snippet }),
  remove: (id: string) => command("snippet_delete", { id }),
  setTriggers: (enabled: boolean) => command("snippet_set_triggers", { enabled }),
  /** `enabled` of `null` removes the site's override so the global switch applies again. */
  setTriggerSite: (site: string, enabled: boolean | null) =>
    command("snippet_set_trigger_site", { site, enabled }),
  /** Inserts into the focused field of the page at `url`; false when no eligible field has focus. */
  insert: (url: string, id: string) => invoke<SnippetInsert>("snippet_insert", { url, id }),
};

export type DownloadKind = "image" | "video" | "audio" | "document" | "archive" | "other";
export type DownloadStatus = "queued" | "downloading" | "paused" | "done" | "failed" | "cancelled";

export type PdfAiAction = "ask" | "summarise" | "translate";
export interface PdfAiPreview {
  id: string;
  providerName: string;
  model: string | null;
  pages: number;
  chars: number;
  tokenEstimate: number;
  payload: string;
}

/** One file being fetched, or fetched. */
export interface Download {
  id: string;
  url: string;
  fileName: string;
  /** Where the finished file is, or will be. */
  path: string | null;
  kind: DownloadKind;
  status: DownloadStatus;
  received: number;
  total: number | null;
  /** Bytes per second while downloading. */
  speed: number;
  /** Whether pausing keeps what has arrived. */
  resumable: boolean;
  error: string | null;
  site: string;
  addedAt: number;
  finishedAt: number | null;
  /** Started in incognito: never saved, gone when incognito ends. */
  private: boolean;
}

/** A rule renames and routes the files it matches; the first enabled match wins. */
export interface DownloadRule {
  id: string;
  name: string;
  enabled: boolean;
  /** The site or a parent domain of it. */
  host: string | null;
  /** Empty means any kind. */
  kinds: DownloadKind[];
  /** A regular expression the address must contain a match for. */
  regex: string | null;
  mask: string | null;
  /** A subfolder of the download folder; naming tokens work here too. */
  folder: string | null;
}

export interface DownloadSettings {
  /** The downloads button on the floating button's fan. */
  button: boolean;
  mask: string;
  /** Connections per large file, 1 to 8. */
  segments: number;
  /** Where files go; null is the device's downloads folder. */
  folder: string | null;
  rules: DownloadRule[];
}

export interface DownloadsSnapshot {
  settings: DownloadSettings;
  downloads: Download[];
  defaultFolder: string;
}

/** One address to download. */
export interface DownloadRequest {
  url: string;
  label?: string;
  kind?: DownloadKind;
  pageUrl?: string;
  pageTitle?: string;
}

export interface MediaCandidate {
  url: string;
  host: string;
  kind: string;
  size: number | null;
  label: string;
}
/** A link, image, video or audio found on the page in front. */
export interface FoundMedia {
  url: string;
  kind: DownloadKind;
  label: string;
  width: number;
  height: number;
}

export interface SniffedPage {
  page: { url: string; title: string };
  items: FoundMedia[];
}

export type DownloadPreview =
  | { kind: "image"; dataUri: string }
  | { kind: "text"; text: string }
  | { kind: "pdf"; data: string }
  | { kind: "none" };

/** The download manager. Everything runs in Rust; the shell asks and listens. */
export const downloads = {
  state: () => invoke<DownloadsSnapshot>("downloads_state"),
  setSettings: (settings: DownloadSettings) =>
    invoke<DownloadSettings>("downloads_set_settings", { settings }),
  add: (requests: DownloadRequest[]) => invoke<Download[]>("downloads_add", { requests }),
  /** One address per line; `[001-020]` in an address stands for the whole range. */
  addText: (text: string, page?: { url: string; title: string }) =>
    invoke<Download[]>("downloads_add_text", {
      text,
      pageUrl: page?.url ?? null,
      pageTitle: page?.title ?? null,
    }),
  pause: (id: string) => command("downloads_pause", { id }),
  resume: (id: string) => command("downloads_resume", { id }),
  cancel: (id: string) => command("downloads_cancel", { id }),
  remove: (id: string) => command("downloads_remove", { id }),
  clearFinished: () => command("downloads_clear_finished"),
  open: (id: string) => command("downloads_open", { id }),
  reveal: (id: string) => command("downloads_reveal", { id }),
  preview: (id: string) => invoke<DownloadPreview>("downloads_preview", { id }),
  pdfMerge: (ids: string[]) => invoke<string[]>("downloads_pdf_merge", { ids }),
  pdfExtract: (id: string, pages: number[]) =>
    invoke<string>("downloads_pdf_extract", { id, pages }),
  pdfSplit: (id: string) => invoke<string[]>("downloads_pdf_split", { id }),
  pdfSign: (id: string, page: number, x: number, y: number, width: number, signature: string) =>
    invoke<string>("downloads_pdf_sign", { id, page, x, y, width, signature }),
  pdfAiPrepare: (id: string, action: PdfAiAction, request: string) =>
    invoke<PdfAiPreview>("pdf_ai_prepare", { id, action, request }),
  pdfAiSend: (id: string) => invoke<string>("pdf_ai_send", { id }),
  pdfAiCancel: (id: string) => command("pdf_ai_cancel", { id }),
  /** A small picture of an image address, or null when it is not a small image. */
  thumbnail: (url: string, pageUrl?: string) =>
    invoke<string | null>("downloads_thumbnail", { url, pageUrl: pageUrl ?? null }),
  /** Lists what the page in front offers to download. */
  sniff: () => invoke<SniffedPage>("downloads_sniff"),
  saveMediaCandidate: () => invoke<MediaCandidate | null>("save_media_candidate"),
  saveMedia: (candidate: MediaCandidate, page: { url: string; title: string }) =>
    invoke<Download[]>("save_media_confirm", {
      candidate,
      pageUrl: page.url,
      pageTitle: page.title,
    }),
  onChanged: (handler: (download: Download) => void): Promise<UnlistenFn> =>
    listen<Download>("downloads:changed", (event) => handler(event.payload)),
  /** Rust could not write the saved list; the payload says so in words. */
  onSaveFailed: (handler: (message: string) => void): Promise<UnlistenFn> =>
    listen<string>("downloads:save-failed", (event) => handler(event.payload)),
};

async function command(name: string, args?: Record<string, unknown>): Promise<void> {
  await invoke(name, args);
}

let startupRequest: Promise<Startup> | null = null;

/** Asks for the startup state now, so the answer is on its way while the shell renders. */
export function prefetchStartup(): void {
  startupRequest ??= invoke<Startup>("get_state");
}

/** A mail, phone or SMS link as Rust has checked it; `url` is the canonical form that opens. */
export interface SystemLink {
  kind: "mail" | "phone" | "sms";
  to: string[];
  cc: string[];
  bcc: string[];
  subject: string;
  body: string;
  url: string;
}

export const library = {
  /** The startup state: the one `prefetchStartup` asked for, if it is still unclaimed. */
  getState: (): Promise<Startup> => {
    const request = startupRequest ?? invoke<Startup>("get_state");
    startupRequest = null;
    return request;
  },
  setFavorites: (favorites: FavoriteInput[], reason = "") =>
    invoke<Favorite[] | null>("set_favorites", { favorites, reason }),
  setFolders: (folders: Folder[]) => invoke<Folder[]>("set_folders", { folders }),
  /** Adds a recipe's site to the favorites, or removes the site's favorites. */
  setSiteFavorite: (recipeId: string, favorite: boolean) =>
    invoke<Favorite[]>("set_site_favorite", { recipeId, favorite }),
  icons: () => invoke<Record<string, string>>("get_icons"),
  refreshIcons: (urls: string[]) => invoke<Record<string, string>>("refresh_icons", { urls }),
  setLastUrl: (url: string, back: string[]) => command("set_last_url", { url, back }),
  completeOnboarding: () => command("complete_onboarding"),
  resetOnboarding: () => command("reset_onboarding"),
  /** Opens an https address in the system browser; for links in the shell's own UI. */
  openExternal: (url: string) => command("open_external", { url }),
  setTheme: (theme: Theme) => command("set_theme", { theme }),
  /** Remembers the language the user picked; null puts the app back on the device's language. */
  setLocale: (locale: string | null) => command("set_locale", { locale }),
  setSearchEngine: (engine: SearchEngine) => command("set_search_engine", { engine }),
  setCustomSearchEngines: (engines: CustomSearchEngine[]) =>
    command("set_custom_search_engines", { engines }),
  setActiveCustomSearchEngine: (nickname: string | null) =>
    command("set_active_custom_search_engine", { nickname }),
  /** Applies from the next launch; see `start_url` in Rust. */
  setStartPage: (startPage: StartPage) => command("set_start_page", { startPage }),
  setCommandBarMode: (mode: InputMode) => command("set_command_bar_mode", { mode }),
  /** Persists the tools the command sheet shows inline; the rest sit behind its More popup. */
  setSheetTools: (tools: SheetTool[]) => command("set_sheet_tools", { tools }),
  /** Persists the choice and reloads the open page under it; see `set_ad_block` in Rust. */
  setAdBlock: (enabled: boolean) => invoke<boolean>("set_ad_block", { enabled }),
  /** Persists the choice; pages opened afterwards use it. */
  setBlockPopups: (enabled: boolean) => command("set_block_popups", { enabled }),
  /** Saves the per-profile HTTP consent preference. */
  setAskBeforeHttp: (enabled: boolean) => command("set_ask_before_http", { enabled }),
  httpRequestNeedsApproval: (url: string) =>
    invoke<boolean>("http_request_needs_approval", { url }),
  allowHttpRequest: (session: string, url: string, remember: boolean) =>
    command("allow_http_request", { session, url, remember }),
  setPreloadFavorites: (enabled: boolean) => command("set_preload_favorites", { enabled }),
  setSystemLinks: (enabled: boolean) => command("set_system_links", { enabled }),
  setSystemLinkDisabledSite: (site: string, disabled: boolean) =>
    invoke<string[]>("set_system_link_disabled_site", { site, disabled }),
  /** The link as Rust checked it for the confirmation, or null when it is not one to hand off. */
  systemLinkPrompt: (site: string, url: string) =>
    invoke<SystemLink | null>("system_link_prompt", { site, url }),
  systemLinkOpen: (site: string, url: string) => command("system_link_open", { site, url }),
  /** The recipes with their toggles, from the normal choices or the incognito ones. */
  getSites: (incognito: boolean) => invoke<SiteSettings[]>("get_sites", { incognito }),
  /**
   * Saves the setting (a switch's boolean or a choice id) in the normal or the incognito set; the
   * open page reloads under it only when that set is the one in play. See `set_site_option` in
   * Rust.
   */
  setSiteOption: (recipeId: string, optionId: string, value: OptionValue, incognito: boolean) =>
    command("set_site_option", { recipeId, optionId, value, incognito }),
  /** Stores private words locally for one explicitly chosen text-aware rule. */
  setLocalMuteWords: (recipeId: string, ruleId: string, enabled: boolean, words: string[]) =>
    command("set_local_mute_words", { recipeId, ruleId, enabled, words }),
  /** Replaces one `blockList` rule's blocked and allowed accounts; a rule left with neither is removed. */
  setLocalBlockList: (
    recipeId: string,
    ruleId: string,
    blocked: BlockedAccount[],
    allowed: BlockedAccount[],
  ) => command("set_local_block_list", { recipeId, ruleId, blocked, allowed }),
  /** The reader's lists for one recipe as block-list file text. Local only. */
  exportLocalBlockLists: (recipeId: string) => invoke<string>("export_block_lists", { recipeId }),
  /** Merges a block-list file into one recipe's lists; returns each rule's lists after the merge. */
  importLocalBlockLists: (recipeId: string, text: string) =>
    invoke<Partial<Record<string, Pick<BlockListSettings, "blocked" | "allowed">>>>(
      "import_block_lists",
      { recipeId, text },
    ),
  getFocusModes: () => invoke<FocusMode[]>("get_focus_modes"),
  saveFocusMode: (id: string | null, name: string, options: FocusModeOptions) =>
    invoke<FocusMode[]>("save_focus_mode", { id, name, options }),
  removeFocusMode: (id: string) => invoke<FocusMode[]>("remove_focus_mode", { id }),
  /** Counts what the rules that expect a match find on a page that finished loading. Local only. */
  observeRuleHealth: (session: string) => command("recipes_observe_rule_health", { session }),
  /** Stops one rule from running without editing its recipe. */
  disableRule: (recipeId: string, ruleId: string) =>
    command("recipes_disable_rule", { recipeId, ruleId }),
  enableRule: (recipeId: string, ruleId: string) =>
    command("recipes_enable_rule", { recipeId, ruleId }),
  /** Hides a stale warning until the rule matches again. */
  dismissRuleHealth: (recipeId: string, ruleId: string, scopeIndex: number) =>
    command("recipes_dismiss_rule_health", { recipeId, ruleId, scope: scopeIndex }),
  /** Puts back the rule the last accepted repair replaced. */
  undoRuleRepair: (recipeId: string, ruleId: string) =>
    command("recipes_undo_rule_repair", { recipeId, ruleId }),
  /** Lets a site's media keep playing while hidden or in the background; every site pauses by default. */
  setSiteBackgroundMedia: (site: string, enabled: boolean) =>
    command("set_site_background_media", { site, enabled }),
  /** Lets a site's videos open in a picture-in-picture window; off for every site by default. */
  setSitePictureInPicture: (site: string, enabled: boolean) =>
    command("set_site_picture_in_picture", { site, enabled }),
  /** Asks a site for its desktop page; off for every site by default. */
  setSiteDesktop: (site: string, enabled: boolean) =>
    command("set_site_desktop", { site, enabled }),
  /** Turns ad and tracker blocking off for one registrable domain. */
  setPageTranslateExcludedSite: (site: string, excluded: boolean) =>
    command("set_page_translate_excluded_site", { site, excluded }),
  setCookieNotices: (enabled: boolean) => command("set_cookie_notices", { enabled }),
  /** Applies one optional filter category to the active profile; disabling adult filters asks the owner. */
  setBlockCategory: (category: BlockCategory, enabled: boolean, reason: string) =>
    invoke<boolean>("set_block_category", { category, enabled, reason }),
  /** What a text of the reader's own filter rules would become, without saving it. */
  checkUserFilters: (text: string) => invoke<UserFiltersReport>("check_user_filters", { text }),
  /** The reader's own filter rules as written. */
  getUserFilters: () => invoke<string>("get_user_filters"),
  /** Saves the reader's own filter rules and applies them to open pages. */
  setUserFilters: (text: string) => invoke<UserFiltersReport>("set_user_filters", { text }),
  /** What a Stylus UserCSS style would become as a recipe of the reader's own, without saving it. */
  usercssConvert: (text: string) => invoke<UserCssConversion>("usercss_convert", { text }),
  /** Converts a local .user.js to a personal script recipe preview. */
  userscriptConvert: (text: string) => invoke<UserScriptConversion>("userscript_convert", { text }),
  userscriptReviewPrepare: (importId: string) =>
    invoke<PreparedUserscriptReview>("userscript_review_prepare", { importId }),
  userscriptReviewSend: (id: string) => invoke<string>("userscript_review_send", { id }),
  userscriptReviewCancel: (id: string) => invoke<null>("userscript_review_cancel", { id }),
  usercssAiPrepare: (text: string) => invoke<PreparedUserCss>("usercss_ai_prepare", { text }),
  usercssAiSend: (id: string) => invoke<UserCssProposal>("usercss_ai_send", { id }),
  usercssAiCancel: (id: string) => invoke<null>("usercss_ai_cancel", { id }),
  /** Saves a converted UserCSS recipe as the reader's own and returns its id. */
  usercssSave: (recipe: Record<string, unknown>) => invoke<string>("usercss_save", { recipe }),
  setAdBlockDisabledSite: (site: string, disabled: boolean) =>
    invoke<boolean>("set_ad_block_disabled_site", { site, disabled }),
  setAssistantRewrite: (enabled: boolean) => command("set_assistant_rewrite", { enabled }),
  setAssistantRewriteDisabledSite: (site: string, disabled: boolean) =>
    command("set_assistant_rewrite_disabled_site", { site, disabled }),
  /** Saves one site's video controls choice; an empty choice returns the site to the shared one. */
  setSiteVideoControls: (site: string, video: SiteVideo) =>
    command("set_site_video_controls", { site, video }),
  setBottomMargin: (pixels: number) => command("set_bottom_margin", { pixels }),
  /** Saves one site's dark mode choice; an empty choice returns the site to the shared one. */
  setSiteDarkMode: (site: string, dark: SiteDark) => command("set_site_dark_mode", { site, dark }),
  /** Saves one site's grayscale choice; `null` returns the site to the global switch. */
  setSiteGrayscale: (site: string, mode: "on" | "off" | null) =>
    command("set_site_grayscale", { site, mode }),
  /** Saves one site's autoplay choice; `null` returns the site to the global choice. */
  setSiteAutoplay: (site: string, mode: AutoplayMode | null) =>
    command("set_site_autoplay", { site, mode }),
  setAutoplay: (mode: AutoplayMode) => command("set_autoplay", { mode }),
  /** Saves one site's hover preview choice; `null` returns the site to the global choice. */
  setSiteHoverPreview: (site: string, mode: HoverPreviewMode | null) =>
    command("set_site_hover_preview", { site, mode }),
  setHoverPreview: (mode: HoverPreviewMode) => command("set_hover_preview", { mode }),
  /** Saves one site's Global Privacy Control choice; `null` returns the site to the global choice. */
  setSiteGpc: (site: string, mode: GpcMode | null) => command("set_site_gpc", { site, mode }),
  setGpc: (mode: GpcMode) => command("set_gpc", { mode }),
  setSiteBottomMargin: (recipeId: string, pixels: number | null) =>
    command("set_site_bottom_margin", { recipeId, pixels }),
  /** The margin that applies to this page: its site's own, else the shared one. */
  bottomMarginFor: (url: string) => invoke<number>("bottom_margin_for", { url }),
  /**
   * Opens the page natively as a new session, with the recipe script attached, and shows it unless
   * `background` is true. Earlier sessions stay open; see `open_site` in Rust.
   */
  openSite: (session: string, url: string, rect: Rect, background = false, favoriteId?: string) =>
    command("open_site", { session, url, rect, background, favoriteId }),
  /**
   * Takes over the page Rust opened at launch and re-announces its state; its rectangle is the one
   * `setRect` keeps. If that page is gone, opens `url` in `rect` instead; see `adopt_boot_session`
   * in Rust.
   */
  adoptBootSession: (session: string, url: string, rect: Rect) =>
    command("adopt_boot_session", { session, url, rect }),
  /** Remembers a typed address and returns the history, newest first. */
  addHistory: (url: string) => invoke<string[]>("add_history", { url }),
  /** Forgets one typed address and returns the history that remains, newest first. */
  removeHistory: (url: string) => invoke<string[]>("remove_history", { url }),
  /** Forgets the typed addresses and the remembered last page. */
  clearHistory: () => command("clear_history"),
  forgetProfileData: () => command("forget_profile_data"),
  setForgetKeepSites: (sites: string[]) => invoke<string[]>("set_forget_keep_sites", { sites }),
  setForgetOnExit: (enabled: boolean) => invoke<boolean>("set_forget_on_exit", { enabled }),
  /** Saves the idle minutes before the profile's cache is cleared; 0 turns it off. Returns the saved value. */
  setAutoClearIdleMinutes: (minutes: number) =>
    invoke<number>("set_auto_clear_idle_minutes", { minutes }),
  /** Saves a page among the bookmarks; returns them (unchanged while incognito). */
  setBookmark: (url: string, title: string, folder?: string) =>
    invoke<Bookmarks>("set_bookmark", { url, title, folder }),
  removeBookmark: (url: string) => invoke<Bookmarks>("remove_bookmark", { url }),
  /** Files a bookmark in a folder, or takes it out of its folder when `folder` is absent. */
  moveBookmark: (url: string, folder?: string) =>
    invoke<Bookmarks>("move_bookmark", { url, folder }),
  addBookmarkFolder: (name: string) => invoke<Bookmarks>("add_bookmark_folder", { name }),
  renameBookmarkFolder: (from: string, to: string) =>
    invoke<Bookmarks>("rename_bookmark_folder", { from, to }),
  removeBookmarkFolder: (name: string) => invoke<Bookmarks>("remove_bookmark_folder", { name }),
  setBackButton: (enabled: boolean) => command("set_back_button", { enabled }),
  setColorPicker: (enabled: boolean) => command("set_color_picker", { enabled }),
  setTechDetector: (enabled: boolean) => command("set_tech_detector", { enabled }),
  setReferenceOverlay: (enabled: boolean) => command("set_reference_overlay", { enabled }),
  setCollectorsButton: (enabled: boolean) => command("set_collectors_button", { enabled }),
  setBookmarkButton: (enabled: boolean) => command("set_bookmark_button", { enabled }),
  setReloadButton: (enabled: boolean) => command("set_reload_button", { enabled }),
  setCountDownloads: (enabled: boolean) => command("set_count_downloads", { enabled }),
  setFanButtonHidden: (button: FanButtonKey, hidden: boolean) =>
    command("set_fan_button_hidden", { button, hidden }),
  setAccessibility: (accessibility: Accessibility) =>
    command("set_accessibility", { accessibility }),
  setVideoControls: (videoControls: VideoControls) =>
    command("set_video_controls", { videoControls }),
  /** The video panel's names in the language shown, for the pages' screen readers. */
  setVideoPanelLabels: (labels: VideoPanelLabels) => command("set_video_panel_labels", { labels }),
  setDarkMode: (darkMode: DarkMode) => command("set_dark_mode", { darkMode }),
  setGrayscale: (grayscale: Grayscale) => command("set_grayscale", { grayscale }),
  setPageZoom: (site: string, percent: number) => command("set_page_zoom", { site, percent }),
};

export interface SectionUsage {
  /** `/` for the site's root, `*` for anything unrecognised, else `/` and the first path segment. */
  section: string;
  seconds: number;
}

export interface SiteUsage {
  host: string;
  /** The installed recipe's name for the site, when there is one. */
  name: string | null;
  seconds: number;
  sections: SectionUsage[];
}

export interface UsageReport {
  totalSeconds: number;
  /** Busiest first. */
  sites: SiteUsage[];
}

/** Time on sites, kept in `usage.json` on this device; see `usage.rs`. */
export const usage = {
  record: (day: string, host: string, section: string, seconds: number) =>
    command("record_usage", { day, host, section, seconds }),
  report: (today: string, days: number) => invoke<UsageReport>("get_usage", { today, days }),
  clear: () => command("clear_usage"),
};

export interface FocusStatus {
  active: boolean;
  remainingSeconds: number;
  noEarlyExit: boolean;
  allowedSites: string[];
}

export interface FocusRequest {
  durationSeconds: number;
  allowedSites: string[];
  noEarlyExit: boolean;
}

/** A focus session: device-wide, held in `usage.json`; see `focus_session.rs`. */
export const focusSession = {
  get: () => invoke<FocusStatus>("get_focus_session"),
  start: (request: FocusRequest) => invoke<FocusStatus>("start_focus_session", { request }),
  end: () => invoke<FocusStatus>("end_focus_session"),
  permits: (url: string) => invoke<boolean>("focus_session_permits", { url }),
};

export const ai = {
  state: () => invoke<AiState>("ai_state"),
  saveProvider: (provider: ProviderInput) => invoke<Provider>("ai_save_provider", { provider }),
  deleteProvider: (id: string) => command("ai_delete_provider", { id }),
  /** The only place a key leaves the shell: straight to Rust and the Keychain, once. */
  setKey: (id: string, key: string) => command("ai_set_key", { id, key }),
  removeKey: (id: string) => command("ai_remove_key", { id }),
  setActive: (id: string | null) => command("ai_set_active", { id }),
  /** Asks the provider for its models; proves the key works. */
  test: (id: string) => invoke<string[]>("ai_test", { id }),
};

/** The owner check behind locked favorites; see favorite_lock_commands.rs. */
export const favoriteLock = {
  /** Whether the page must stay covered until the owner check passes. */
  status: (session: string) => invoke<boolean>("favorite_lock_status", { session }),
  unlock: (session: string, reason: string) =>
    invoke<boolean>("favorite_lock_unlock", { session, reason }),
  leave: () => command("favorite_lock_leave"),
  resume: () => command("favorite_lock_resume"),
};

export const siteView = {
  activate: (session: string) => command("plugin:siteview|activate", { request: { session } }),
  close: (session: string) => command("plugin:siteview|close", { request: { session } }),
  setRect: (rect: Rect) => command("plugin:siteview|set_rect", { request: { rect } }),
  /** Divides the page area into windows; an empty list puts one page back over all of it. */
  setLayout: (panes: { session: string; rect: Rect }[]) =>
    command("plugin:siteview|set_layout", { request: { panes } }),
  setInteractiveRegions: (regions: Rect[], dragRegion?: Rect) =>
    command("plugin:siteview|set_interactive_regions", { request: { regions, dragRegion } }),
  setColorScheme: (scheme: Theme) =>
    command("plugin:siteview|set_color_scheme", { request: { scheme } }),
  /** A page of the shell's own (a new tab) covers the page in front: its media is held. */
  setCovered: (covered: boolean) =>
    command("plugin:siteview|set_covered", { request: { covered } }),
  goBack: () => command("plugin:siteview|go_back"),
  goForward: () => command("plugin:siteview|go_forward"),
  reload: () => command("plugin:siteview|reload"),
  /** Forgets the address that did not load, so that Reload is for the page again. */
  dismissFailure: () => command("plugin:siteview|dismiss_failure"),
  stop: () => command("plugin:siteview|stop"),
  /** A local notification for a hidden session. The text is the app's own, never page text. */
  notify: (session: string, title: string, body: string) =>
    command("plugin:siteview|notify", { request: { session, title, body } }),
  onState: (handler: (state: SiteViewState) => void): Promise<UnlistenFn> =>
    listen<SiteViewState>("siteview:state", (event) => handler(event.payload)),
  onHttpRequest: (handler: (request: HttpRequest) => void): Promise<UnlistenFn> =>
    listen<HttpRequest>("siteview:http-request", (event) => handler(event.payload)),
  /** A session the native side dropped by itself, for example after its web process died. */
  onClosed: (handler: (session: string) => void): Promise<UnlistenFn> =>
    listen<string>("siteview:closed", (event) => handler(event.payload)),
  /** The OS asked the app to give memory back. */
  onMemoryWarning: (handler: () => void): Promise<UnlistenFn> => listen("siteview:memory", handler),
  /** The shell should look for a note a shortcut intent left: one was just written, or the app became active (iOS). */
  onShortcutNote: (handler: () => void): Promise<UnlistenFn> =>
    listen("siteview:shortcut-note", handler),
  /** The user tapped a notification; the payload is the session it was raised for. */
  onNotificationTap: (handler: (session: string) => void): Promise<UnlistenFn> =>
    listen<string>("siteview:notification-tap", (event) => handler(event.payload)),
  /** The person clicked in another window; the payload is its session. */
  onFocus: (handler: (session: string) => void): Promise<UnlistenFn> =>
    listen<string>("siteview:focus", (event) => handler(event.payload)),
  /**
   * Windows: pictures of the pages an overlay hides, to draw where the pages were. Empty once the
   * pages are back.
   */
  onBackdrop: (handler: (shots: PageShot[]) => void): Promise<UnlistenFn> =>
    listen<PageShot[]>("siteview:backdrop", (event) => handler(event.payload)),
  /**
   * Windows: whether the pictures of the pages are on view, because an overlay hides the pages
   * (`true`), or only behind a page in front (`false`), where they must stay out of its holes.
   */
  onBackdropExposed: (handler: (exposed: boolean) => void): Promise<UnlistenFn> =>
    listen<boolean>("siteview:backdrop-exposed", (event) => handler(event.payload)),
  /** A pop-up or redirect the page made on its own was dropped; the payload is the host it wanted. */
  onPopupBlocked: (handler: (host: string) => void): Promise<UnlistenFn> =>
    listen<string>("siteview:popup-blocked", (event) => handler(event.payload)),
  /** A page tried to open a mail, phone or SMS link; the payload names the session, site and link. */
  onSystemLink: (
    handler: (request: { session: string; site: string; url: string }) => void,
  ): Promise<UnlistenFn> =>
    listen<{ session: string; site: string; url: string }>("siteview:system-link", (event) =>
      handler(event.payload),
    ),
  /** A failure no session owns (a rule list that would not compile). */
  onError: (handler: (message: string) => void): Promise<UnlistenFn> =>
    listen<string>("siteview:error", (event) => handler(event.payload)),
  /** A failure a page's load or navigation ran into, with the session that owns it. */
  onSessionError: (handler: (error: SiteViewSessionError) => void): Promise<UnlistenFn> =>
    listen<SiteViewSessionError>("siteview:session-error", (event) => handler(event.payload)),
  /** A top-level page response that the mobile web view cannot display. */
  onDownloadRequested: (
    handler: (request: {
      session: string;
      url: string;
      pageUrl: string;
      pageTitle: string | null;
    }) => void,
  ): Promise<UnlistenFn> =>
    listen<{ session: string; url: string; pageUrl: string; pageTitle: string | null }>(
      "siteview:download-requested",
      (event) => handler(event.payload),
    ),
  onPermissionDecision: (
    handler: (decision: SitePermissionDecision) => void,
  ): Promise<UnlistenFn> =>
    listen<SitePermissionDecision>("siteview:permission-decision", (event) =>
      handler(event.payload),
    ),
};

/** A favorite or focus mode the system's shortcut list may show: its id and a short name. */
export interface ShortcutItem {
  id: string;
  name: string;
}

/** What a system shortcut asked the app to do, read from a file only the app and its intents write. */
export interface PendingShortcut {
  kind: "favorite" | "focus";
  id: string;
}

/** Data for a bounded, user-confirmed favorite shortcut on Android. */
export interface PinFavoriteDescriptor {
  id: string;
  label: string;
  url: string;
  deepLink: string;
  icon: string | null;
  fallback: string;
}

export const shortcuts = {
  /** Hands the saved favorites and focus modes to the phone's shortcut list. No-op elsewhere. */
  publish: (favorites: ShortcutItem[], focusModes: ShortcutItem[]) =>
    command("shortcuts_publish", { favorites, focusModes }),
  canPinFavorite: () => invoke<boolean>("shortcuts_can_pin_favorite"),
  pinFavorite: (descriptor: PinFavoriteDescriptor) =>
    command("shortcuts_pin_favorite", { descriptor }),
  openShortcutsApp: () => command("shortcuts_open_shortcuts_app"),
  /** What the last shortcut asked for, once; null when nothing is waiting. */
  takePending: () => invoke<PendingShortcut | null>("shortcuts_take_pending"),
};

export const updates = {
  info: () => invoke<AppInfo>("app_info"),
  /** The newer desktop version, or null when this is the latest. */
  check: () => invoke<AppUpdate | null>("app_update_check"),
  /** Installs the new app version and restarts. */
  install: () => command("app_update_install"),
};

export const app = {
  /**
   * Android's Back button and edge gesture. While a listener is registered the press goes to it
   * instead of the system; unregistering restores the system default (leave the app).
   */
  onBackButton: (handler: () => void): Promise<{ unregister: () => Promise<void> }> =>
    onBackButtonPress(() => handler()),
};
