import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import {
  selectOpenDashboard,
  selectPage,
  selectSettingsOpen,
  selectSheetShown,
  selectTabsOpen,
  useApp,
} from "./store";
import { newSession } from "../features/web/sessions";
import { useCollectorChat } from "../features/collectors/collectorChatStore";
import { useEntitlementStore } from "../features/paywall/store";

beforeEach(() => {
  useApp.setState({
    sheet: "none",
    sheetParent: "none",
    sheetTrail: [],
    dashboardTabs: [],
    activeDashboardId: null,
    blankTab: false,
    activeId: null,
  });
  useEntitlementStore.setState({ status: "free", configured: true, snapshot: null });
});

describe("pages opened from Settings", () => {
  it("returns to Settings when the paywall closes, and keeps Settings mounted beneath it", () => {
    useApp.getState().openSheet("settings");
    useApp.getState().openSheet("paywall");
    expect(useApp.getState().sheet).toBe("paywall");
    expect(selectSettingsOpen(useApp.getState())).toBe(true);
    useApp.getState().closeSheet();
    expect(useApp.getState().sheet).toBe("settings");
    useApp.getState().closeSheet();
    expect(useApp.getState().sheet).toBe("none");
    expect(selectSettingsOpen(useApp.getState())).toBe(false);
  });

  it("returns to Settings from the Recipes page", () => {
    useApp.getState().openSheet("settings");
    useApp.getState().openSheet("recipes");
    expect(useApp.getState().sheet).toBe("recipes");
    useApp.getState().closeSheet();
    expect(useApp.getState().sheet).toBe("settings");
  });
  it("returns to Settings from the Incognito Recipes page", () => {
    useApp.getState().openSheet("settings");
    useApp.getState().openSheet("incognito-recipes");
    expect(useApp.getState().sheet).toBe("incognito-recipes");
    expect(selectSettingsOpen(useApp.getState())).toBe(true);
    useApp.getState().closeSheet();
    expect(useApp.getState().sheet).toBe("settings");
  });

  it.each([
    "library",
    "collector-library",
    "share-recipe",
    "share-collector",
    "more-favorites",
    "incognito-more-favorites",
    "folders",
    "incognito-folders",
  ] as const)(
    "returns to Settings from the %s page, keeping Settings mounted beneath it",
    (page) => {
      useApp.getState().openSheet("settings");
      useApp.getState().openSheet(page);
      expect(useApp.getState().sheet).toBe(page);
      expect(selectSettingsOpen(useApp.getState())).toBe(true);
      useApp.getState().closeSheet();
      expect(useApp.getState().sheet).toBe("settings");
    },
  );

  it("closes to the page when the paywall was not opened from Settings", () => {
    useApp.getState().openSheet("settings");
    useApp.getState().closeSheet();
    useApp.getState().openSheet("paywall");
    expect(selectSettingsOpen(useApp.getState())).toBe(false);
    useApp.getState().closeSheet();
    expect(useApp.getState().sheet).toBe("none");
  });

  it("opens Usage on the free plan instead of the paywall", () => {
    useEntitlementStore.setState({ status: "free" });
    useApp.getState().openSheet("stats");
    expect(useApp.getState().sheet).toBe("stats");
  });

  it("returns from the paywall to the library it was opened over, still under Settings", () => {
    useApp.getState().openSheet("settings");
    useApp.getState().openSheet("library");
    useApp.getState().openSheet("paywall");
    expect(selectSheetShown("library")(useApp.getState())).toBe(true);
    useApp.getState().closeSheet();
    expect(useApp.getState().sheet).toBe("library");
    useApp.getState().closeSheet();
    expect(useApp.getState().sheet).toBe("settings");
  });
});

