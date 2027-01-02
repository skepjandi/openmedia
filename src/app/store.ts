import type { WidgetRoute } from "../features/collectors/widgetRoute";
import { create } from "zustand";
import {
  addPageAsFavorite,
  asInput,
  displayHost,
  favoriteStartUrl,
  folderKey,
  quickAccess,
} from "../shared/favorites";
import {
  assistantReducer,
  initialAssistant,
  pendingJobId,
  type AssistantEvent,
  type AssistantState,
} from "../features/ai/flow";
import { earlierOf } from "../features/ai/chat";
import { selectActiveChat, useChat } from "../features/ai/chatStore";
import { useCollectorChat } from "../features/collectors/collectorChatStore";
import {
  assistant as assistantIpc,
  type ChatSession,
  type PreparedRequest,
} from "../features/ai/ipc";
import { cleanOrKeep } from "../shared/clipboard";
import { hubForFavorite } from "../shared/hubs";
import { localDay } from "../features/stats/format";
import { WARM_USAGE_DAYS, pickWarmFavorites } from "../features/web/warm";
import { siteOf } from "../shared/site";
import type { SettingsCategory } from "../features/settings/SettingsNav";
import { incognito as incognitoIpc } from "../features/incognito/ipc";
import {
  applyState,
  failSession,
  holdSession,
  restartSession,
  findFavoriteSession,
  findTypedSession,
  newSession,
  startSource,
  sessionsToClose,
  type Pressure,
  type Session,
  type SessionSource,
} from "../features/web/sessions";
import {
  ai,
  library,
  colorPick,
  referenceOverlay,
  techDetect,
  type DetectedTech,
  siteView,
  usage,
  type SiteUsage,
  type Accessibility,
  type Bookmarks,
  type BlockedAccount,
  type BlockCategory,
  type DarkMode,
  type Grayscale,
  type AutoplayMode,
  type HoverPreviewMode,
  type GpcMode,
  type UserFiltersReport,
  type SiteDark,
  type SiteVideo,
  type VideoControls,
  type AiState,
  type AppState,
  type FanButtonKey,
  type Favorite,
  type FavoriteInput,
  type Folder,
  type OptionValue,
  type SearchEngine,
  type SiteSettings,
  type SiteViewState,
  type InputMode,
  type FailureReason,
  type StartPage,
  type Theme,
  type ProfileInput,
  type ProfileList,
  type Recovery,
} from "../shared/ipc";
import type { ReferenceSettings, ReferenceStatus } from "../shared/ipc";
import type { SheetTool } from "../shared/sheetTools";
import { profilesIpc } from "../features/profiles/profiles";
import { KEYBINDINGS_STORAGE, useKeybindings } from "../features/keybindings/store";
import { forgetProfile, rememberProfile } from "../shared/profileStorage";
import { hiddenTabIds, moveTab, tabAfterClose } from "../features/tabs/tabs";
import {
  arrange,
  contains,
  equalize,
  flipPane,
  fromTiles,
  leaves,
  neighborOf,
  place,
  resizePane,
  setRatio,
  swapPanes,
  tileUrls,
  tilesForFolder,
  withoutSessions,
  asLayout,
  type Arrangement,
  type Drop,
  type DropIntent,
  type Heading,
  type Layout,
  type Path,
} from "../features/tiling/layout";
import { windowsToFolder } from "../features/tiling/folderSave";
import { rememberClosed, withoutClosed, type ClosedTab } from "../features/tabs/closedTabs";
import { useEntitlementStore } from "../features/paywall/store";
import { isProRequired } from "../features/paywall/ipc";
import { detectLocale, resolveLocale, type Locale } from "../i18n/locales";
import { describeError } from "../i18n/errors";
import { loadMessages } from "../i18n/catalog";
import { createTranslator, type Translate } from "../i18n/translate";
import type { Edge } from "../features/fab/geometry";
import { loadPosition } from "../features/fab/position";
import { overrideCount } from "../shared/overrides";
import {
  iconForUrl,
  setIconCache,
  urlsWithoutBundledIcon,
  useIconCache,
} from "../shared/siteIcons";

export type Sheet =
  | "none"
  | "assistant"
  | "chats"
  | "history"
  | "tabs"
  | "favorites"
  | "stats"
  | "settings"
  | "downloads"
  | "import"
  | "passwords"
  | "recipes"
  | "incognito-recipes"
  | "collectors"
  | "collector-library"
  | "collector-widgets"
  | "collector-dashboard"
  | "more-favorites"
  | "incognito-more-favorites"
  | "folders"
  | "incognito-folders"
  | "library"
  | "share-recipe"
  | "share-collector"
  | "paywall"
  | "video-controls"
  | "dark-mode"
  | "grayscale"
  | "autoplay"
  | "hover-preview"
  | "gpc"
  | "my-filters"
  | "vocabulary"
  | "site-video"
  | "site-dark-mode"
  | "keybindings"
  | "profiles";

/** The pages about one favorite's site, which `openSiteSheet` fills in. */
export type SiteSheet = "site-dark-mode" | "site-video";
const isSiteSheet = (sheet: Sheet): sheet is SiteSheet =>
  sheet === "site-dark-mode" || sheet === "site-video";

/** Pages that open on top of Settings. Closing one returns to Settings, which stays mounted beneath it. */
const SETTINGS_CHILDREN: readonly Sheet[] = [
  "downloads",
  "import",
  "passwords",
  "recipes",
  "collectors",
  "collector-widgets",
  "collector-dashboard",
  "incognito-recipes",
  "more-favorites",
  "incognito-more-favorites",
  "folders",
  "incognito-folders",
  "library",
  "collector-library",
  "share-recipe",
  "share-collector",
  "paywall",
  "video-controls",
  "dark-mode",
  "grayscale",
  "autoplay",
  "hover-preview",
  "gpc",
  "my-filters",
  "vocabulary",
  "site-video",
  "site-dark-mode",
  "keybindings",
  "profiles",
];
const isSettingsChild = (sheet: Sheet): boolean => SETTINGS_CHILDREN.includes(sheet);

/**
 * The collector pages. One opened from another stays above it, which stays mounted underneath
 * (`sheetTrail`), so Back peels them off one at a time instead of dropping to Settings or the site.
 */
const COLLECTOR_PAGES: readonly Sheet[] = [
  "collectors",
  "collector-library",
  "collector-widgets",
  "share-collector",
  "collector-dashboard",
];
const isCollectorPage = (sheet: Sheet): boolean => COLLECTOR_PAGES.includes(sheet);

/** Pages that open on top of Tabs. Closing one returns to Tabs, which stays mounted beneath it. */
const TABS_CHILDREN: readonly Sheet[] = ["favorites", "history", "folders", "incognito-folders"];
const isTabsChild = (sheet: Sheet): boolean => TABS_CHILDREN.includes(sheet);

/** The page a page was opened from; it stays mounted under it, so a back swipe uncovers it. */
export type SheetParent = "none" | "settings" | "tabs";

type SheetState = Pick<AppStore, "sheet" | "sheetParent" | "sheetTrail">;

/** The assistant over a dashboard page: the pages beneath it, and what they hang from, stay as they were. */
const isOverDashboardPage = (store: SheetState): boolean =>
  store.sheet === "assistant" && store.sheetTrail.includes("collector-dashboard");

/** Whether Settings is on screen, either itself or under one of its child pages. */
export const selectSettingsOpen = (store: SheetState): boolean =>
  store.sheet === "settings" ||
  ((isSettingsChild(store.sheet) || isOverDashboardPage(store)) &&
    store.sheetParent === "settings");

/** Whether Tabs is on screen, either itself or under one of its child pages. */
export const selectTabsOpen = (store: SheetState): boolean =>
  store.sheet === "tabs" || (isTabsChild(store.sheet) && store.sheetParent === "tabs");

/** The assistant opened from a dashboard page: the page stays mounted beneath it. */
const opensOverDashboard = (current: SheetState, next: Sheet): boolean =>
  next === "assistant" && current.sheet === "collector-dashboard";

function parentFor(current: SheetState, next: Sheet): SheetParent {
  if (opensOverDashboard(current, next)) return current.sheetParent;
  if (selectSettingsOpen(current) && isSettingsChild(next)) return "settings";
  if (selectTabsOpen(current) && isTabsChild(next)) return "tabs";
  return "none";
}

/** The collector pages left mounted beneath `next`, nearest last. */
function trailFor(current: SheetState, next: Sheet): Sheet[] {
  if (opensOverDashboard(current, next)) return [...current.sheetTrail, current.sheet];
  if (!isCollectorPage(next) || !isCollectorPage(current.sheet)) return [];
  const returning = current.sheetTrail.indexOf(next);
  if (returning !== -1) return current.sheetTrail.slice(0, returning);
  // A dashboard replaces itself: a copy of it opens in place.
  const replaces = next === current.sheet;
  return replaces ? current.sheetTrail : [...current.sheetTrail, current.sheet];
}

/** What showing `next` changes: a child page remembers the page it was opened from as its parent. */
const showSheet = (current: SheetState, next: Sheet): SheetState => ({
  sheet: next,
  sheetParent: parentFor(current, next),
  sheetTrail: trailFor(current, next),
});

/** Whether a collector page is on screen, either itself or under the page opened from it. */
export const selectSheetShown =
  (page: Sheet) =>
  (store: SheetState): boolean =>
    store.sheet === page || store.sheetTrail.includes(page);

type DashboardTabsState = Pick<
  AppStore,
  "dashboardTabs" | "activeDashboardId" | "blankTab" | "activeId"
>;

const withoutDashboardTab = (current: DashboardTabsState, id: string) => ({
  dashboardTabs: current.dashboardTabs.filter((tab) => tab.id !== id),
  activeDashboardId: current.activeDashboardId === id ? null : current.activeDashboardId,
  blankTab: current.activeDashboardId === id ? current.activeId === null : current.blankTab,
});

/** What the web layer must do natively next; `nonce` makes a repeat of the same action distinct. */
export type SessionAction = { nonce: number } & (
  | {
      type: "open";
      id: string;
      url: string;
      favoriteId?: string;
      previousId: string | null;
      /** The windows before the page opened, which a failed open puts back. */
      previousLayout: Layout | null;
    }
  | { type: "adopt"; id: string; url: string; previousId: null }
  | { type: "activate"; id: string }
  /** Several pages at once (a saved layout), then the one to put in front. */
  | {
      type: "openAll";
      opens: { id: string; url: string; favoriteId?: string }[];
      focus: string;
      /** The page in front before, which gets the front back when `focus` does not open. */
      previousId: string | null;
    }
  /** Loads favorites behind the page in front without changing native focus. */
  | { type: "preload"; opens: { id: string; url: string; favoriteId?: string }[] }
);

/** What a drop on the page carries: a favorite or an address to open, a page that is already open, or a whole folder. */
export type DroppedPage =
  | { kind: "favorite"; favorite: Pick<Favorite, "id" | "url" | "landing" | "separateSignIn"> }
  | { kind: "address"; url: string }
  | { kind: "session"; id: string }
  | { kind: "folder"; name: string };

/** The picker's progress: the layer waits for a tap, then the color it read is shown. */
export type ColorPickState =
  { status: "waiting"; hex: string | null } | { status: "done"; hex: string };

/** The reference overlay as the reader left it: whether it is on the page, and how it is drawn. */
export interface ReferenceState {
  status: ReferenceStatus;
  settings: ReferenceSettings;
}

/** The detector's progress: the page is being read, then its technologies are listed. */
export type TechState = { status: "loading" } | { status: "done"; items: DetectedTech[] };

export interface IncognitoState {
  active: boolean;
  /**
   * The incognito favorites. Held only while incognito is on or its Settings section is
   * unlocked, and dropped again when both end.
   */
  favorites: Favorite[];
  /** The incognito folders; held and dropped together with `favorites`. */
  folders: Folder[];
  /** A biometric check or a switch of mode is in flight. */
  busy: boolean;
}

export interface DashboardTab {
  id: string;
  name: string;
}

