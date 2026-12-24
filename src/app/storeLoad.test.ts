import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import { useApp } from "./store";
import type { Startup } from "../shared/ipc";
import { ACCESSIBILITY_OFF } from "../shared/accessibility";
import { DARK_MODE_DEFAULT } from "../shared/darkMode";
import { VIDEO_CONTROLS_DEFAULT } from "../shared/videoControls";

import { rememberClosed } from "../features/tabs/closedTabs";
import { newSession } from "../features/web/sessions";

const startup = {
  profileId: "default",
  favorites: [],
  folders: [],
  history: [],
  lastUrl: "https://m.youtube.com/watch?v=example",
  lastBack: [],
  forgetKeepSites: [],
  forgetOnExit: false,
  onboarded: true,
  theme: "system",
  adBlock: false,
  cookieNotices: false,
  blockCategories: [],
  blockCategoryRuleCounts: { adult: 5, gambling: 4, socialWidgets: 4 },
  userFilters: false,
  blockPopups: true,
  askBeforeHttp: false,
  preloadFavorites: true,
  bottomMargin: 0,
  backgroundMediaSites: [],
  pictureInPictureSites: [],
  desktopSites: [],
  adBlockDisabledSites: [],
  systemLinks: true,
  systemLinkDisabledSites: [],
  backButton: true,
  colorPicker: true,
  techDetector: true,
  referenceOverlay: false,
  collectorsButton: false,
  bookmarkButton: false,
  reloadButton: false,
  countDownloads: true,
  fanHidden: [],
  aiPreview: true,
  aiCompactSnapshot: false,
  locale: "en",
  searchEngine: "google",
  customSearchEngines: [],
  activeCustomSearchEngine: null,
  accessibility: ACCESSIBILITY_OFF,
  videoControls: VIDEO_CONTROLS_DEFAULT,
  videoSites: {},
  darkMode: DARK_MODE_DEFAULT,
  pageZooms: {},
  darkSites: {},
  grayscale: { enabled: false, schedule: { kind: "always", from: "22:00", to: "07:00" } },
  grayscaleSites: {},
  autoplay: "allow",
  autoplaySites: {},
  hoverPreview: "off",
  hoverPreviewSites: {},
  gpc: "off",
  gpcSites: {},
  bookmarks: { items: [], folders: [] },
  startPage: "lastPage",
  commandBarMode: "auto",
  sheetTools: null,
  bootSession: { id: "boot-session", url: "https://m.youtube.com/watch?v=example" },
  profiles: { active: "default", profiles: [{ id: "default" }], proxySupported: false },
  forgetWarning: null,
  recovery: [],
  desktop: false,
  autoClearIdleMinutes: 0,
} satisfies Startup;

beforeEach(() => {
  invoke.mockReset().mockResolvedValue(startup);
  useApp.setState({ sessions: [], activeId: null, action: null, state: null, error: null });
});

describe("app startup", () => {
  it("does not add the same boot session twice when startup loads overlap", async () => {
    await Promise.all([useApp.getState().load(), useApp.getState().load()]);

    expect(useApp.getState().sessions.map((session) => session.id)).toEqual(["boot-session"]);
  });
  it("loads the shell and surfaces failed forget-on-exit without opening the page", async () => {
    const warning = "Forget on exit could not erase site data; retry in Settings.";
    invoke.mockResolvedValue({ ...startup, bootSession: null, forgetWarning: warning });

    await useApp.getState().load();

    expect(useApp.getState()).toMatchObject({
      state: { profileId: "default" },
      sessions: [],
      error: warning,
    });
  });
  it("preloads favorites without changing the session in front", async () => {
    const favorite = {
      id: "favorite",
      name: "Favorite",
      url: "https://favorite.example/",
      notify: true,
    };
    invoke.mockResolvedValue({ sites: [] });
    useApp.setState({
      state: { ...startup, favorites: [favorite] },
      sessions: [newSession("front", "typed", "https://front.example/", Date.now())],
      activeId: "front",
      sites: [],
      blankTab: false,
      layout: null,
      incognito: { active: false, favorites: [], folders: [], busy: false },
    });

    await useApp.getState().warmFavorites();

    expect(useApp.getState().activeId).toBe("front");
    expect(useApp.getState().action).toMatchObject({
      type: "preload",
      opens: [{ url: "https://favorite.example/" }],
    });
  });
  it("turns blocking off for one site and puts the choice back when saving fails", async () => {
    await useApp.getState().load();
    await useApp.getState().setSiteAdBlockDisabled("example.com", true);

    expect(useApp.getState().state?.adBlockDisabledSites).toEqual(["example.com"]);
    expect(invoke).toHaveBeenCalledWith("set_ad_block_disabled_site", {
      site: "example.com",
      disabled: true,
    });

    invoke.mockRejectedValueOnce({ kind: "unknownSite" });
    await useApp.getState().setSiteAdBlockDisabled("example.com", false);
    expect(useApp.getState().state?.adBlockDisabledSites).toEqual(["example.com"]);
    expect(useApp.getState().error).not.toBeNull();
  });
  it("turns system link handoff off for one site and puts the choice back when saving fails", async () => {
    await useApp.getState().load();
    await useApp.getState().setSiteSystemLinkDisabled("example.com", true);

    expect(useApp.getState().state?.systemLinkDisabledSites).toEqual(["example.com"]);
    expect(invoke).toHaveBeenCalledWith("set_system_link_disabled_site", {
      site: "example.com",
      disabled: true,
    });

    invoke.mockRejectedValueOnce({ kind: "unknownSite" });
    await useApp.getState().setSiteSystemLinkDisabled("example.com", false);
    expect(useApp.getState().state?.systemLinkDisabledSites).toEqual(["example.com"]);
    expect(useApp.getState().error).not.toBeNull();
  });
  it("turns the system link switch off and puts it back when saving fails", async () => {
    await useApp.getState().load();
    await useApp.getState().setSystemLinks(false);

    expect(useApp.getState().state?.systemLinks).toBe(false);
    expect(invoke).toHaveBeenCalledWith("set_system_links", { enabled: false });

    invoke.mockRejectedValueOnce({ kind: "unknownSite" });
    await useApp.getState().setSystemLinks(true);
    expect(useApp.getState().state?.systemLinks).toBe(false);
    expect(useApp.getState().error).not.toBeNull();
  });
  it("persists the optional reload button setting", async () => {
    await useApp.getState().load();
    await useApp.getState().setReloadButton(true);

    expect(useApp.getState().state?.reloadButton).toBe(true);
    expect(invoke).toHaveBeenCalledWith("set_reload_button", { enabled: true });
  });
  it("forgets the active profile's local state after Rust clears its site data", async () => {
    useApp.setState({
      state: {
        ...startup,
        history: ["https://example.com/"],
        lastUrl: "https://example.com/",
      },
      sessions: [newSession("active", "typed", "https://example.com/", Date.now())],
      activeId: "active",
      blankTab: false,
      closedTabs: rememberClosed(
        [],
        [newSession("closed", "typed", "https://closed.example/", Date.now())],
        Date.now(),
      ),
    });

    await useApp.getState().forgetProfileData();

    expect(invoke).toHaveBeenCalledWith("forget_profile_data", undefined);
    expect(useApp.getState()).toMatchObject({
      sessions: [],
      activeId: null,
      blankTab: true,
      closedTabs: [],
      state: { history: [], lastUrl: null, lastBack: [] },
    });
  });
});