describe("pages opened from Tabs", () => {
  it.each(["favorites", "history", "folders", "incognito-folders"] as const)(
    "%s returns to Tabs, which stays mounted beneath it",
    (page) => {
      useApp.getState().openSheet("tabs");
      useApp.getState().openSheet(page);
      expect(useApp.getState().sheetParent).toBe("tabs");
      expect(selectTabsOpen(useApp.getState())).toBe(true);
      useApp.getState().closeSheet();
      expect(useApp.getState().sheet).toBe("tabs");
      useApp.getState().closeSheet();
      expect(useApp.getState().sheet).toBe("none");
      expect(selectTabsOpen(useApp.getState())).toBe(false);
    },
  );

  it("Folders opened from Settings still returns to Settings, with Tabs not mounted", () => {
    useApp.getState().openSheet("settings");
    useApp.getState().openSheet("folders");
    expect(useApp.getState().sheetParent).toBe("settings");
    expect(selectTabsOpen(useApp.getState())).toBe(false);
    useApp.getState().closeSheet();
    expect(useApp.getState().sheet).toBe("settings");
  });

  it("History opened without Tabs closes to the page", () => {
    useApp.getState().openSheet("history");
    expect(useApp.getState().sheetParent).toBe("none");
    useApp.getState().closeSheet();
    expect(useApp.getState().sheet).toBe("none");
  });
});

describe("a favorite's own pages", () => {
  beforeEach(() => {
    useApp.setState({ sheetSite: null, sheetSiteName: null, sheetSiteFavoriteId: null });
    useApp.setState({ focusFavoriteId: null });
  });

  it.each(["site-dark-mode", "site-video"] as const)(
    "%s opens on top of Settings and closes back to it with the favorite to expand",
    (page) => {
      useApp.getState().openSheet("settings");
      useApp.getState().openSiteSheet(page, "reddit.com", "Reddit", "f1");
      const opened = useApp.getState();
      expect(opened.sheet).toBe(page);
      expect(opened.sheetParent).toBe("settings");
      expect([opened.sheetSite, opened.sheetSiteName]).toEqual(["reddit.com", "Reddit"]);
      expect(selectSettingsOpen(opened)).toBe(true);

      useApp.getState().closeSheet();
      const closed = useApp.getState();
      expect(closed.sheet).toBe("settings");
      expect(closed.focusFavoriteId).toBe("f1");
      expect([closed.sheetSite, closed.sheetSiteName, closed.sheetSiteFavoriteId]).toEqual([
        null,
        null,
        null,
      ]);
      useApp.getState().clearFavoriteFocus();
      useApp.getState().closeSheet();
      expect(useApp.getState().sheet).toBe("none");
    },
  );

  it("closes to the page when it was opened with Settings closed", () => {
    useApp.getState().openSiteSheet("site-dark-mode", "reddit.com", "Reddit");
    expect(useApp.getState().sheet).toBe("site-dark-mode");
    expect(useApp.getState().sheetParent).toBe("none");
    expect(selectSettingsOpen(useApp.getState())).toBe(false);
    useApp.getState().closeSheet();
    expect(useApp.getState().sheet).toBe("none");
    expect(useApp.getState().focusFavoriteId).toBeNull();
  });

  it("does not expand a favorite when none was named", () => {
    useApp.getState().openSheet("settings");
    useApp.getState().openSiteSheet("site-video", "reddit.com", "Reddit");
    useApp.getState().closeSheet();
    expect(useApp.getState().sheet).toBe("settings");
    expect(useApp.getState().focusFavoriteId).toBeNull();
  });
});

