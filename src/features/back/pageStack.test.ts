// @vitest-environment jsdom
import { createElement } from "react";
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const answers = vi.hoisted(() => ({}) as Record<string, unknown>);

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn((command: string) => Promise.resolve(answers[command] ?? null)),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));

import { useApp } from "../../app/store";
import { FoldersScreen } from "../settings/FoldersScreen";
import { SettingsScreen } from "../settings/SettingsScreen";
import { HistorySheet } from "../history/HistorySheet";
import { TabsSheet } from "../tabs/TabsSheet";
import { LibraryScreen } from "../library/LibraryScreen";
import { CollectorLibraryScreen } from "../collectors/CollectorLibraryScreen";
import { CollectorsScreen } from "../collectors/CollectorsScreen";
import { DashboardLayer } from "../collectors/DashboardLayer";

const WIDTH = 400;

function Pages() {
  return createElement(
    "div",
    null,
    createElement(TabsSheet),
    createElement(HistorySheet),
    createElement(FoldersScreen),
    createElement(SettingsScreen),
    createElement(LibraryScreen),
    createElement(CollectorsScreen),
    createElement(CollectorLibraryScreen),
    createElement(DashboardLayer, { asPage: true }),
  );
}

const pages = () => Array.from(document.querySelectorAll<HTMLElement>(".screen"));
const titles = () => pages().map((page) => page.querySelector("h1")?.textContent);

function touch(type: "touchstart" | "touchmove" | "touchend", x: number) {
  const event = new Event(type, { bubbles: true, cancelable: true });
  Object.defineProperty(event, "touches", {
    value: type === "touchend" ? [] : [{ clientX: x, clientY: 300 }],
  });
  return event;
}

/** Drags the top page from the left edge to `to`, optionally letting go, as a finger would. */
function drag(page: HTMLElement, to: number, release: boolean) {
  act(() => {
    page.dispatchEvent(touch("touchstart", 4));
    page.dispatchEvent(touch("touchmove", Math.min(to, 40)));
    page.dispatchEvent(touch("touchmove", to));
    if (release) page.dispatchEvent(touch("touchend", to));
  });
}

const settle = () => act(() => vi.advanceTimersByTime(500));

let root: Root;

beforeEach(() => {
  vi.useFakeTimers();
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  Element.prototype.scrollTo = () => undefined;
  window.innerWidth = WIDTH;
  useApp.setState({ sheet: "tabs", sheetParent: "none", desktop: false });
  document.body.innerHTML = '<div id="app"></div>';
  root = createRoot(document.getElementById("app") as HTMLElement);
  act(() => root.render(createElement(Pages)));
});

afterEach(() => {
  act(() => root.unmount());
  vi.useRealTimers();
});

describe("a page opened from Tabs", () => {
  beforeEach(() => act(() => useApp.getState().openSheet("folders")));

  it("sits on top of Tabs, which stays mounted but untouchable beneath it", () => {
    const [tabs, folders, ...rest] = pages();
    expect(rest).toHaveLength(0);
    expect(titles()).toEqual(["tabs.title", "folders.title"]);
    expect(tabs?.hasAttribute("inert")).toBe(true);
    expect(folders?.hasAttribute("inert")).toBe(false);
    expect(useApp.getState().sheetParent).toBe("tabs");
  });

  it("keeps Tabs under the page for the whole drag, and Back lands on it", () => {
    const folders = pages()[1] as HTMLElement;
    drag(folders, 150, false);
    expect(folders.style.transform).toMatch(/^translate3d\(146px, 0(px)?, 0(px)?\)$/);
    expect(titles()).toEqual(["tabs.title", "folders.title"]);
    expect(pages()[0]?.style.transform).toBe("");

    drag(folders, 300, true);
    settle();
    expect(useApp.getState().sheet).toBe("tabs");
    expect(titles()).toEqual(["tabs.title"]);
    expect(pages()[0]?.hasAttribute("inert")).toBe(false);
  });

  it("springs back and stays on the page when the drag is let go too early", () => {
    const folders = pages()[1] as HTMLElement;
    drag(folders, 50, true);
    settle();
    expect(useApp.getState().sheet).toBe("folders");
    expect(folders.style.transform).toBe("");
    expect(titles()).toEqual(["tabs.title", "folders.title"]);
  });

  it("goes back to Tabs from History as well, not to the site", () => {
    act(() => useApp.getState().openSheet("tabs"));
    act(() => useApp.getState().openSheet("history"));
    expect(titles()).toEqual(["tabs.title", "history.title"]);
    drag(pages()[1] as HTMLElement, 300, true);
    settle();
    expect(useApp.getState().sheet).toBe("tabs");
    expect(titles()).toEqual(["tabs.title"]);
  });
});

