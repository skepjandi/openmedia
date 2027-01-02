// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useApp } from "../../app/store";
import type { AppState } from "../../shared/ipc";
import { useKeybindings } from "../keybindings/store";
import { DesktopTabStrip } from "./DesktopTabStrip";

vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));

let host: HTMLDivElement;
let root: Root;
let mediaQuery: {
  matches: boolean;
  addEventListener: ReturnType<typeof vi.fn>;
  removeEventListener: ReturnType<typeof vi.fn>;
};
const openFavorite = vi.fn();
const openSession = vi.fn();
const closeSession = vi.fn();
const openNewTab = vi.fn();
const openSheet = vi.fn();

const session = (id: string, url: string) => ({
  id,
  source: "typed" as const,
  hubId: null,
  openedUrl: url,
  scope: null,
  url,
  title: id,
  loading: false,
  progress: 1,
  canGoBack: false,
  canGoForward: false,
  playing: false,
  restoredBack: [],
  failureReason: null,
  painted: true,
  lastUsed: 0,
  openedAt: 0,
  paintMs: 0,
  loadStartedAt: null,
  loadMs: null,
  failedUrl: null,
  unopened: null,
  returnTo: null,
});

async function render() {
  await act(async () => root.render(createElement(DesktopTabStrip)));
}

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  mediaQuery = {
    matches: true,
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
  };
  Object.defineProperty(window, "matchMedia", {
    configurable: true,
    value: () => mediaQuery,
  });
  const favorite = {
    id: "f1",
    name: "Example",
    url: "https://example.com/",
    notify: true,
  };
  useApp.setState({
    desktop: true,
    state: { favorites: [favorite], folders: [] } as unknown as AppState,
    sessions: [session("favorite", favorite.url), session("other", "https://other.test/")],
    activeId: "favorite",
    blankTab: false,
    incognito: { active: false, busy: false, favorites: [], folders: [] },
    openFavorite,
    openSession,
    closeSession,
    openNewTab,
    openSheet,
  });
  useKeybindings.setState({ tabLayout: "top" });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  openFavorite.mockClear();
  openSession.mockClear();
  closeSession.mockClear();
  openNewTab.mockClear();
  openSheet.mockClear();
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
  vi.restoreAllMocks();
});

describe("desktop tab strip", () => {
  it("keeps open favorites in the favorites pill instead of duplicating their tabs", async () => {
    await render();
    expect(host.querySelector('[data-desktop-tab-strip="top"]')).not.toBeNull();
    expect(host.querySelectorAll('button[aria-label="Example"]')).toHaveLength(1);
    expect(host.querySelector('button[aria-label="other"]')).not.toBeNull();
    await act(async () =>
      host.querySelector<HTMLButtonElement>('button[aria-label="Example"]')?.click(),
    );
    expect(openFavorite).toHaveBeenCalledWith(expect.objectContaining({ id: "f1" }));
  });

  it("switches to a vertical sidebar and keeps close, new tab, and settings reachable", async () => {
    useKeybindings.setState({ tabLayout: "side" });
    await render();
    expect(host.querySelector('[data-desktop-tab-strip="side"]')).not.toBeNull();
    await act(async () =>
      host.querySelector<HTMLButtonElement>('button[aria-label="tabs.close other"]')?.click(),
    );
    await act(async () =>
      host.querySelector<HTMLButtonElement>('button[aria-label="tabs.newTab"]')?.click(),
    );
    await act(async () =>
      host.querySelector<HTMLButtonElement>('button[aria-label="settings.title"]')?.click(),
    );
    await act(async () =>
      host
        .querySelector<HTMLButtonElement>('button[aria-label="commandBar.addressLabel"]')
        ?.click(),
    );
    expect(closeSession).toHaveBeenCalled();
    expect(openNewTab).toHaveBeenCalled();
    expect(openSheet).toHaveBeenCalledWith("settings");
    expect(openSheet).toHaveBeenCalledWith("assistant");
  });

  it("renders nothing when the tab layout is off or the viewport is not eligible", async () => {
    useKeybindings.setState({ tabLayout: "off" });
    await render();
    expect(host.querySelector("nav")).toBeNull();
    mediaQuery.matches = false;
    useKeybindings.setState({ tabLayout: "top" });
    await render();
    expect(host.querySelector("nav")).toBeNull();
    mediaQuery.matches = true;
    useApp.setState({ desktop: false });
    await render();
    expect(host.querySelector("nav")).toBeNull();
  });
});