describe("closing sites from the Tabs screen", () => {
  const live = (id: string, lastUsed: number) => ({
    ...newSession(id, "typed", `https://${id}.example/`, lastUsed),
    lastUsed,
  });

  it("ends only the live session: favorites and history stay, and the last one can be closed too", () => {
    const favorites = [{ id: "f", name: "A", url: "https://a.example/", icon: null, notify: true }];
    useApp.setState({
      state: { favorites, history: ["https://a.example/"] } as never,
      sessions: [live("a", 10), live("b", 20)],
      activeId: "b",
    });
    useApp.getState().closeSession("b");
    expect(useApp.getState().sessions.map((s) => s.id)).toEqual(["a"]);
    expect(useApp.getState().activeId).toBe("a");
    expect(useApp.getState().state?.favorites).toEqual(favorites);
    expect(useApp.getState().state?.history).toEqual(["https://a.example/"]);
    useApp.getState().closeSession("a");
    expect(useApp.getState().sessions.map((s) => s.id)).toEqual([]);
    expect(useApp.getState().activeId).toBeNull();
    expect(useApp.getState().state?.history).toEqual(["https://a.example/"]);
  });

  it("closes the hidden sessions and leaves the visible one", () => {
    useApp.setState({ sessions: [live("a", 10), live("b", 20), live("c", 5)], activeId: "b" });
    useApp.getState().closeOtherSessions();
    expect(useApp.getState().sessions.map((s) => s.id)).toEqual(["b"]);
    expect(useApp.getState().activeId).toBe("b");
  });
});

describe("a new tab", () => {
  const session = newSession("a", "typed", "https://example.com/", 0);

  beforeEach(() => {
    useApp.setState({ sessions: [session], activeId: "a", blankTab: false, sheet: "tabs" });
  });

  it("is an empty page with the command bar open, and keeps the open sessions", () => {
    useApp.getState().openNewTab();
    const store = useApp.getState();
    expect(store.sheet).toBe("assistant");
    expect(store.blankTab).toBe(true);
    expect(selectPage(store)).toBeNull();
    expect(store.sessions).toHaveLength(1);
  });

  it("gives way to a site the user opens or switches to", () => {
    useApp.getState().openNewTab();
    useApp.getState().openSession("a");
    expect(useApp.getState().blankTab).toBe(false);
    expect(selectPage(useApp.getState())?.id).toBe("a");
    useApp.getState().openNewTab();
    useApp.getState().openSearch("https://www.google.com/search?q=cats");
    expect(useApp.getState().blankTab).toBe(false);
    expect(useApp.getState().sessions).toHaveLength(2);
  });
});