describe("a part of Settings on a phone", () => {
  beforeEach(() =>
    act(() =>
      useApp.setState({ sheet: "settings", sheetParent: "none", settingsStart: "general" }),
    ),
  );

  it("keeps the list under the part while it is dragged, and Back lands on the list", () => {
    expect(titles()).toEqual(["settings.title", "settings.navGeneral"]);
    const part = pages()[1] as HTMLElement;
    drag(part, 150, false);
    expect(titles()).toEqual(["settings.title", "settings.navGeneral"]);
    expect(pages()[0]?.style.transform).toBe("");

    drag(part, 300, true);
    settle();
    expect(useApp.getState().sheet).toBe("settings");
    expect(titles()).toEqual(["settings.title"]);
    expect(pages()[0]?.hasAttribute("inert")).toBe(false);
  });

  it("springs back to the part when the drag is let go too early", () => {
    const part = pages()[1] as HTMLElement;
    drag(part, 50, true);
    settle();
    expect(titles()).toEqual(["settings.title", "settings.navGeneral"]);
    expect(part.style.transform).toBe("");
  });
});

const recipe = {
  id: "wiki",
  name: "Wikipedia tidy",
  version: "1",
  author: "someone",
  summary: "Tidies Wikipedia",
  hosts: ["wikipedia.org"],
  tags: ["official", "desktop"],
  homepage: null,
  popularRank: null,
  isNew: false,
  installedVersion: null,
  updateAvailable: false,
};

const collector = {
  id: "btc",
  name: "Bitcoin price",
  summary: "The price",
  origin: "official",
  tags: ["finance"],
  hosts: ["api.example.com"],
  homepage: null,
  added: false,
};

const collectorDefinition = {
  name: "Bitcoin price",
  meta: { summary: "The price", tags: ["finance"] },
  source: { hosts: ["api.example.com"], maxRequests: 1, steps: [] },
  schedule: { everyMinutes: 60 },
  record: { fields: [] },
  dashboard: { pages: [] },
  widgets: [],
};

const openRow = (name: string) => {
  const row = Array.from(document.querySelectorAll("button")).find((button) =>
    button.textContent?.includes(name),
  );
  act(() => row?.click());
};

describe.each([
  {
    sheet: "library",
    listing: ["library_list", { items: [recipe] }],
    row: recipe.name,
    extra: {},
  },
  {
    sheet: "collector-library",
    listing: ["collectors_list", [collector]],
    row: collector.name,
    extra: { collector_get: { definition: collectorDefinition, item: collector } },
  },
] as const)("a detail opened inside the $sheet page", ({ sheet, listing, row, extra }) => {
  beforeEach(async () => {
    answers[listing[0]] = listing[1];
    Object.assign(answers, extra);
    await act(async () => useApp.getState().openSheet(sheet));
    openRow(row);
    await act(async () => undefined);
  });

  it("is a second page over the list, which stays mounted but untouchable", () => {
    const [list, detail, ...rest] = pages();
    expect(rest).toHaveLength(0);
    expect(list?.hasAttribute("inert")).toBe(true);
    expect(detail?.hasAttribute("inert")).toBe(false);
  });

  it("keeps the list under the detail for the whole drag, and Back lands on the list", () => {
    const detail = pages()[1] as HTMLElement;
    drag(detail, 150, false);
    expect(pages()).toHaveLength(2);
    expect(pages()[0]?.style.transform).toBe("");

    drag(detail, 300, true);
    settle();
    expect(useApp.getState().sheet).toBe(sheet);
    expect(pages()).toHaveLength(1);
    expect(pages()[0]?.hasAttribute("inert")).toBe(false);
  });

  it("springs back to the detail when the drag is let go too early", () => {
    const detail = pages()[1] as HTMLElement;
    drag(detail, 50, true);
    settle();
    expect(pages()).toHaveLength(2);
    expect(detail.style.transform).toBe("");
  });
});

describe("a collector dashboard opened from My collectors", () => {
  beforeEach(() => {
    answers.collectors_list = [];
    act(() => {
      useApp.getState().openSheet("settings");
      useApp.getState().openSheet("collectors");
      useApp.getState().openDashboardTab("market.nanotek", "Nanotek");
    });
  });

  it("is a page over My collectors, which stays mounted but untouchable", () => {
    expect(titles().slice(-2)).toEqual(["collectors.title", "Nanotek"]);
    const [collectors, dashboard] = pages().slice(-2);
    expect(collectors?.hasAttribute("inert")).toBe(true);
    expect(dashboard?.hasAttribute("inert")).toBe(false);
  });

  it("keeps My collectors under the dashboard for the whole drag, and Back lands on it", () => {
    const dashboard = pages().at(-1) as HTMLElement;
    drag(dashboard, 150, false);
    expect(dashboard.style.transform).toMatch(/^translate3d\(146px, 0(px)?, 0(px)?\)$/);
    expect(titles().slice(-2)).toEqual(["collectors.title", "Nanotek"]);

    drag(dashboard, 300, true);
    settle();
    expect(useApp.getState().sheet).toBe("collectors");
    expect(titles().at(-1)).toBe("collectors.title");
    expect(pages().at(-1)?.hasAttribute("inert")).toBe(false);
    expect(useApp.getState().dashboardTabs).toEqual([]);
  });

  it("springs back to the dashboard when the drag is let go too early", () => {
    const dashboard = pages().at(-1) as HTMLElement;
    drag(dashboard, 50, true);
    settle();
    expect(useApp.getState().sheet).toBe("collector-dashboard");
    expect(dashboard.style.transform).toBe("");
  });
});