export interface AppStore {
  state: AppState | null;
  /** Every profile and the one in use; null until the startup state arrives. */
  profiles: ProfileList | null;
  /** Pages are closing and the app is about to reload into another profile. */
  profileSwitching: boolean;
  /** Desktop: the page sits beside the shell's controls and steps aside for its overlays. */
  desktop: boolean;
  error: string | null;
  sheet: Sheet;
  /** Where closing a child page of Settings or Tabs returns to; `none` for every other sheet. */
  sheetParent: SheetParent;
  /** Collector pages kept mounted beneath the current one, nearest last; empty for every other sheet. */
  sheetTrail: Sheet[];
  /** One-shot destination delivered by a validated home-screen widget tap. */
  widgetTarget: WidgetRoute | null;
  /** The collector the Share a collector page starts on, when it was opened from that collector. */
  shareCollectorId: string | null;
  /** The favorite whose editor Settings expands and scrolls into view, consumed once by the favorites list. */
  focusFavoriteId: string | null;
  /** The site (registrable domain) the open site page is about; null when none is open. */
  sheetSite: string | null;
  /** The favorite's name, for that page's title. */
  sheetSiteName: string | null;
  /** The favorite whose editor is expanded again when that page closes back to Settings. */
  sheetSiteFavoriteId: string | null;
  /** The recipe the Recipes page opens with expanded, set when a favorite sends the user there. */
  recipeFocus: string | null;
  onboardingOpen: boolean;
  sessions: Session[];
  dashboardTabs: DashboardTab[];
  activeDashboardId: string | null;
  activeId: string | null;
  /** An empty page covers the open sessions until the user opens or picks one. */
  blankTab: boolean;
  /**
   * Desktop: the windows the page area is divided into. Null while one page fills it, so a layout
   * always holds two or more. Every window is an open session and the one in front is among them.
   */
  layout: Layout | null;
  /** Where the page being opened is to land; set only for the instant a drop opens it. */
  tileIntent: DropIntent | null;
  action: SessionAction | null;
  /**
   * Sites that were open and closed since launch, by the user or to save memory, newest first.
   * Memory only, and dropped when incognito starts or ends and when history is cleared.
   */
  closedTabs: ClosedTab[];
  /** Edge the floating button rests on; the back button takes the other one. */
  fabEdge: Edge;
  sites: SiteSettings[];
  incognito: IncognitoState;
  /** The recipes with the incognito choices applied; filled while their Settings section is unlocked. */
  incognitoSites: SiteSettings[];
  /** Provider settings, for routing the command bar; refreshed whenever the bar opens. */
  aiState: AiState | null;
  /** The assistant's step: what the user asked, what was sent, what came back. */
  assistant: AssistantState;
  load: () => Promise<void>;
  openSheet: (sheet: Sheet) => void;
  /** Which part of Settings to show when it next opens; Settings takes it and clears it. */
  settingsStart: SettingsCategory | null;
  /** Opens Settings on one part (Sites, for the bookmark). */
  openSettingsAt: (category: SettingsCategory) => void;
  clearSettingsStart: () => void;
  clearFavoriteFocus: () => void;
  /**
   * Opens a favorite's own dark mode or video controls page. Closing it returns to where it was
   * opened from; from Settings that is Settings, with `favoriteId` expanded again.
   */
  openSiteSheet: (sheet: SiteSheet, site: string, name: string, favoriteId?: string) => void;
  closeSheet: () => void;
  /** An empty page with the command bar open: a new tab. The sessions stay open underneath it. */
  openNewTab: () => void;
  /** Opens the Recipes page with this recipe's card expanded. */
  openRecipe: (recipeId: string) => void;
  /** Fetches what only Settings and the fan need: site options and missing icons. Runs after the first page shows. */
  loadSecondary: () => void;
  /** Marks the guide unseen again and shows it now. */
  resetGuide: () => Promise<void>;
  finishGuide: () => Promise<void>;
  /** An address the user typed: always a new session, and remembered in history. */
  openAddress: (url: string) => Promise<void>;
  /** A web search the user typed: a new session, kept out of history so queries are not listed. */
  openSearch: (url: string) => void;
  /** A site the user reached from a search: remembered in history, without opening anything. */
  recordVisit: (url: string) => void;
  /**
   * A favorite: switches to its live session if there is one, otherwise opens a new one at its
   * landing page, or at its address when it has none.
   */
  openFavorite: (favorite: Pick<Favorite, "id" | "url" | "landing" | "separateSignIn">) => void;
  /** A page of a hub: switches to its live session if there is one, otherwise opens a new one. */
  openHubTab: (url: string, hubId: string) => void;
  /** A history entry: switches to the live session typed with it, otherwise opens a new one. */
  openHistory: (url: string) => void;
  /**
   * Continues a saved chat: shows the live session on its site, or opens the site (at `url`
   * when the page that listed the chat knows one), then opens the assistant on that chat.
   */
  openChat: (chat: ChatSession, url?: string) => void;
  /** Shows a live session by id, for example the one a notification was tapped for. */
  openSession: (id: string) => void;
  /** Opens the command bar on the collector assistant, to change the collector `editId` when given. */
  openCollectorChat: (editId?: string) => void;
  openShareCollector: (id: string) => void;
  openDashboardTab: (id: string, name: string) => void;
  openWidgetTarget: (route: WidgetRoute, name?: string) => void;
  clearWidgetTarget: () => void;
  closeDashboardTab: (id: string) => void;
  /** Ends one live session. Favorites and history are untouched; the last open site stays. */
  /** Back in the page; once it has no history of its own, the page saved from before a restart. */
  goBack: () => Promise<void>;
  closeSession: (id: string) => void;
  /**
   * Leaves the page in front for another address on the same site: it opens as a new page and the
   * old one closes. An address on any other origin is refused, whoever asked for it.
   */
  leavePage: (url: string) => void;
  /** Reopens a session on the address it was opened with, dropping its Back history. Works on the only open tab too. */
  resetSession: (id: string) => void;
  /** Ends every live session but the visible one. */
  closeOtherSessions: () => void;
  /** Moves a tab to a position in the list the number shortcuts index; nothing else changes. */
  moveSession: (id: string, toIndex: number) => void;
  /**
   * A page dropped on a window: a favorite opens (or its live session comes) beside the target,
   * or in its place for the middle; an open session moves there. A null target is a drop on an
   * empty page, which starts over with that page alone. A folder always starts over, opened in
   * its layout.
   */
  dropPage: (page: DroppedPage, target: string | null, drop: Drop) => Promise<void>;
  /** Puts the window beside the one in front in front. */
  focusWindow: (heading: Heading) => void;
  /** Puts the next (or previous) window in front, wrapping round. */
  focusNextWindow: (step: 1 | -1) => void;
  /** Closes the window in front, and its session. */
  closeWindow: () => void;
  /** Leaves the window in front on the page alone; the other pages stay open as tabs. */
  keepOnlyWindow: () => void;
  /** The window in front trades places with its neighbour. */
  swapWindow: (heading: Heading) => void;
  /** Grows (or, negative, shrinks) the window in front. */
  resizeWindow: (delta: number) => void;
  /** A handle between two windows was dragged: the split takes this ratio. */
  resizeSplit: (path: Path, ratio: number) => void;
  equalizeWindows: () => void;
  /** The split that holds the window in front turns: side by side becomes stacked, and back. */
  flipWindow: () => void;
  /** Lays every window out again, side by side, stacked or as a grid. */
  arrangeWindows: (arrangement: Arrangement) => void;
  /**
   * Opens a folder's favorites in its layout (a default one when it has none): a live page for
   * each window where there is one, a new one where not. One favorite just opens.
   */
  openFolder: (name: string) => void;
  /** Saves the windows as a folder, which keeps their layout; false when there is nothing to save. */
  saveWindowsToFolder: (name: string) => Promise<boolean>;
  /** Opens a closed site again where it was, or switches to it if that page is open again already. */
  reopenClosedTab: (id: string) => void;
  setSessionState: (state: SiteViewState) => void;
  setSessionFailure: (id: string, reason: FailureReason, url?: string | null) => void;
  /** Loading starts again for a session that failed or was held: nothing of that is left. */
  restartPage: (id: string) => void;
  /** A focus session refused the address: the session stays, covered, and has no page yet. */
  refuseSession: (id: string) => void;
  /** Opens the address of a refused session, once nothing refuses it. */
  reopenSession: (id: string) => void;
  /** The reader is asked about this HTTP address; a page with nothing drawn yet stops waiting. */
  holdForHttp: (id: string, url: string) => void;
  /**
   * The reader said no to HTTP. A session with no page goes, and the one before it comes back;
   * with none to come back to it says the page was not opened.
   */
  declineHttp: (id: string) => void;
  /** A native `open` failed: forget the session and go back to the one that was showing. */
  sessionOpenFailed: (id: string) => void;
  /** The native side already closed these; forget them. */
  forgetSessions: (ids: string[]) => void;
  /** Closes old, surplus or (under memory pressure) all hidden sessions. */
  trimSessions: (pressure: Pressure) => void;
  reportError: (message: string | null) => void;
  saveFavorites: (favorites: FavoriteInput[]) => Promise<boolean>;
  /**
   * Saves the folders, after the favorites when a rename or delete changed those too, so a failed
   * favorites save leaves the folders as they were. True when everything was saved.
   */
  saveFolders: (folders: Folder[], favorites?: FavoriteInput[]) => Promise<boolean>;
  /** Adds a recipe's site to the favorites, or removes every favorite that opens it. */
  setSiteFavorite: (recipeId: string, favorite: boolean) => Promise<void>;
  clearHistory: () => Promise<void>;
  forgetProfileData: () => Promise<void>;
  setForgetKeepSites: (sites: string[]) => Promise<void>;
  setForgetOnExit: (enabled: boolean) => Promise<void>;
  setAutoClearIdleMinutes: (minutes: number) => Promise<void>;
  /** Forgets one history entry. */
  removeHistory: (url: string) => Promise<void>;
  /** Saves the visible page among the bookmarks, optionally in a folder. Not while incognito. */
  saveBookmark: (folder?: string) => Promise<void>;
  /** Shows a bookmarked page: its live session if that page is open, otherwise a new one. */
  openBookmark: (url: string) => void;
  removeBookmark: (url: string) => Promise<void>;
  /** Makes a bookmark's site a favorite, landing on that page, and drops the bookmark. */
  bookmarkToFavorite: (url: string) => Promise<void>;
  /** Files a bookmark in a folder, or takes it out of its folder when `folder` is absent. */
  moveBookmark: (url: string, folder?: string) => Promise<void>;
  /** The bookmark folder calls resolve to whether Rust accepted the change. */
  addBookmarkFolder: (name: string) => Promise<boolean>;
  renameBookmarkFolder: (from: string, to: string) => Promise<boolean>;
  removeBookmarkFolder: (name: string) => Promise<void>;
  setTheme: (theme: Theme) => Promise<void>;
  /** Picks the language the app is in; null puts it back on the device's language. */
  setLocale: (locale: string | null) => Promise<void>;
  /** Picks the engine the command bar searches with. */
  setSearchEngine: (engine: SearchEngine) => Promise<void>;
  /** Picks what the app opens at launch. */
  setStartPage: (startPage: StartPage) => Promise<void>;
  /** Picks what the command bar has selected when it opens. */
  setCommandBarMode: (mode: InputMode) => Promise<void>;
  /** Picks which tools the command sheet shows inline; the rest sit behind its More popup. */
  setSheetTools: (tools: SheetTool[]) => Promise<void>;
  setAdBlock: (enabled: boolean) => Promise<boolean>;
  setPageZoom: (site: string, percent: number) => Promise<void>;
  setCookieNotices: (enabled: boolean) => Promise<void>;
  setBlockCategory: (category: BlockCategory, enabled: boolean, reason: string) => Promise<boolean>;
  setUserFilters: (text: string) => Promise<UserFiltersReport | null>;
  setBlockPopups: (enabled: boolean) => Promise<void>;
  setAskBeforeHttp: (enabled: boolean) => Promise<void>;
  setPreloadFavorites: (enabled: boolean) => Promise<void>;
  /**
   * Opens the favorites the reader is most likely to want next, quietly, behind the page in front:
   * each loads in its own session and the page in front stays in front. Does nothing in
   * incognito, in a window layout, on a blank tab, while anything is playing or when the setting
   * is off.
   */
  warmFavorites: () => Promise<void>;
  /** Shows or hides the color picker on the floating button's fan. */
  setColorPicker: (enabled: boolean) => Promise<void>;
  /** Shows or hides the technology detector on the floating button's fan. */
  setTechDetector: (enabled: boolean) => Promise<void>;
  /** Shows or hides the reference overlay button on the fan. Turning it off removes a shown overlay. */
  setReferenceOverlay: (enabled: boolean) => Promise<void>;
  /** Shows or hides the Collectors button on the floating button's fan. */
  setCollectorsButton: (enabled: boolean) => Promise<void>;
  setBookmarkButton: (enabled: boolean) => Promise<void>;
  /** Shows or hides the Reload / Stop button on the floating button's fan. */
  setReloadButton: (enabled: boolean) => Promise<void>;
  /** Whether adding a recipe or collector adds one to its public download count. */
  setCountDownloads: (enabled: boolean) => Promise<void>;
  setFanButtonHidden: (button: FanButtonKey, hidden: boolean) => Promise<void>;
  /** The technologies panel: being read, or listed; null while closed. */
  tech: TechState | null;
  /** Reads the page in front and opens the panel. */
  startTechDetect: () => Promise<void>;
  endTechDetect: () => void;
  /** The picking layer is on the page, or its color is on show; null otherwise. */
  colorPick: ColorPickState | null;
  /** The reference overlay, or null when none is on the page or being chosen. */
  reference: ReferenceState | null;
  /** Puts the picking layer over the page in front. */
  startColorPick: () => Promise<void>;
  /** Takes the picking layer down and clears the result. */
  endColorPick: () => void;
  /** Ends the pick on the color under the loupe and shows it. */
  acceptColorPick: () => Promise<void>;
  /** Records what the layer found. */
  setColorPick: (next: ColorPickState | null) => void;
  /** Lets the reader choose a picture and pins it over the page in front. */
  pickReference: () => Promise<void>;
  /** Keeps new settings for this site and restyles the overlay on the page. */
  setReferenceSettings: (changes: Partial<ReferenceSettings>) => Promise<void>;
  /** Takes the overlay off the page. */
  stopReference: () => void;
  /** Clears the state once the page no longer shows the overlay. */
  refreshReference: () => Promise<void>;
  /** Changes some of the accessibility choices; the rest keep their value. */
  setAccessibility: (changes: Partial<Accessibility>) => Promise<void>;
  /** Changes some of the video controls; the rest keep their value. */
  setVideoControls: (changes: Partial<VideoControls>) => Promise<void>;
  /** One site's own video controls choice; an empty one returns the site to the shared choice. */
  setSiteVideoControls: (site: string, video: SiteVideo) => Promise<void>;
  /** Changes some of the dark mode choices; the rest keep their value. */
  setDarkMode: (changes: Partial<DarkMode>) => Promise<void>;
  /** One site's own dark mode choice; an empty one returns the site to the shared choice. */
  setSiteDarkMode: (site: string, dark: SiteDark) => Promise<void>;
  /** Changes some of the grayscale choices; the rest keep their value. */
  setGrayscale: (changes: Partial<Grayscale>) => Promise<void>;
  /** One site's grayscale choice; `null` returns the site to the global switch. */
  setSiteGrayscale: (site: string, mode: "on" | "off" | null) => Promise<void>;
  /** Changes the autoplay choice for every site without its own. */
  setAutoplay: (mode: AutoplayMode) => Promise<void>;
  /** One site's autoplay choice; `null` returns the site to the global choice. */
  setSiteAutoplay: (site: string, mode: AutoplayMode | null) => Promise<void>;
  /** Changes the hover preview choice for every site without its own. */
  setHoverPreview: (mode: HoverPreviewMode) => Promise<void>;
  /** One site's hover preview choice; `null` returns the site to the global choice. */
  setSiteHoverPreview: (site: string, mode: HoverPreviewMode | null) => Promise<void>;
  /** Changes the Global Privacy Control choice for every site without its own. */
  setGpc: (mode: GpcMode) => Promise<void>;
  /** One site's Global Privacy Control choice; `null` returns the site to the global choice. */
  setSiteGpc: (site: string, mode: GpcMode | null) => Promise<void>;
  loadSites: () => Promise<void>;
  /** Re-reads the favorites after Rust changed them on its own, as the guide's quick-access pick does. */
  reloadFavorites: () => Promise<void>;
  setSiteOption: (recipeId: string, optionId: string, value: OptionValue) => Promise<void>;
  setLocalMuteWords: (
    recipeId: string,
    ruleId: string,
    enabled: boolean,
    words: string[],
  ) => Promise<boolean>;
  setLocalBlockList: (
    recipeId: string,
    ruleId: string,
    blocked: BlockedAccount[],
    allowed: BlockedAccount[],
  ) => Promise<boolean>;
  /** Merges a block-list file the reader chose into one recipe's lists; `false` when Rust refused it. */
  importLocalBlockLists: (recipeId: string, text: string) => Promise<boolean>;
  setBottomMargin: (pixels: number) => Promise<void>;
  /** `null` returns the site to the shared margin. */
  setSiteBottomMargin: (recipeId: string, pixels: number | null) => Promise<void>;
  /** Whether a site's media keeps playing while hidden or in the background. */
  setSiteBackgroundMedia: (site: string, enabled: boolean) => Promise<void>;
  /** Whether a site's videos may open in a picture-in-picture window. */
  setSitePictureInPicture: (site: string, enabled: boolean) => Promise<void>;
  /** Whether a site is asked for its desktop page; the page reloads when the choice changes. */
  setSiteDesktop: (site: string, enabled: boolean) => Promise<void>;
  /** One site's blocking override; the page reloads after the choice changes. */
  setSiteAdBlockDisabled: (site: string, disabled: boolean) => Promise<boolean>;
  setSystemLinks: (enabled: boolean) => Promise<void>;
  setSiteSystemLinkDisabled: (site: string, disabled: boolean) => Promise<void>;
  setBackButton: (enabled: boolean) => Promise<void>;
  setFabEdge: (edge: Edge) => void;
  /** Shows the exact payload before it is sent; on by default. */
  setAiPreview: (enabled: boolean) => Promise<void>;
  /** Uses a compact semantic page snapshot; off means the existing representation. */
  setAiCompactSnapshot: (enabled: boolean) => Promise<void>;
  /** Reads the provider settings the command bar needs to know whether the assistant is ready. */
  loadAi: () => Promise<void>;
  /** The text in the command bar, kept in the state so "Ask again" can hand it back. */
  editRequest: (text: string) => void;
  /** Reads the open page and builds the request; the user sees it before it is sent. */
  submitRequest: (request: string, turnId?: string) => Promise<void>;
  /** The user read the payload and pressed Send. */
  confirmSend: () => Promise<void>;
  acceptProposal: () => Promise<void>;
  rejectProposal: () => Promise<void>;
  /** Drops whatever is pending (and its page preview) and returns to the empty bar. */
  cancelAssistant: (keepText?: boolean) => void;
  retryAssistant: () => Promise<void>;
  /** Checks Face ID, Touch ID or the passcode, then switches the quick-access set to incognito. */
  enterIncognito: () => Promise<void>;
  /** Back to the normal set. No check. */
  exitIncognito: () => Promise<void>;
  /** A biometric check that changes nothing; false when cancelled or failed. */
  unlockIncognito: () => Promise<boolean>;
  /** Drops the incognito favorites an unlocked Settings section loaded, unless incognito is on. */
  forgetIncognitoFavorites: () => void;
  /** Drops the incognito recipes an unlocked Settings section loaded. */
  forgetIncognitoSites: () => void;
  loadIncognitoFavorites: () => Promise<void>;
  saveIncognitoFavorites: (favorites: FavoriteInput[]) => Promise<boolean>;
  saveIncognitoFolders: (folders: Folder[], favorites?: FavoriteInput[]) => Promise<boolean>;
  loadIncognitoSites: () => Promise<void>;
  setIncognitoSiteOption: (recipeId: string, optionId: string, value: OptionValue) => Promise<void>;
  /** Adds a profile; true when it was saved. */
  createProfile: (input: ProfileInput) => Promise<boolean>;
  /** Renames a profile or changes its icon; true when it was saved. */
  updateProfile: (id: string, input: ProfileInput) => Promise<boolean>;
  /** Deletes a profile that is not in use, with everything it kept. */
  deleteProfile: (id: string) => Promise<void>;
  /** Closes every page, makes `id` the profile in use, and reloads the app into it. */
  switchProfile: (id: string) => Promise<void>;
}