describe("recently closed sites", () => {
  const live = (id: string, lastUsed: number) => ({
    ...newSession(id, "typed", `https://${id}.example/`, lastUsed),
    lastUsed,
  });

  beforeEach(() => {
    useApp.setState({ closedTabs: [], action: null });
  });

  it("lists a site closed by the user, a site the app closed, and none of the open ones", () => {
    useApp.setState({ sessions: [live("a", 10), live("b", 20), live("c", 5)], activeId: "b" });
    useApp.getState().closeSession("a");
    useApp.getState().forgetSessions(["c"]);
    expect(useApp.getState().closedTabs.map((tab) => tab.url)).toEqual([
      "https://c.example/",
      "https://a.example/",
    ]);
  });

  it("reopens a closed site in a new session and takes it off the list", () => {
    useApp.setState({ sessions: [live("a", 10), live("b", 20)], activeId: "b" });
    useApp.getState().closeSession("a");
    const [closed] = useApp.getState().closedTabs;
    useApp.getState().reopenClosedTab(closed.id);
    const { sessions, activeId, action, closedTabs } = useApp.getState();
    expect(closedTabs).toEqual([]);
    expect(sessions.find((s) => s.id === activeId)?.openedUrl).toBe("https://a.example/");
    expect(action).toMatchObject({ type: "open", url: "https://a.example/", previousId: "b" });
  });

  it("leaves a tab reset to its start page off the list", () => {
    const now = Date.now();
    useApp.setState({ sessions: [live("a", now), live("b", now)], activeId: "b" });
    useApp.getState().resetSession("a");
    expect(useApp.getState().closedTabs).toEqual([]);
  });

  it("switches to the page instead when it is open again already", () => {
    useApp.setState({ sessions: [live("a", 10), live("b", 20)], activeId: "b" });
    useApp.getState().closeSession("a");
    const [closed] = useApp.getState().closedTabs;
    useApp.setState((s) => ({ sessions: [...s.sessions, live("again", 30)] }));
    useApp.setState((s) => ({
      sessions: s.sessions.map((session) =>
        session.id === "again" ? { ...session, openedUrl: "https://a.example/" } : session,
      ),
    }));
    useApp.getState().reopenClosedTab(closed.id);
    expect(useApp.getState().activeId).toBe("again");
    expect(useApp.getState().sessions).toHaveLength(2);
  });

  describe("a favorite with a separate sign-in", () => {
    const separate = (id: string) => ({
      ...live(id, Date.now()),
      favoriteId: "f1",
    });
    const front = () => {
      const { sessions, activeId, action } = useApp.getState();
      return { session: sessions.find((s) => s.id === activeId), action };
    };

    it("keeps its own store when reset", () => {
      useApp.setState({ sessions: [separate("a")], activeId: "a" });
      useApp.getState().resetSession("a");
      expect(front().session?.favoriteId).toBe("f1");
      expect(front().action).toMatchObject({ type: "open", favoriteId: "f1" });
    });

    it("keeps its own store when reopened, beside a shared page on the same address", () => {
      const shared = { ...live("shared", Date.now()), openedUrl: "https://a.example/" };
      useApp.setState({ sessions: [separate("a"), shared], activeId: "a" });
      useApp.getState().closeSession("a");
      const [closed] = useApp.getState().closedTabs;
      useApp.getState().reopenClosedTab(closed.id);
      expect(useApp.getState().activeId).not.toBe("shared");
      expect(front().action).toMatchObject({ type: "open", favoriteId: "f1" });
    });

    it("keeps its own store when the reader steps back to a page from before a restart", async () => {
      const page = { ...separate("a"), restoredBack: ["https://a.example/before"] };
      useApp.setState({ sessions: [page], activeId: "a" });
      await useApp.getState().goBack();
      expect(front().action).toMatchObject({
        type: "open",
        url: "https://a.example/before",
        favoriteId: "f1",
      });
    });

    it("keeps its own store when the reader leaves a paused part of the site", () => {
      useApp.setState({ sessions: [separate("a")], activeId: "a" });
      useApp.getState().leavePage("https://a.example/home");
      expect(front().action).toMatchObject({ type: "open", favoriteId: "f1" });
    });
  });
});