function updateSite(
  sites: SiteSettings[],
  recipeId: string,
  change: (site: SiteSettings) => SiteSettings,
): SiteSettings[] {
  return sites.map((site) => (site.recipeId === recipeId ? change(site) : site));
}

function withOption(site: SiteSettings, optionId: string, value: OptionValue): SiteSettings {
  return {
    ...site,
    options: site.options.map((option) => (option.id === optionId ? { ...option, value } : option)),
  };
}

/** The page the user is looking at. */
export const selectPage = (store: AppStore): Session | null =>
  store.blankTab ? null : (store.sessions.find((session) => session.id === store.activeId) ?? null);

/** The collector dashboard on screen, as a page above another or as the active tab. */
export const selectOpenDashboard = (
  store: Pick<AppStore, "blankTab" | "activeDashboardId" | "dashboardTabs">,
): DashboardTab | null =>
  store.blankTab && store.activeDashboardId !== null
    ? (store.dashboardTabs.find((tab) => tab.id === store.activeDashboardId) ?? null)
    : null;

const NO_FAVORITES: readonly Favorite[] = [];
const NO_FOLDERS: readonly Folder[] = [];

/** The favorites the floating button fans out: the incognito set while incognito, else the normal one. */
export const selectQuickFavorites = (store: AppStore): readonly Favorite[] =>
  store.incognito.active ? store.incognito.favorites : (store.state?.favorites ?? NO_FAVORITES);

/** The folders of the set `selectQuickFavorites` reads. */
export const selectQuickFolders = (store: AppStore): readonly Folder[] =>
  store.incognito.active ? store.incognito.folders : (store.state?.folders ?? NO_FOLDERS);

/** The quick-access favorites the floating button fans out right now. */
export const selectQuickAccessFavorites = (store: AppStore): readonly Favorite[] =>
  quickAccess(selectQuickFavorites(store));

/** The language the device is set to, read once: it cannot change while the app runs. */
const DEVICE_LOCALE = detectLocale();

/** The language the app is in: the one the user picked, else the device's. */
export const selectLocale = (store: AppStore): Locale =>
  resolveLocale(store.state?.locale) ?? DEVICE_LOCALE;

/** The message for something that went wrong, in the language the app is in. */
export function appError(error: unknown): string {
  if (isProRequired(error)) {
    useApp.getState().openSheet("paywall");
    return "";
  }
  return describeError(error, createTranslator(selectLocale(useApp.getState())));
}

function recoveryNotice(item: Recovery, t: Translate): string {
  return item.kind === "reset"
    ? t("recovery.reset", { file: item.file, kept: item.kept })
    : t("recovery.favoritesDropped", { count: item.count, backup: item.backup });
}

/** What the shell keeps in its own storage per profile (`profileStorage`). */
const PROFILE_STORAGE: readonly string[] = [KEYBINDINGS_STORAGE];

let nonce = 0;