describe("a collector dashboard opened from a collector page", () => {
  const store = () => useApp.getState();

  it("stays above My collectors and Settings, and Back peels them off one at a time", () => {
    store().openSheet("settings");
    store().openSheet("collectors");
    store().openDashboardTab("market.nanotek", "Nanotek");
    expect(store().sheet).toBe("collector-dashboard");
    expect(selectSheetShown("collectors")(store())).toBe(true);
    expect(selectSettingsOpen(store())).toBe(true);

    store().closeSheet();
    expect(store().sheet).toBe("collectors");
    expect(store().dashboardTabs).toEqual([]);
    expect(store().activeDashboardId).toBeNull();
    expect(selectSheetShown("collector-dashboard")(store())).toBe(false);

    store().closeSheet();
    expect(store().sheet).toBe("settings");
    store().closeSheet();
    expect(store().sheet).toBe("none");
  });

  it("returns to the library detail it was opened from", () => {
    store().openSheet("settings");
    store().openSheet("collectors");
    store().openSheet("collector-library");
    store().openDashboardTab("market.nanotek", "Nanotek");
    store().closeDashboardTab("market.nanotek");
    expect(store().sheet).toBe("collector-library");
    expect(selectSheetShown("collectors")(store())).toBe(true);
  });

  it("keeps the dashboard under the pages it opens, such as Widgets", () => {
    store().openSheet("settings");
    store().openSheet("collectors");
    store().openDashboardTab("market.nanotek", "Nanotek");
    store().openSheet("collector-widgets");
    expect(selectSheetShown("collector-dashboard")(store())).toBe(true);
    expect(selectSheetShown("collectors")(store())).toBe(true);
    store().closeSheet();
    expect(store().sheet).toBe("collector-dashboard");
    expect(store().activeDashboardId).toBe("market.nanotek");
  });

  it("a copy of a dashboard replaces the dashboard it came from", () => {
    store().openSheet("settings");
    store().openSheet("collectors");
    store().openDashboardTab("local.mine", "Mine");
    expect(store().sheetTrail).toEqual(["collectors"]);
    store().openDashboardTab("local.mine-copy", "Mine copy");
    expect(store().sheet).toBe("collector-dashboard");
    expect(store().sheetTrail).toEqual(["collectors"]);
    store().closeSheet();
    expect(store().sheet).toBe("collectors");
  });

  it("opens the command bar on the collector conversation, to change the collector it names", () => {
    useCollectorChat.setState({ active: false, editId: null });
    store().openSheet("collectors");
    store().openCollectorChat("market.nanotek");
    expect(store().sheet).toBe("assistant");
    expect(store().sheetTrail).toEqual([]);
    expect(useCollectorChat.getState()).toMatchObject({ active: true, editId: "market.nanotek" });
  });

  it("is a tab, not a page, when opened from Tabs: Back closes the tab and shows the site", () => {
    store().openSheet("tabs");
    store().openDashboardTab("market.nanotek", "Nanotek");
    expect(store().sheet).toBe("none");
    expect(store().sheetTrail).toEqual([]);
    expect(store().activeDashboardId).toBe("market.nanotek");
    store().closeDashboardTab("market.nanotek");
    expect(store().dashboardTabs).toEqual([]);
    expect(store().activeDashboardId).toBeNull();
  });

  it("keeps the dashboard page beneath the command bar, and Back from the bar returns to it", () => {
    store().openSheet("settings");
    store().openSheet("collectors");
    store().openDashboardTab("market.nanotek", "Nanotek");
    store().openSheet("assistant");
    expect(store().sheet).toBe("assistant");
    expect(selectSheetShown("collector-dashboard")(store())).toBe(true);
    expect(selectSheetShown("collectors")(store())).toBe(true);
    expect(selectSettingsOpen(store())).toBe(true);
    expect(selectOpenDashboard(store())?.id).toBe("market.nanotek");

    store().closeSheet();
    expect(store().sheet).toBe("collector-dashboard");
    expect(store().dashboardTabs).toHaveLength(1);
    expect(selectSettingsOpen(store())).toBe(true);
    store().closeSheet();
    expect(store().sheet).toBe("collectors");
    expect(store().dashboardTabs).toEqual([]);
  });

  it("opens the bar over a dashboard tab as that dashboard's chat, not a collector conversation", () => {
    useCollectorChat.setState({ active: true, editId: null });
    store().openSheet("tabs");
    store().openDashboardTab("market.nanotek", "Nanotek");
    store().openSheet("assistant");
    expect(selectOpenDashboard(store())?.name).toBe("Nanotek");
    expect(useCollectorChat.getState().active).toBe(false);
    store().closeSheet();
    expect(store().sheet).toBe("none");
    expect(selectOpenDashboard(store())?.id).toBe("market.nanotek");
  });

  it("leaves a collector conversation alone when the bar opens anywhere else", () => {
    useCollectorChat.setState({ active: true, editId: null });
    store().openSheet("assistant");
    expect(selectOpenDashboard(store())).toBeNull();
    expect(useCollectorChat.getState().active).toBe(true);
  });

  it("is no dashboard once a site is shown", () => {
    store().openDashboardTab("market.nanotek", "Nanotek");
    expect(selectOpenDashboard(store())).not.toBeNull();
    store().openSearch("https://example.com/");
    expect(selectOpenDashboard(store())).toBeNull();
  });
});