export const useApp = create<AppStore>((set, get) => {
  const applyIcons = () =>
    set((current) => ({
      state: current.state && {
        ...current.state,
        favorites: current.state.favorites.map((favorite) => ({
          ...favorite,
          icon: iconForUrl(favorite.url, current.state?.favorites ?? []),
        })),
      },
      incognito: {
        ...current.incognito,
        favorites: current.incognito.favorites.map((favorite) => ({
          ...favorite,
          icon: iconForUrl(favorite.url, current.incognito.favorites),
        })),
      },
    }));
  const fetchIcons = async (urls: string[]) => {
    const wanted = urlsWithoutBundledIcon(urls);
    if (wanted.length === 0) return;
    try {
      setIconCache(await library.refreshIcons(wanted));
      applyIcons();
    } catch {
      // Missing decorative icons retain their monogram.
    }
  };

  /** Takes the saved favorites, fetches missing icons, and refreshes which sites are favorited. */
  const adoptFavorites = (favorites: Favorite[]) => {
    const previous = new Set(get().state?.favorites.map((favorite) => favorite.url));
    set((current) => ({
      state: current.state && { ...current.state, favorites },
      error: null,
    }));
    get().trimSessions("routine");
    applyIcons();
    void fetchIcons(
      favorites.filter((favorite) => !previous.has(favorite.url)).map((favorite) => favorite.url),
    );
    void get().loadSites();
  };

  /** Takes the saved incognito favorites and fetches the icons they are missing. */
  const adoptIncognitoFavorites = (favorites: Favorite[]) => {
    const previous = new Set(get().incognito.favorites.map((favorite) => favorite.url));
    set((current) => ({ incognito: { ...current.incognito, favorites }, error: null }));
    get().trimSessions("routine");
    applyIcons();
    void fetchIcons(
      favorites.filter((favorite) => !previous.has(favorite.url)).map((favorite) => favorite.url),
    );
    void get().loadIncognitoSites();
  };

  /** Runs one bookmark change in Rust and shows what it returns; false when Rust refused it. */
  const replaceBookmarks = async (change: () => Promise<Bookmarks>): Promise<boolean> => {
    try {
      const bookmarks = await change();
      set((current) => ({ state: current.state && { ...current.state, bookmarks } }));
      return true;
    } catch (error) {
      set({ error: appError(error) });
      return false;
    }
  };

  const setIncognitoBusy = (busy: boolean) =>
    set((current) => ({ incognito: { ...current.incognito, busy } }));

  const translate = () => createTranslator(selectLocale(get()));

  const markUsed = (sessions: Session[], id: string | null, now: number) =>
    sessions.map((session) => (session.id === id ? { ...session, lastUsed: now } : session));

  /** A new session. `adoptedId` names a page Rust already opened at launch, which is taken over. */
  const startSession = (
    url: string,
    source: SessionSource,
    adoptedId?: string,
    hubId: string | null = null,
    restoredBack: string[] = [],
    favoriteId?: string,
  ) => {
    const now = Date.now();
    const id = adoptedId ?? crypto.randomUUID();
    const previousId = get().activeId;
    set((current) => ({
      sessions: [
        ...markUsed(current.sessions, previousId, now),
        {
          ...newSession(id, source, url, now, hubId, restoredBack, favoriteId),
          returnTo: previousId,
        },
      ],
      activeId: id,
      activeDashboardId: null,
      blankTab: false,
      sheet: "none",
      sheetTrail: [],
      // A page opened from an empty tab starts over; elsewhere it takes the window in front.
      layout:
        current.blankTab && current.tileIntent === null
          ? null
          : place(current.layout, previousId, id, current.tileIntent),
      action: adoptedId
        ? { nonce: ++nonce, type: "adopt", id, url, previousId: null }
        : {
            nonce: ++nonce,
            type: "open",
            id,
            url,
            previousId,
            previousLayout: current.layout,
            favoriteId,
          },
    }));
    get().trimSessions("routine");
  };

  const switchTo = (id: string) => {
    const now = Date.now();
    const previousId = get().activeId;
    set((current) => ({
      sessions: markUsed(markUsed(current.sessions, previousId, now), id, now),
      activeId: id,
      activeDashboardId: null,
      blankTab: false,
      sheet: "none",
      sheetTrail: [],
      layout: place(current.layout, previousId, id, current.tileIntent),
      action: { nonce: ++nonce, type: "activate", id },
    }));
    get().trimSessions("routine");
  };

  /** Goes back to the session `id` was opened from, dropping `id`. False when that one is gone. */
  const leaveSession = (id: string): boolean => {
    const { sessions, activeId, closedTabs } = get();
    const returnTo = sessions.find((session) => session.id === id)?.returnTo;
    if (!returnTo || !sessions.some((session) => session.id === returnTo)) return false;
    if (activeId === id) switchTo(returnTo);
    get().closeSession(id);
    // It never had a page: there is nothing to reopen.
    set({ closedTabs });
    return true;
  };

  /**
   * A page the user picked from a list: the live session on that site is reused when there is
   * one, otherwise a new session opens. The page is a site of its own, so it keeps its own
   * session and its own cookies. A hub page and a favorite on the same site stay separate
   * sessions, so the Instagram favorite is Instagram and the hub's tab is its inbox.
   */
  const openPickedPage = (
    url: string,
    hubId: string | null = null,
    startUrl: string = url,
    favoriteId?: string,
  ) => {
    const live = findFavoriteSession(get().sessions, url, hubId, favoriteId);
    if (live) switchTo(live.id);
    else startSession(startUrl, hubId ? "hub" : "favorite", undefined, hubId, [], favoriteId);
  };

  /** The pages that were open when incognito began. */
  let normalSessions: ReadonlySet<string> = new Set();

  /**
   * Entering incognito takes the owner check and leaving does not, so a page opened there must not
   * stay behind in the list of open sites, where anyone holding the device could bring it back.
   */
  const closeIncognitoSessions = async () => {
    const doomed = get()
      .sessions.filter((session) => !normalSessions.has(session.id))
      .map((session) => session.id);
    if (doomed.length === 0) return;
    get().forgetSessions(doomed);
    await Promise.all(doomed.map((id) => siteView.close(id).catch(() => {})));
  };

  /** Incognito chats live only in memory: switching modes drops them and loads the saved ones again. */
  const resetChats = () => {
    // The open assistant turn belongs to the mode it started in: drop it before the chats go, so
    // it cannot be seen after leaving incognito or saved into the other mode's chats.
    get().cancelAssistant();
    useChat.getState().forget();
    void useChat.getState().load();
  };

  /** Applies an event, and keeps the request in the chat whenever it reached a state worth keeping. */
  const dispatch = (event: AssistantEvent) => {
    const before = get().assistant;
    set((current) => ({ assistant: assistantReducer(current.assistant, event) }));
    const after = get().assistant;
    if (after === before) return;
    useChat
      .getState()
      .keep(after)
      .catch((error: unknown) => set({ error: appError(error) }));
  };

  /** Adds `url` to history (Rust skips it while incognito) and fetches its icon. */
  const recordHistory = (url: string): Promise<void> =>
    library.addHistory(url).then((history) => {
      set((current) => ({ state: current.state && { ...current.state, history } }));
      void fetchIcons([url]);
    });

  const showProPaywall = (error: unknown): boolean => {
    if (!isProRequired(error)) return false;
    dropJob(pendingJobId(get().assistant));
    dispatch({ type: "reset", keepText: true });
    get().openSheet("paywall");
    return true;
  };
  /** Rust holds a job (and the page shows its preview) until it is rejected; failures are harmless. */
  const dropJob = (id: string | null) => {
    if (id) void assistantIpc.reject(id).catch(() => {});
  };

  const runSend = async (prepared: PreparedRequest) => {
    try {
      const reply = await assistantIpc.send(prepared.id, (step) => {
        const live = get().assistant;
        if (live.status === "sending" && live.prepared.id === prepared.id) {
          dispatch({ type: "activity", step });
        }
      });
      const current = get().assistant;
      if (current.status !== "sending" || current.prepared.id !== prepared.id) {
        dropJob(prepared.id);
        return;
      }
      if (reply.type === "answer") {
        dispatch({ type: "answered", answer: reply.answer });
        // The chat on screen already shows the turn; with the bar closed the dock keeps it.
        if (get().sheet === "assistant") dispatch({ type: "reset" });
        return;
      }
      dispatch({ type: "proposed", proposal: reply.proposal });
      // Let the user see the page with the preview applied.
      if (get().assistant.status === "proposal" && get().sheet === "assistant") {
        set({ sheet: "none" });
      }
    } catch (error) {
      if (showProPaywall(error)) return;
      const current = get().assistant;
      if (current.status === "sending" && current.prepared.id === prepared.id) {
        dispatch({ type: "failed", error });
        dropJob(prepared.id);
      }
    }
  };

  return {
    state: null,
    desktop: false,
    colorPick: null,
    reference: null,
    tech: null,
    error: null,
    sheet: "none",
    sheetParent: "none",
    sheetTrail: [],
    widgetTarget: null,
    onboardingOpen: false,
    recipeFocus: null,
    focusFavoriteId: null,
    sheetSite: null,
    sheetSiteName: null,
    sheetSiteFavoriteId: null,
    shareCollectorId: null,
    sessions: [],
    dashboardTabs: [],
    activeDashboardId: null,
    activeId: null,
    blankTab: false,
    layout: null,
    tileIntent: null,
    action: null,
    closedTabs: [],
    fabEdge: loadPosition().edge,
    sites: [],
    incognito: { active: false, favorites: [], folders: [], busy: false },
    incognitoSites: [],
    profiles: null,
    profileSwitching: false,
    aiState: null,
    assistant: initialAssistant,

    load: async () => {
      try {
        const { bootSession, desktop, profiles, forgetWarning, recovery, ...state } =
          await library.getState();
        void siteView.setColorScheme(state.theme).catch(() => {});
        if (rememberProfile(profiles.active, PROFILE_STORAGE)) useKeybindings.getState().reload();
        const locale = resolveLocale(state.locale) ?? DEVICE_LOCALE;
        await loadMessages(locale);
        const t = createTranslator(locale);
        const notices = [
          ...recovery.map((item) => recoveryNotice(item, t)),
          ...(forgetWarning ? [appError(forgetWarning)] : []),
        ];
        set((current) => ({
          state,
          profiles,
          desktop,
          onboardingOpen: !state.onboarded,
          error: notices.length ? notices.join(" ") : current.error,
        }));
        applyIcons();
        if (bootSession && !get().sessions.some((session) => session.id === bootSession.id)) {
          startSession(
            bootSession.url,
            startSource(state.favorites, bootSession.url),
            bootSession.id,
            null,
            state.lastUrl === bootSession.url ? state.lastBack : [],
          );
        }
      } catch (error) {
        set({ error: appError(error) });
      }
    },

    loadSecondary: () => {
      void library
        .icons()
        .then((icons) => {
          useIconCache.getState().setIcons(icons);
          applyIcons();
        })
        .catch(() => {});
      void get().loadSites();
    },

    openSheet: (sheet) => {
      const isPro = useEntitlementStore.getState().status === "pro";
      // Opened from a dashboard, the bar is that dashboard's chat, not a collector conversation.
      if (sheet === "assistant" && selectOpenDashboard(get()) !== null)
        useCollectorChat.getState().leave();
      set((current) => showSheet(current, !isPro && sheet === "stats" ? "paywall" : sheet));
    },
    openCollectorChat: (editId) => {
      useCollectorChat.getState().begin(editId);
      set((current) => showSheet(current, "assistant"));
    },
    openShareCollector: (id) =>
      set((current) => ({ ...showSheet(current, "share-collector"), shareCollectorId: id })),
    settingsStart: null,
    openSettingsAt: (category) =>
      set((current) => ({ ...showSheet(current, "settings"), settingsStart: category })),
    clearSettingsStart: () => set({ settingsStart: null }),
    openNewTab: () => {
      set((current) => ({
        ...showSheet(current, "assistant"),
        blankTab: true,
        activeDashboardId: null,
      }));
    },
    clearFavoriteFocus: () => set({ focusFavoriteId: null }),
    openSiteSheet: (sheet, site, name, favoriteId) => {
      set((current) => ({
        ...showSheet(current, sheet),
        sheetSite: site,
        sheetSiteName: name,
        sheetSiteFavoriteId: favoriteId ?? null,
      }));
    },
    closeSheet: () =>
      set((current) => {
        const closedDashboard =
          current.sheet === "collector-dashboard" && current.activeDashboardId !== null
            ? withoutDashboardTab(current, current.activeDashboardId)
            : {};
        const trail = current.sheetTrail[current.sheetTrail.length - 1];
        if (trail !== undefined) {
          return {
            ...closedDashboard,
            sheet: trail,
            sheetTrail: current.sheetTrail.slice(0, -1),
            shareCollectorId: null,
          };
        }
        const back =
          isSettingsChild(current.sheet) || isTabsChild(current.sheet)
            ? current.sheetParent
            : "none";
        const focus = isSiteSheet(current.sheet) && back === "settings";
        return {
          ...closedDashboard,
          sheet: back,
          sheetParent: "none",
          sheetTrail: [],
          recipeFocus: null,
          sheetSite: null,
          sheetSiteName: null,
          sheetSiteFavoriteId: null,
          shareCollectorId: null,
          ...(focus && current.sheetSiteFavoriteId
            ? { focusFavoriteId: current.sheetSiteFavoriteId }
            : {}),
        };
      }),

    openRecipe: (recipeId) => {
      get().openSheet("recipes");
      set({ recipeFocus: recipeId });
    },

    resetGuide: async () => {
      try {
        await library.resetOnboarding();
        set((current) => ({
          onboardingOpen: true,
          state: current.state && { ...current.state, onboarded: false },
        }));
      } catch (error) {
        set({ error: appError(error) });
      }
    },

    finishGuide: async () => {
      set({ onboardingOpen: false });
      try {
        await library.completeOnboarding();
        set((current) => ({ state: current.state && { ...current.state, onboarded: true } }));
      } catch (error) {
        set({ error: appError(error) });
      }
    },

    openAddress: (url) => {
      // Where a drop wants the page is only known now; the address is cleaned a moment later.
      const { tileIntent } = get();
      return cleanOrKeep(url)
        .then((address) => {
          set({ tileIntent });
          startSession(address, "typed");
          set({ tileIntent: null });
          recordHistory(address).catch((error: unknown) => set({ error: appError(error) }));
        })
        .catch((error: unknown) => set({ error: appError(error) }));
    },

    recordVisit: (url) => void recordHistory(url).catch(() => {}),

    openSearch: (url) => startSession(url, "typed"),

    openFavorite: (favorite) =>
      openPickedPage(
        favorite.url,
        hubForFavorite(get().sites, favorite.url)?.recipeId ?? null,
        favoriteStartUrl(favorite),
        favorite.separateSignIn ? favorite.id : undefined,
      ),

    openHubTab: (url, hubId) => openPickedPage(url, hubId),

    openHistory: (url) => {
      const live = findTypedSession(get().sessions, url);
      if (live) void fetchIcons([url]);
      if (live) switchTo(live.id);
      else get().openAddress(url);
    },

    openChat: (chat, url) => {
      const live = get().sessions.find(
        (session) => session.url !== null && siteOf(session.url) === chat.domain,
      );
      if (live) switchTo(live.id);
      else startSession(url ?? `https://${chat.domain}/`, "typed");
      useChat.getState().resume(chat.id);
      get().openSheet("assistant");
    },

    openSession: (id) => {
      if (get().dashboardTabs.some((tab) => tab.id === id)) {
        set({ activeDashboardId: id, blankTab: true, sheet: "none", sheetTrail: [] });
      } else if (get().sessions.some((session) => session.id === id)) switchTo(id);
    },
    openDashboardTab: (id, name) =>
      set((current) => {
        const opened = {
          dashboardTabs: current.dashboardTabs.some((tab) => tab.id === id)
            ? current.dashboardTabs
            : [...current.dashboardTabs, { id, name }],
          activeDashboardId: id,
          blankTab: true,
        };
        // From a collector page the dashboard opens above it, so Back returns there.
        return isCollectorPage(current.sheet)
          ? { ...opened, ...showSheet(current, "collector-dashboard") }
          : { ...opened, sheet: "none", sheetTrail: [] };
      }),
    openWidgetTarget: (route, name) => {
      if (route.kind === "local") {
        set({ widgetTarget: null });
        get().openSheet("collector-widgets");
      } else {
        get().openDashboardTab(route.collectorId, name ?? route.collectorId);
        set({ widgetTarget: route });
      }
    },
    clearWidgetTarget: () => set({ widgetTarget: null }),
    closeDashboardTab: (id) => {
      const current = get();
      if (current.sheet === "collector-dashboard" && current.activeDashboardId === id) {
        current.closeSheet();
      } else set((state) => withoutDashboardTab(state, id));
    },

    goBack: async () => {
      const page = selectPage(get());
      if (!page) return;
      if (page.unopened !== null) {
        leaveSession(page.id);
        return;
      }
      if (page.failureReason !== null) {
        if (!page.painted) {
          if (leaveSession(page.id)) return;
        } else {
          set((current) => ({
            sessions: current.sessions.map((session) =>
              session.id === page.id
                ? { ...session, failureReason: null, failedUrl: null }
                : session,
            ),
          }));
          // The page that worked is still there: only the error is on top of it.
          if (page.url !== page.failedUrl) {
            await siteView.dismissFailure();
            return;
          }
        }
      }
      if (page.canGoBack || page.restoredBack.length === 0) {
        await siteView.goBack();
        return;
      }
      const behind = page.restoredBack[page.restoredBack.length - 1];
      const rest = page.restoredBack.slice(0, -1);
      startSession(behind, page.source, undefined, page.hubId, rest, page.favoriteId);
      get().closeSession(page.id);
    },

    leavePage: (url) => {
      const page = selectPage(get());
      if (!page) return;
      try {
        if (new URL(url).origin !== new URL(page.url ?? page.openedUrl).origin) return;
      } catch {
        return;
      }
      startSession(url, page.source, undefined, page.hubId, [], page.favoriteId);
      get().closeSession(page.id);
    },

    closeSession: (id) => {
      if (get().dashboardTabs.some((tab) => tab.id === id)) {
        get().closeDashboardTab(id);
        return;
      }
      const { sessions, activeId, layout } = get();
      if (!sessions.some((session) => session.id === id)) return;
      const tiled = layout !== null && contains(layout, id);
      const remaining = withoutSessions(layout, activeId, [id]);
      const next = tiled
        ? remaining.activeId
        : id === activeId
          ? tabAfterClose(sessions, id)
          : activeId;
      void siteView.close(id).catch(() => {});
      set((current) => ({
        sessions: current.sessions.filter((session) => session.id !== id),
        closedTabs: rememberClosed(
          current.closedTabs,
          current.sessions.filter((session) => session.id === id),
          Date.now(),
        ),
        activeId: next,
        layout: remaining.layout,
        action:
          next !== null && next !== activeId
            ? { nonce: ++nonce, type: "activate", id: next }
            : current.action,
      }));
    },

    resetSession: (id) => {
      const session = get().sessions.find((entry) => entry.id === id);
      if (!session) return;
      const { layout } = get();
      if (layout !== null && contains(layout, id)) {
        set({ tileIntent: { target: id, drop: "center" } });
      }
      startSession(
        session.openedUrl,
        session.source,
        undefined,
        session.hubId,
        [],
        session.favoriteId,
      );
      set({ tileIntent: null });
      const closedTabs = get().closedTabs;
      get().closeSession(id);
      set({ closedTabs });
    },

    closeOtherSessions: () => {
      const { sessions, activeId } = get();
      const doomed = hiddenTabIds(sessions, activeId);
      if (doomed.length === 0) return;
      doomed.forEach((id) => void siteView.close(id).catch(() => {}));
      get().forgetSessions(doomed);
    },

    moveSession: (id, toIndex) => {
      set((current) => ({ sessions: moveTab(current.sessions, id, toIndex) }));
    },

    dropPage: async (page, target, drop) => {
      const fresh = target === null || page.kind === "folder";
      set(fresh ? { layout: null, tileIntent: null } : { tileIntent: { target, drop } });
      let opened: Promise<void> | undefined;
      if (page.kind === "favorite") get().openFavorite(page.favorite);
      else if (page.kind === "address") opened = get().openAddress(page.url);
      else if (page.kind === "folder") get().openFolder(page.name);
      else get().openSession(page.id);
      set({ tileIntent: null });
      await opened;
    },

    focusWindow: (heading) => {
      const { layout, activeId } = get();
      const next = layout && activeId ? neighborOf(layout, activeId, heading) : null;
      if (next) switchTo(next);
    },

    focusNextWindow: (step) => {
      const { layout, activeId } = get();
      if (!layout) return;
      const order = leaves(layout);
      const at = Math.max(order.indexOf(activeId ?? ""), 0);
      switchTo(order[(at + step + order.length) % order.length]);
    },

    closeWindow: () => {
      const { layout, activeId } = get();
      if (layout && activeId) get().closeSession(activeId);
    },

    keepOnlyWindow: () => set({ layout: null }),

    swapWindow: (heading) => {
      const { layout, activeId } = get();
      const other = layout && activeId ? neighborOf(layout, activeId, heading) : null;
      if (layout && activeId && other) set({ layout: swapPanes(layout, activeId, other) });
    },

    resizeWindow: (delta) => {
      const { layout, activeId } = get();
      if (layout && activeId) set({ layout: resizePane(layout, activeId, delta) });
    },

    resizeSplit: (path, ratio) =>
      set((current) => ({ layout: current.layout && setRatio(current.layout, path, ratio) })),

    equalizeWindows: () =>
      set((current) => ({ layout: current.layout && equalize(current.layout) })),

    flipWindow: () => {
      const { layout, activeId } = get();
      if (layout && activeId) set({ layout: flipPane(layout, activeId) });
    },

    arrangeWindows: (arrangement) =>
      set((current) => ({ layout: current.layout && arrange(current.layout, arrangement) })),

    openFolder: (name) => {
      const key = folderKey(name);
      const members = selectQuickFavorites(get()).filter(
        (favorite) => folderKey(favorite.folder) === key,
      );
      const saved = selectQuickFolders(get()).find((folder) => folderKey(folder.name) === key);
      const tiles = tilesForFolder(
        saved?.layout ?? null,
        members.map((favorite) => ({ url: favorite.url, start: favoriteStartUrl(favorite) })),
      );
      if (tiles === null) {
        if (members.length > 0) get().openFavorite(members[0]);
        return;
      }
      const now = Date.now();
      const taken = new Set<string>();
      const created: Session[] = [];
      const opens: { id: string; url: string; favoriteId?: string }[] = [];
      const claimed = new Set<string>();
      const ids = tileUrls(tiles).map((url) => {
        const favorite = members.find(
          (member) =>
            !claimed.has(member.id) && (favoriteStartUrl(member) === url || member.url === url),
        );
        if (favorite) claimed.add(favorite.id);
        const favoriteId = favorite?.separateSignIn ? favorite.id : undefined;
        const live = findFavoriteSession(
          get().sessions.filter((session) => !taken.has(session.id)),
          url,
          null,
          favoriteId,
        );
        const id = live?.id ?? crypto.randomUUID();
        taken.add(id);
        if (!live) {
          const returnTo = get().activeId;
          created.push({
            ...newSession(id, "favorite", url, now, null, [], favoriteId),
            returnTo,
          });
          opens.push({ id, url, favoriteId });
        }
        return id;
      });
      const layout = asLayout(fromTiles(tiles, (_url, index) => ids[index]));
      set((current) => ({
        sessions: [...current.sessions, ...created],
        layout,
        activeId: ids[0],
        blankTab: false,
        sheet: "none",
        sheetTrail: [],
        tileIntent: null,
        action:
          opens.length > 0
            ? {
                nonce: ++nonce,
                type: "openAll",
                opens,
                focus: ids[0],
                previousId: current.activeId,
              }
            : { nonce: ++nonce, type: "activate", id: ids[0] },
      }));
      get().trimSessions("routine");
    },

    saveWindowsToFolder: async (name) => {
      const { layout, sessions, state, incognito } = get();
      if (incognito.active || layout === null || state === null) return false;
      const next = windowsToFolder(
        name,
        layout,
        (id) => sessions.find((session) => session.id === id)?.openedUrl ?? null,
        state.favorites.map(asInput),
        state.folders,
      );
      return next !== null && get().saveFolders(next.folders, next.favorites);
    },

    reopenClosedTab: (id) => {
      const tab = get().closedTabs.find((entry) => entry.id === id);
      if (!tab) return;
      set((current) => ({ closedTabs: withoutClosed(current.closedTabs, id) }));
      const live = get().sessions.find(
        (session) =>
          session.hubId === tab.hubId &&
          session.favoriteId === tab.favoriteId &&
          (session.url ?? session.openedUrl) === tab.url,
      );
      if (live) switchTo(live.id);
      else startSession(tab.url, tab.source, undefined, tab.hubId, [], tab.favoriteId);
    },

    setSessionState: (page) =>
      set((current) => ({
        sessions: current.sessions.map((session) =>
          session.id === page.session ? applyState(session, page) : session,
        ),
      })),
    setSessionFailure: (id, reason, url) =>
      set((current) => ({
        sessions: current.sessions.map((session) =>
          session.id === id ? failSession(session, reason, url) : session,
        ),
      })),

    restartPage: (id) =>
      set((current) => ({
        sessions: current.sessions.map((session) =>
          session.id === id ? restartSession(session) : session,
        ),
      })),

    refuseSession: (id) =>
      set((current) => ({
        sessions: current.sessions.map((session) =>
          session.id === id ? holdSession(session, "refused") : session,
        ),
      })),

    reopenSession: (id) =>
      set((current) => {
        const held = current.sessions.find((session) => session.id === id);
        if (held?.unopened !== "refused") return current;
        const now = Date.now();
        return {
          sessions: current.sessions.map((session) =>
            session === held ? { ...restartSession(held, now), openedAt: now } : session,
          ),
          action: {
            nonce: ++nonce,
            type: "open",
            id,
            url: held.openedUrl,
            favoriteId: held.favoriteId,
            previousId: held.returnTo,
            previousLayout: current.layout,
          },
        };
      }),

    holdForHttp: (id, url) =>
      set((current) => ({
        sessions: current.sessions.map((session) => {
          if (session.id !== id) return session;
          // A drawn page stays as it is; only its wait for the new address ends.
          return session.painted
            ? { ...session, loading: false, loadStartedAt: null }
            : holdSession(session, "asking", url);
        }),
      })),

    declineHttp: (id) => {
      const held = get().sessions.find((session) => session.id === id);
      // A page that was already drawn stays, and Reload is for it again.
      if (held?.painted && get().activeId === id) void siteView.dismissFailure().catch(() => {});
      if (held?.unopened !== "asking" || leaveSession(id)) return;
      set((current) => ({
        sessions: current.sessions.map((session) =>
          session.id === id ? holdSession(session, "declined") : session,
        ),
      }));
    },

    sessionOpenFailed: (id) =>
      set((current) => {
        const action = current.action;
        const failed = action?.type === "open" && action.id === id ? action : null;
        const previousId =
          failed?.previousId ?? (action?.type === "openAll" ? action.previousId : null);
        const sessions = current.sessions.filter((session) => session.id !== id);
        const wasFront = current.activeId === id;
        const front = wasFront
          ? sessions.some((session) => session.id === previousId)
            ? previousId
            : (sessions[0]?.id ?? null)
          : current.activeId;
        // A page that failed to open gives its window back to the page it had replaced.
        const base = failed && wasFront ? failed.previousLayout : current.layout;
        const missing = base
          ? leaves(base).filter((window) => !sessions.some((session) => session.id === window))
          : [];
        const remaining = withoutSessions(base, front, missing);
        return { sessions, activeId: remaining.activeId, layout: remaining.layout };
      }),

    forgetSessions: (ids) =>
      set((current) => {
        const frontGone = ids.includes(current.activeId ?? "");
        const remaining = withoutSessions(current.layout, current.activeId, ids);
        const activeId =
          current.layout === null ? (frontGone ? null : current.activeId) : remaining.activeId;
        return {
          sessions: current.sessions.filter((session) => !ids.includes(session.id)),
          closedTabs: rememberClosed(
            current.closedTabs,
            current.sessions.filter((session) => ids.includes(session.id)),
            Date.now(),
          ),
          activeId,
          layout: remaining.layout,
          action:
            frontGone && activeId !== null
              ? { nonce: ++nonce, type: "activate", id: activeId }
              : current.action,
        };
      }),

    trimSessions: (pressure) => {
      const { sessions, activeId, layout } = get();
      const doomed = sessionsToClose(
        sessions,
        activeId,
        Date.now(),
        pressure,
        selectQuickAccessFavorites(get()),
        get().sites,
        layout ? leaves(layout) : [],
      );
      if (doomed.length === 0) return;
      doomed.forEach((id) => void siteView.close(id).catch(() => {}));
      get().forgetSessions(doomed);
    },

    reportError: (error) => set({ error }),

    saveFavorites: async (favorites) => {
      try {
        const saved = await library.setFavorites(
          favorites,
          createTranslator(selectLocale(get()))("favoriteLock.reason"),
        );
        if (!saved) return false;
        adoptFavorites(saved);
        return true;
      } catch (error) {
        set({ error: appError(error) });
        return false;
      }
    },

    saveFolders: async (folders, favorites) => {
      try {
        if (favorites) {
          const saved = await library.setFavorites(
            favorites,
            createTranslator(selectLocale(get()))("favoriteLock.reason"),
          );
          if (!saved) return false;
          adoptFavorites(saved);
        }
        const saved = await library.setFolders(folders);
        set((current) => ({
          state: current.state && { ...current.state, folders: saved },
          error: null,
        }));
        return true;
      } catch (error) {
        set({ error: appError(error) });
        return false;
      }
    },

    setSiteFavorite: async (recipeId, favorite) => {
      const before = get().sites;
      set({ sites: updateSite(before, recipeId, (site) => ({ ...site, favorite })) });
      try {
        adoptFavorites(await library.setSiteFavorite(recipeId, favorite));
      } catch (error) {
        set({ sites: before, error: appError(error) });
      }
    },

    removeHistory: async (url) => {
      try {
        const history = await library.removeHistory(url);
        set((current) => ({ state: current.state && { ...current.state, history } }));
      } catch (error) {
        set({ error: appError(error) });
      }
    },

    clearHistory: async () => {
      try {
        await library.clearHistory();
        set((current) => ({
          state: current.state && { ...current.state, history: [], lastUrl: null },
          closedTabs: [],
        }));
      } catch (error) {
        set({ error: appError(error) });
      }
    },
    forgetProfileData: async () => {
      try {
        await library.forgetProfileData();
        set((current) => ({
          sessions: [],
          dashboardTabs: [],
          closedTabs: [],
          activeId: null,
          blankTab: true,
          state: current.state
            ? { ...current.state, history: [], lastUrl: null, lastBack: [] }
            : current.state,
        }));
      } catch (error) {
        set({ error: appError(error) });
      }
    },

    setForgetKeepSites: async (sites) => {
      try {
        const forgetKeepSites = await library.setForgetKeepSites(sites);
        set((current) => ({
          state: current.state && { ...current.state, forgetKeepSites },
        }));
      } catch (error) {
        set({ error: appError(error) });
      }
    },

    setForgetOnExit: async (forgetOnExit) => {
      try {
        await library.setForgetOnExit(forgetOnExit);
        set((current) => ({
          state: current.state && { ...current.state, forgetOnExit },
        }));
      } catch (error) {
        set({ error: appError(error) });
      }
    },

    setAutoClearIdleMinutes: async (minutes) => {
      try {
        const autoClearIdleMinutes = await library.setAutoClearIdleMinutes(minutes);
        set((current) => ({
          state: current.state && { ...current.state, autoClearIdleMinutes },
        }));
      } catch (error) {
        set({ error: appError(error) });
      }
    },

    saveBookmark: async (folder) => {
      const page = selectPage(get());
      if (!page || get().incognito.active) return;
      const url = page.url ?? page.openedUrl;
      const title = page.title?.trim() || displayHost(url);
      if (await replaceBookmarks(() => library.setBookmark(url, title, folder))) {
        void fetchIcons([url]);
      }
    },

    openBookmark: (url) => {
      const live = get().sessions.find(
        (session) => session.hubId === null && (session.url ?? session.openedUrl) === url,
      );
      if (live) switchTo(live.id);
      else startSession(url, "typed");
    },

    removeBookmark: async (url) => {
      await replaceBookmarks(() => library.removeBookmark(url));
    },

    bookmarkToFavorite: async (url) => {
      const next = addPageAsFavorite(get().state?.favorites ?? [], url);
      if (next && (await get().saveFavorites(next))) await get().removeBookmark(url);
    },

    moveBookmark: async (url, folder) => {
      await replaceBookmarks(() => library.moveBookmark(url, folder));
    },

    addBookmarkFolder: (name) => replaceBookmarks(() => library.addBookmarkFolder(name)),

    renameBookmarkFolder: (from, to) =>
      replaceBookmarks(() => library.renameBookmarkFolder(from, to)),

    removeBookmarkFolder: async (name) => {
      await replaceBookmarks(() => library.removeBookmarkFolder(name));
    },

    setTheme: async (theme) => {
      const previous = get().state?.theme;
      set((current) => ({ state: current.state && { ...current.state, theme } }));
      try {
        await library.setTheme(theme);
        await siteView.setColorScheme(theme);
      } catch (error) {
        set((current) => ({
          state: current.state && previous ? { ...current.state, theme: previous } : current.state,
          error: appError(error),
        }));
      }
    },

    setLocale: async (locale) => {
      await loadMessages(resolveLocale(locale) ?? DEVICE_LOCALE);
      const previous = get().state?.locale ?? null;
      set((current) => ({ state: current.state && { ...current.state, locale } }));
      try {
        await library.setLocale(locale);
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous !== undefined
              ? { ...current.state, locale: previous }
              : current.state,
          error: appError(error),
        }));
      }
    },

    setSearchEngine: async (engine) => {
      const previous = get().state?.searchEngine;
      set((current) => ({ state: current.state && { ...current.state, searchEngine: engine } }));
      try {
        await library.setSearchEngine(engine);
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous !== undefined
              ? { ...current.state, searchEngine: previous }
              : current.state,
          error: appError(error),
        }));
      }
    },

    setCommandBarMode: async (commandBarMode) => {
      const previous = get().state?.commandBarMode;
      set((current) => ({ state: current.state && { ...current.state, commandBarMode } }));
      try {
        await library.setCommandBarMode(commandBarMode);
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous !== undefined
              ? { ...current.state, commandBarMode: previous }
              : current.state,
          error: appError(error),
        }));
      }
    },

    setSheetTools: async (sheetTools) => {
      const previous = get().state?.sheetTools;
      set((current) => ({ state: current.state && { ...current.state, sheetTools } }));
      try {
        await library.setSheetTools(sheetTools);
      } catch (error) {
        set((current) => ({
          state: current.state && { ...current.state, sheetTools: previous ?? null },
          error: appError(error),
        }));
      }
    },

    setStartPage: async (startPage) => {
      const previous = get().state?.startPage;
      set((current) => ({ state: current.state && { ...current.state, startPage } }));
      try {
        await library.setStartPage(startPage);
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous !== undefined
              ? { ...current.state, startPage: previous }
              : current.state,
          error: appError(error),
        }));
      }
    },
    setPageZoom: async (site, percent) => {
      const previous = get().state?.pageZooms;
      set((current) => ({
        state: current.state && {
          ...current.state,
          pageZooms: { ...current.state.pageZooms, [site]: percent },
        },
      }));
      try {
        await library.setPageZoom(site, percent);
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous ? { ...current.state, pageZooms: previous } : current.state,
          error: appError(error),
        }));
      }
    },

    setAdBlock: async (enabled) => {
      const previous = get().state?.adBlock;
      set((current) => ({ state: current.state && { ...current.state, adBlock: enabled } }));
      try {
        const accepted = await library.setAdBlock(enabled);
        if (!accepted && previous !== undefined) {
          set((current) => ({
            state: current.state && { ...current.state, adBlock: previous },
          }));
        }
        return accepted;
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous !== undefined
              ? { ...current.state, adBlock: previous }
              : current.state,
          error: appError(error),
        }));
        return false;
      }
    },
    setCookieNotices: async (enabled) => {
      const previous = get().state?.cookieNotices;
      set((current) => ({
        state: current.state && { ...current.state, cookieNotices: enabled },
      }));
      try {
        await library.setCookieNotices(enabled);
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous !== undefined
              ? { ...current.state, cookieNotices: previous }
              : current.state,
          error: appError(error),
        }));
      }
    },
    setBlockCategory: async (category, enabled, reason) => {
      try {
        const accepted = await library.setBlockCategory(category, enabled, reason);
        if (accepted) {
          set((current) => ({
            state: current.state && {
              ...current.state,
              blockCategories: enabled
                ? [...new Set([...current.state.blockCategories, category])]
                : current.state.blockCategories.filter((item) => item !== category),
            },
          }));
        }
        return accepted;
      } catch (error) {
        set({ error: appError(error) });
        return false;
      }
    },
    setUserFilters: async (text) => {
      try {
        const report = await library.setUserFilters(text);
        set((current) => ({
          state: current.state && { ...current.state, userFilters: text.trim() !== "" },
        }));
        return report;
      } catch (error) {
        set({ error: appError(error) });
        return null;
      }
    },

    setPreloadFavorites: async (enabled) => {
      const previous = get().state?.preloadFavorites;
      set((current) => ({
        state: current.state && { ...current.state, preloadFavorites: enabled },
      }));
      try {
        await library.setPreloadFavorites(enabled);
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous !== undefined
              ? { ...current.state, preloadFavorites: previous }
              : current.state,
          error: appError(error),
        }));
      }
    },

    warmFavorites: async () => {
      const ready = () => {
        const { state, incognito, activeId, blankTab, layout, sessions } = get();
        return (
          state?.preloadFavorites === true &&
          !incognito.active &&
          activeId !== null &&
          !blankTab &&
          layout === null &&
          !sessions.some((session) => session.playing)
        );
      };
      if (!ready()) return;
      let sites: SiteUsage[] = [];
      try {
        sites = (await usage.report(localDay(new Date()), WARM_USAGE_DAYS)).sites;
      } catch {
        // Without usage the order of the favorites decides.
      }
      const frontId = get().activeId;
      if (!ready() || frontId === null) return;
      const { state, sessions, sites: installed } = get();
      const picks = pickWarmFavorites(
        (state?.favorites ?? []).filter(
          (favorite) => hubForFavorite(installed, favorite.url) === undefined,
        ),
        sessions,
        sites,
      );
      if (picks.length === 0) return;
      const now = Date.now();
      const opens = picks.map((favorite) => ({
        id: crypto.randomUUID(),
        url: favoriteStartUrl(favorite),
        favoriteId: favorite.separateSignIn ? favorite.id : undefined,
      }));
      set((current) => ({
        sessions: [
          ...current.sessions,
          ...opens.map(({ id, url, favoriteId }) =>
            newSession(id, "favorite", url, now, null, [], favoriteId),
          ),
        ],
        action: { nonce: ++nonce, type: "preload", opens },
      }));
    },

    setBlockPopups: async (enabled) => {
      const previous = get().state?.blockPopups;
      set((current) => ({ state: current.state && { ...current.state, blockPopups: enabled } }));
      try {
        await library.setBlockPopups(enabled);
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous !== undefined
              ? { ...current.state, blockPopups: previous }
              : current.state,
          error: appError(error),
        }));
      }
    },

    setAskBeforeHttp: async (enabled) => {
      const previous = get().state?.askBeforeHttp;
      set((current) => ({ state: current.state && { ...current.state, askBeforeHttp: enabled } }));
      try {
        await library.setAskBeforeHttp(enabled);
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous !== undefined
              ? { ...current.state, askBeforeHttp: previous }
              : current.state,
          error: appError(error),
        }));
      }
    },

    loadSites: async () => {
      try {
        set({ sites: await library.getSites(false) });
      } catch (error) {
        set({ error: appError(error) });
      }
    },

    reloadFavorites: async () => {
      try {
        adoptFavorites((await library.getState()).favorites);
      } catch (error) {
        set({ error: appError(error) });
      }
    },

    setSiteOption: async (recipeId, optionId, value) => {
      const before = get().sites;
      set({ sites: updateSite(before, recipeId, (site) => withOption(site, optionId, value)) });
      try {
        await library.setSiteOption(recipeId, optionId, value, false);
      } catch (error) {
        set({ sites: before, error: appError(error) });
      }
    },

    setLocalMuteWords: async (recipeId, ruleId, enabled, words) => {
      const before = get().sites;
      set({
        sites: updateSite(before, recipeId, (site) => ({
          ...site,
          muteTargets: site.muteTargets.map((target) =>
            target.id === ruleId ? { ...target, enabled, words } : target,
          ),
        })),
      });
      try {
        await library.setLocalMuteWords(recipeId, ruleId, enabled, words);
        return true;
      } catch (error) {
        set({ sites: before, error: appError(error) });
        return false;
      }
    },

    setLocalBlockList: async (recipeId, ruleId, blocked, allowed) => {
      const before = get().sites;
      set({
        sites: updateSite(before, recipeId, (site) => ({
          ...site,
          blockLists: site.blockLists.map((list) =>
            list.id === ruleId ? { ...list, blocked, allowed } : list,
          ),
        })),
      });
      try {
        await library.setLocalBlockList(recipeId, ruleId, blocked, allowed);
        return true;
      } catch (error) {
        set({ sites: before, error: appError(error) });
        return false;
      }
    },

    importLocalBlockLists: async (recipeId, text) => {
      try {
        const lists = await library.importLocalBlockLists(recipeId, text);
        set({
          sites: updateSite(get().sites, recipeId, (site) => ({
            ...site,
            blockLists: site.blockLists.map((list) => ({
              ...list,
              blocked: lists[list.id]?.blocked ?? [],
              allowed: lists[list.id]?.allowed ?? [],
            })),
          })),
        });
        return true;
      } catch (error) {
        set({ error: appError(error) });
        return false;
      }
    },

    setBottomMargin: async (pixels) => {
      const previous = get().state?.bottomMargin;
      set((current) => ({
        state: current.state && { ...current.state, bottomMargin: pixels },
      }));
      try {
        await library.setBottomMargin(pixels);
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous !== undefined
              ? { ...current.state, bottomMargin: previous }
              : current.state,
          error: appError(error),
        }));
      }
    },

    setColorPicker: async (enabled) => {
      const previous = get().state?.colorPicker;
      set((current) => ({ state: current.state && { ...current.state, colorPicker: enabled } }));
      if (!enabled) get().endColorPick();
      try {
        await library.setColorPicker(enabled);
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous !== undefined
              ? { ...current.state, colorPicker: previous }
              : current.state,
          error: appError(error),
        }));
      }
    },

    setReferenceOverlay: async (enabled) => {
      const previous = get().state?.referenceOverlay;
      set((current) => ({
        state: current.state && { ...current.state, referenceOverlay: enabled },
      }));
      if (!enabled) get().stopReference();
      try {
        await library.setReferenceOverlay(enabled);
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous !== undefined
              ? { ...current.state, referenceOverlay: previous }
              : current.state,
          error: appError(error),
        }));
      }
    },

    setTechDetector: async (enabled) => {
      const previous = get().state?.techDetector;
      set((current) => ({ state: current.state && { ...current.state, techDetector: enabled } }));
      if (!enabled) get().endTechDetect();
      try {
        await library.setTechDetector(enabled);
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous !== undefined
              ? { ...current.state, techDetector: previous }
              : current.state,
          error: appError(error),
        }));
      }
    },

    setCollectorsButton: async (enabled) => {
      const previous = get().state?.collectorsButton;
      set((current) => ({
        state: current.state && { ...current.state, collectorsButton: enabled },
      }));
      try {
        await library.setCollectorsButton(enabled);
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous !== undefined
              ? { ...current.state, collectorsButton: previous }
              : current.state,
          error: appError(error),
        }));
      }
    },

    setBookmarkButton: async (enabled) => {
      const previous = get().state?.bookmarkButton;
      set((current) => ({ state: current.state && { ...current.state, bookmarkButton: enabled } }));
      try {
        await library.setBookmarkButton(enabled);
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous !== undefined
              ? { ...current.state, bookmarkButton: previous }
              : current.state,
          error: appError(error),
        }));
      }
    },
    setReloadButton: async (enabled) => {
      const previous = get().state?.reloadButton;
      set((current) => ({ state: current.state && { ...current.state, reloadButton: enabled } }));
      try {
        await library.setReloadButton(enabled);
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous !== undefined
              ? { ...current.state, reloadButton: previous }
              : current.state,
          error: appError(error),
        }));
      }
    },

    setCountDownloads: async (enabled) => {
      const previous = get().state?.countDownloads;
      set((current) => ({ state: current.state && { ...current.state, countDownloads: enabled } }));
      try {
        await library.setCountDownloads(enabled);
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous !== undefined
              ? { ...current.state, countDownloads: previous }
              : current.state,
          error: appError(error),
        }));
      }
    },

    setFanButtonHidden: async (button, hidden) => {
      const previous = get().state?.fanHidden;
      const next = (previous ?? []).filter((key) => key !== button);
      if (hidden) next.push(button);
      set((current) => ({ state: current.state && { ...current.state, fanHidden: next } }));
      try {
        await library.setFanButtonHidden(button, hidden);
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous !== undefined
              ? { ...current.state, fanHidden: previous }
              : current.state,
          error: appError(error),
        }));
      }
    },

    startTechDetect: async () => {
      set({ tech: { status: "loading" } });
      try {
        const items = await techDetect.run();
        // Closed while it was reading: leave it closed.
        if (get().tech) set({ tech: { status: "done", items } });
      } catch (error) {
        set({ tech: null, error: appError(error) });
      }
    },

    endTechDetect: () => set({ tech: null }),

    startColorPick: async () => {
      set({ colorPick: { status: "waiting", hex: null } });
      try {
        await colorPick.start();
      } catch (error) {
        set({ colorPick: null, error: appError(error) });
      }
    },

    endColorPick: () => {
      if (get().colorPick?.status === "waiting") void colorPick.cancel().catch(() => {});
      set({ colorPick: null });
    },

    acceptColorPick: async () => {
      try {
        const reading = await colorPick.accept();
        if (get().colorPick?.status !== "waiting") return;
        set({ colorPick: reading.status === "done" ? reading : null });
      } catch (error) {
        set({ colorPick: null });
        get().reportError(appError(error));
      }
    },

    setColorPick: (next) => set({ colorPick: next }),

    pickReference: async () => {
      try {
        const settings = get().reference?.settings ?? (await referenceOverlay.settings());
        set({ reference: { status: "loading", settings } });
        const status = await referenceOverlay.pick(settings);
        if (status === "idle") {
          if (get().reference?.status !== "shown") set({ reference: null });
          return;
        }
        set({ reference: { status, settings } });
      } catch (error) {
        set({ reference: null });
        get().reportError(appError(error));
      }
    },

    setReferenceSettings: async (changes) => {
      const current = get().reference;
      if (!current) return;
      const settings = { ...current.settings, ...changes };
      set({ reference: { ...current, settings } });
      try {
        const status = await referenceOverlay.update(settings);
        if (get().reference) set({ reference: { status, settings } });
      } catch (error) {
        get().reportError(appError(error));
      }
    },

    stopReference: () => {
      if (!get().reference) return;
      set({ reference: null });
      void referenceOverlay.stop().catch(() => {});
    },

    refreshReference: async () => {
      if (get().reference?.status !== "shown") return;
      try {
        const status = await referenceOverlay.read();
        if (status === "idle") set({ reference: null });
        else if (get().reference?.status !== status)
          set((current) => ({ reference: current.reference && { ...current.reference, status } }));
      } catch {
        set({ reference: null });
      }
    },

    setBackButton: async (enabled) => {
      const previous = get().state?.backButton;
      set((current) => ({ state: current.state && { ...current.state, backButton: enabled } }));
      try {
        await library.setBackButton(enabled);
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous !== undefined
              ? { ...current.state, backButton: previous }
              : current.state,
          error: appError(error),
        }));
      }
    },

    setAccessibility: async (changes) => {
      const previous = get().state?.accessibility;
      if (!previous) return;
      const next = { ...previous, ...changes };
      set((current) => ({ state: current.state && { ...current.state, accessibility: next } }));
      try {
        await library.setAccessibility(next);
      } catch (error) {
        set((current) => ({
          state: current.state && { ...current.state, accessibility: previous },
          error: appError(error),
        }));
      }
    },

    setVideoControls: async (changes) => {
      const previous = get().state?.videoControls;
      if (!previous) return;
      const next = { ...previous, ...changes };
      set((current) => ({ state: current.state && { ...current.state, videoControls: next } }));
      try {
        await library.setVideoControls(next);
      } catch (error) {
        set((current) => ({
          state: current.state && { ...current.state, videoControls: previous },
          error: appError(error),
        }));
      }
    },

    setSiteVideoControls: async (site, video) => {
      const previous = get().state?.videoSites;
      if (!previous) return;
      const empty = overrideCount(video) === 0;
      const others = Object.fromEntries(Object.entries(previous).filter(([key]) => key !== site));
      const next = empty ? others : { ...others, [site]: video };
      set((current) => ({ state: current.state && { ...current.state, videoSites: next } }));
      try {
        await library.setSiteVideoControls(site, video);
      } catch (error) {
        set((current) => ({
          state: current.state && { ...current.state, videoSites: previous },
          error: appError(error),
        }));
      }
    },

    setDarkMode: async (changes) => {
      const previous = get().state?.darkMode;
      if (!previous) return;
      const next = { ...previous, ...changes };
      set((current) => ({ state: current.state && { ...current.state, darkMode: next } }));
      try {
        await library.setDarkMode(next);
      } catch (error) {
        set((current) => ({
          state: current.state && { ...current.state, darkMode: previous },
          error: appError(error),
        }));
      }
    },

    setSiteDarkMode: async (site, dark) => {
      const previous = get().state?.darkSites;
      if (!previous) return;
      const empty = overrideCount(dark) === 0;
      const others = Object.fromEntries(Object.entries(previous).filter(([key]) => key !== site));
      const next = empty ? others : { ...others, [site]: dark };
      set((current) => ({ state: current.state && { ...current.state, darkSites: next } }));
      try {
        await library.setSiteDarkMode(site, dark);
      } catch (error) {
        set((current) => ({
          state: current.state && { ...current.state, darkSites: previous },
          error: appError(error),
        }));
      }
    },

    setGrayscale: async (changes) => {
      const previous = get().state?.grayscale;
      if (!previous) return;
      const next = { ...previous, ...changes };
      set((current) => ({ state: current.state && { ...current.state, grayscale: next } }));
      try {
        await library.setGrayscale(next);
      } catch (error) {
        set((current) => ({
          state: current.state && { ...current.state, grayscale: previous },
          error: appError(error),
        }));
      }
    },

    setSiteGrayscale: async (site, mode) => {
      const previous = get().state?.grayscaleSites;
      if (!previous) return;
      const others = Object.fromEntries(Object.entries(previous).filter(([key]) => key !== site));
      const next = mode === null ? others : { ...others, [site]: mode };
      set((current) => ({ state: current.state && { ...current.state, grayscaleSites: next } }));
      try {
        await library.setSiteGrayscale(site, mode);
      } catch (error) {
        set((current) => ({
          state: current.state && { ...current.state, grayscaleSites: previous },
          error: appError(error),
        }));
      }
    },

    setAutoplay: async (mode) => {
      const previous = get().state?.autoplay;
      if (!previous) return;
      set((current) => ({ state: current.state && { ...current.state, autoplay: mode } }));
      try {
        await library.setAutoplay(mode);
      } catch (error) {
        set((current) => ({
          state: current.state && { ...current.state, autoplay: previous },
          error: appError(error),
        }));
      }
    },

    setSiteAutoplay: async (site, mode) => {
      const previous = get().state?.autoplaySites;
      if (!previous) return;
      const others = Object.fromEntries(Object.entries(previous).filter(([key]) => key !== site));
      const next = mode === null ? others : { ...others, [site]: mode };
      set((current) => ({ state: current.state && { ...current.state, autoplaySites: next } }));
      try {
        await library.setSiteAutoplay(site, mode);
      } catch (error) {
        set((current) => ({
          state: current.state && { ...current.state, autoplaySites: previous },
          error: appError(error),
        }));
      }
    },

    setHoverPreview: async (mode) => {
      const previous = get().state?.hoverPreview;
      if (!previous) return;
      set((current) => ({ state: current.state && { ...current.state, hoverPreview: mode } }));
      try {
        await library.setHoverPreview(mode);
      } catch (error) {
        set((current) => ({
          state: current.state && { ...current.state, hoverPreview: previous },
          error: appError(error),
        }));
      }
    },

    setSiteHoverPreview: async (site, mode) => {
      const previous = get().state?.hoverPreviewSites;
      if (!previous) return;
      const others = Object.fromEntries(Object.entries(previous).filter(([key]) => key !== site));
      const next = mode === null ? others : { ...others, [site]: mode };
      set((current) => ({ state: current.state && { ...current.state, hoverPreviewSites: next } }));
      try {
        await library.setSiteHoverPreview(site, mode);
      } catch (error) {
        set((current) => ({
          state: current.state && { ...current.state, hoverPreviewSites: previous },
          error: appError(error),
        }));
      }
    },
    setGpc: async (mode) => {
      const previous = get().state?.gpc;
      if (!previous) return;
      set((current) => ({ state: current.state && { ...current.state, gpc: mode } }));
      try {
        await library.setGpc(mode);
      } catch (error) {
        set((current) => ({
          state: current.state && { ...current.state, gpc: previous },
          error: appError(error),
        }));
      }
    },

    setSiteGpc: async (site, mode) => {
      const previous = get().state?.gpcSites;
      if (!previous) return;
      const others = Object.fromEntries(Object.entries(previous).filter(([key]) => key !== site));
      const next = mode === null ? others : { ...others, [site]: mode };
      set((current) => ({ state: current.state && { ...current.state, gpcSites: next } }));
      try {
        await library.setSiteGpc(site, mode);
      } catch (error) {
        set((current) => ({
          state: current.state && { ...current.state, gpcSites: previous },
          error: appError(error),
        }));
      }
    },

    setSiteBottomMargin: async (recipeId, pixels) => {
      const before = get().sites;
      set({ sites: updateSite(before, recipeId, (site) => ({ ...site, bottomMargin: pixels })) });
      try {
        await library.setSiteBottomMargin(recipeId, pixels);
      } catch (error) {
        set({ sites: before, error: appError(error) });
      }
    },
    setSiteBackgroundMedia: async (site, enabled) => {
      const previous = get().state?.backgroundMediaSites;
      if (!previous) return;
      const without = previous.filter((entry) => entry !== site);
      set((current) => ({
        state: current.state && {
          ...current.state,
          backgroundMediaSites: enabled ? [...without, site] : without,
        },
      }));
      try {
        await library.setSiteBackgroundMedia(site, enabled);
      } catch (error) {
        set((current) => ({
          state: current.state && { ...current.state, backgroundMediaSites: previous },
          error: appError(error),
        }));
      }
    },
    setSitePictureInPicture: async (site, enabled) => {
      const previous = get().state?.pictureInPictureSites;
      if (!previous) return;
      const without = previous.filter((entry) => entry !== site);
      set((current) => ({
        state: current.state && {
          ...current.state,
          pictureInPictureSites: enabled ? [...without, site] : without,
        },
      }));
      try {
        await library.setSitePictureInPicture(site, enabled);
      } catch (error) {
        set((current) => ({
          state: current.state && { ...current.state, pictureInPictureSites: previous },
          error: appError(error),
        }));
      }
    },
    setSiteDesktop: async (site, enabled) => {
      const previous = get().state?.desktopSites;
      if (!previous) return;
      const without = previous.filter((entry) => entry !== site);
      set((current) => ({
        state: current.state && {
          ...current.state,
          desktopSites: enabled ? [...without, site] : without,
        },
      }));
      try {
        await library.setSiteDesktop(site, enabled);
      } catch (error) {
        set((current) => ({
          state: current.state && { ...current.state, desktopSites: previous },
          error: appError(error),
        }));
      }
    },
    setSiteAdBlockDisabled: async (site, disabled) => {
      const previous = get().state?.adBlockDisabledSites;
      if (!previous) return false;
      const without = previous.filter((entry) => entry !== site);
      set((current) => ({
        state: current.state && {
          ...current.state,
          adBlockDisabledSites: disabled ? [...without, site] : without,
        },
      }));
      try {
        const accepted = await library.setAdBlockDisabledSite(site, disabled);
        if (!accepted) {
          set((current) => ({
            state: current.state && { ...current.state, adBlockDisabledSites: previous },
          }));
        }
        return accepted;
      } catch (error) {
        set((current) => ({
          state: current.state && { ...current.state, adBlockDisabledSites: previous },
          error: appError(error),
        }));
        return false;
      }
    },

    setSystemLinks: async (enabled) => {
      const previous = get().state?.systemLinks;
      set((current) => ({ state: current.state && { ...current.state, systemLinks: enabled } }));
      try {
        await library.setSystemLinks(enabled);
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous !== undefined
              ? { ...current.state, systemLinks: previous }
              : current.state,
          error: appError(error),
        }));
      }
    },
    setSiteSystemLinkDisabled: async (site, disabled) => {
      const previous = get().state?.systemLinkDisabledSites;
      if (!previous) return;
      const without = previous.filter((entry) => entry !== site);
      set((current) => ({
        state: current.state && {
          ...current.state,
          systemLinkDisabledSites: disabled ? [...without, site] : without,
        },
      }));
      try {
        await library.setSystemLinkDisabledSite(site, disabled);
      } catch (error) {
        set((current) => ({
          state: current.state && { ...current.state, systemLinkDisabledSites: previous },
          error: appError(error),
        }));
      }
    },
    setFabEdge: (fabEdge) => set({ fabEdge }),

    setAiPreview: async (enabled) => {
      const previous = get().state?.aiPreview;
      set((current) => ({ state: current.state && { ...current.state, aiPreview: enabled } }));
      try {
        await assistantIpc.setPreview(enabled);
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous !== undefined
              ? { ...current.state, aiPreview: previous }
              : current.state,
          error: appError(error),
        }));
      }
    },

    setAiCompactSnapshot: async (enabled) => {
      const previous = get().state?.aiCompactSnapshot;
      set((current) => ({
        state: current.state && { ...current.state, aiCompactSnapshot: enabled },
      }));
      try {
        await assistantIpc.setCompactSnapshot(enabled);
      } catch (error) {
        set((current) => ({
          state:
            current.state && previous !== undefined
              ? { ...current.state, aiCompactSnapshot: previous }
              : current.state,
          error: appError(error),
        }));
      }
    },

    loadAi: async () => {
      try {
        set({ aiState: await ai.state() });
      } catch {
        // routing then treats the provider as missing; Settings shows the real error
      }
    },

    editRequest: (text) => dispatch({ type: "edit", text }),

    submitRequest: async (request, turnId = crypto.randomUUID()) => {
      dispatch({ type: "submit", request, turnId });
      const started = get().assistant;
      if (started.status !== "preparing") return;
      const url = selectPage(get())?.url;
      const domain = url ? siteOf(url) : null;
      if (domain) useChat.getState().begin(domain);
      const chat = selectActiveChat(useChat.getState());
      const earlier = earlierOf(chat, turnId);
      try {
        const prepared = await assistantIpc.prepare(started.request, earlier, chat?.id ?? null);
        // The site Rust read from the page is the authority for which chat this is.
        if (prepared.domain !== domain) useChat.getState().begin(prepared.domain);
        const current = get().assistant;
        if (current.status !== "preparing" || current.request !== started.request) {
          dropJob(prepared.id);
          return;
        }
        const preview = get().state?.aiPreview ?? true;
        dispatch({ type: "prepared", prepared, preview });
        if (!preview) await runSend(prepared);
      } catch (error) {
        if (showProPaywall(error)) return;
        const current = get().assistant;
        if (current.status === "preparing" && current.request === started.request) {
          dispatch({ type: "failed", error });
        }
      }
    },

    confirmSend: async () => {
      const current = get().assistant;
      if (current.status !== "preview") return;
      dispatch({ type: "send" });
      await runSend(current.prepared);
    },

    acceptProposal: async () => {
      const current = get().assistant;
      if (current.status !== "proposal") return;
      const id = current.proposal.id;
      dispatch({ type: "accept" });
      try {
        await assistantIpc.accept(id);
        await get().loadSites();
        dispatch({ type: "accepted" });
      } catch (error) {
        if (showProPaywall(error)) return;
        dispatch({ type: "failed", error });
      }
    },

    rejectProposal: async () => {
      const current = get().assistant;
      if (current.status !== "proposal") return;
      dispatch({ type: "reject" });
      dropJob(current.proposal.id);
    },

    cancelAssistant: (keepText) => {
      const current = get().assistant;
      dropJob(pendingJobId(current));
      if (current.status === "proposal") dispatch({ type: "reject" });
      dispatch({ type: "reset", keepText });
    },

    retryAssistant: async () => {
      const current = get().assistant;
      if (current.status !== "error") return;
      dropJob(current.jobId);
      await get().submitRequest(current.request, current.turnId);
    },

    enterIncognito: async () => {
      if (get().incognito.busy) return;
      setIncognitoBusy(true);
      try {
        const favorites = await incognitoIpc.enter(translate()("incognito.authReason"));
        if (!favorites) {
          setIncognitoBusy(false);
          return;
        }
        const folders = await incognitoIpc.folders();
        normalSessions = new Set(get().sessions.map((session) => session.id));
        set({
          incognito: { active: true, favorites, folders, busy: false },
          error: null,
          blankTab: true,
        });
        resetChats();
        get().trimSessions("routine");
        set({ closedTabs: [] });
        applyIcons();
        void fetchIcons(favorites.map((favorite) => favorite.url));
      } catch (error) {
        setIncognitoBusy(false);
        set({ error: appError(error) });
      }
    },

    exitIncognito: async () => {
      if (get().incognito.busy) return;
      setIncognitoBusy(true);
      try {
        // First, while nothing is recorded yet: a private page that finished loading just after the
        // switch would be saved as the last page.
        await closeIncognitoSessions();
        await incognitoIpc.exit();
        set({
          incognito: { active: false, favorites: [], folders: [], busy: false },
          incognitoSites: [],
          blankTab: true,
        });
        resetChats();
        get().trimSessions("routine");
        set({ closedTabs: [] });
      } catch (error) {
        setIncognitoBusy(false);
        set({ error: appError(error) });
      }
    },

    unlockIncognito: async () => {
      // Entering incognito already passed the check, so its own screens need no second one.
      if (get().incognito.active) return true;
      try {
        return await incognitoIpc.unlock(translate()("incognito.unlockReason"));
      } catch (error) {
        set({ error: appError(error) });
        return false;
      }
    },

    forgetIncognitoFavorites: () =>
      set((current) =>
        current.incognito.active
          ? current
          : { incognito: { ...current.incognito, favorites: [], folders: [] } },
      ),

    forgetIncognitoSites: () => set({ incognitoSites: [] }),

    loadIncognitoFavorites: async () => {
      try {
        const [favorites, folders] = await Promise.all([
          incognitoIpc.favorites(),
          incognitoIpc.folders(),
        ]);
        set((current) => ({ incognito: { ...current.incognito, favorites, folders } }));
        applyIcons();
        void fetchIcons(favorites.map((favorite) => favorite.url));
      } catch (error) {
        set({ error: appError(error) });
      }
    },

    saveIncognitoFavorites: async (favorites) => {
      try {
        adoptIncognitoFavorites(await incognitoIpc.setFavorites(favorites));
        return true;
      } catch (error) {
        set({ error: appError(error) });
        return false;
      }
    },

    saveIncognitoFolders: async (folders, favorites) => {
      try {
        if (favorites) adoptIncognitoFavorites(await incognitoIpc.setFavorites(favorites));
        const saved = await incognitoIpc.setFolders(folders);
        set((current) => ({ incognito: { ...current.incognito, folders: saved }, error: null }));
        return true;
      } catch (error) {
        set({ error: appError(error) });
        return false;
      }
    },

    loadIncognitoSites: async () => {
      try {
        set({ incognitoSites: await library.getSites(true) });
      } catch (error) {
        set({ error: appError(error) });
      }
    },

    setIncognitoSiteOption: async (recipeId, optionId, value) => {
      const before = get().incognitoSites;
      set({
        incognitoSites: updateSite(before, recipeId, (site) => withOption(site, optionId, value)),
      });
      try {
        await library.setSiteOption(recipeId, optionId, value, true);
      } catch (error) {
        set({ incognitoSites: before, error: appError(error) });
      }
    },

    createProfile: async (input) => {
      try {
        set({ profiles: await profilesIpc.create(input), error: null });
        return true;
      } catch (error) {
        set({ error: appError(error) });
        return false;
      }
    },

    updateProfile: async (id, input) => {
      try {
        set({ profiles: await profilesIpc.update(id, input), error: null });
        return true;
      } catch (error) {
        set({ error: appError(error) });
        return false;
      }
    },

    deleteProfile: async (id) => {
      try {
        set({ profiles: await profilesIpc.remove(id), error: null });
        forgetProfile(id, PROFILE_STORAGE);
      } catch (error) {
        set({ error: appError(error) });
      }
    },

    switchProfile: async (id) => {
      const { profiles, profileSwitching } = get();
      if (!profiles || profileSwitching || id === profiles.active) return;
      set({ profileSwitching: true });
      get().cancelAssistant();
      // The pages belong to the profile being left: none may outlive the reload.
      const ids = get().sessions.map((session) => session.id);
      await Promise.all(ids.map((session) => siteView.close(session).catch(() => {})));
      get().forgetSessions(ids);
      try {
        await profilesIpc.switchTo(id);
        rememberProfile(id, PROFILE_STORAGE);
        window.location.reload();
      } catch (error) {
        set({ profileSwitching: false, blankTab: true, error: appError(error) });
      }
    },
  };
});
