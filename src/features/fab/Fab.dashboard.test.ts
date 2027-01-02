// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve(null)) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));

import { useApp, type Sheet } from "../../app/store";
import { siteView } from "../../shared/ipc";
import { HOLD_MS } from "./gesture";
import { Fab } from "./Fab";
import { useKeybindings } from "../keybindings/store";

let host: HTMLDivElement;
let root: Root;

const show = async (sheet: Sheet) => {
  useApp.setState({ sheet });
  await act(async () => root.render(createElement(Fab)));
  const button = host.querySelector<HTMLButtonElement>('button[aria-label="fab.assistant"]');
  if (!button) throw new Error("the floating button is not rendered");
  return { button, layer: button.closest<HTMLElement>("div.relative") };
};

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe = vi.fn();
      disconnect = vi.fn();
    },
  );
  Object.defineProperty(window, "matchMedia", {
    configurable: true,
    value: () => ({
      matches: false,
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
    }),
  });
  useApp.setState({
    onboardingOpen: false,
    desktop: false,
    state: null,
    sessions: [],
    activeId: null,
    blankTab: true,
    sheet: "none",
  });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});

const pageSession = (loading: boolean) => ({
  id: "current",
  source: "typed" as const,
  hubId: null,
  openedUrl: "https://example.com/",
  scope: "example.com",
  title: "Example",
  url: loading ? null : "https://example.com/",
  loading,
  progress: loading ? 0.5 : 1,
  canGoBack: false,
  canGoForward: false,
  playing: false,
  restoredBack: [],
  failureReason: null,
  painted: true,
  lastUsed: 0,
  openedAt: 0,
  paintMs: 0,
  loadStartedAt: loading ? 0 : null,
  loadMs: null,
  failedUrl: null,
  unopened: null,
  returnTo: null,
});

const openFan = async () => {
  const button = host.querySelector<HTMLButtonElement>('button[aria-label="fab.assistant"]');
  if (!button) throw new Error("the floating button is not rendered");
  vi.useFakeTimers();
  await act(async () => {
    button.dispatchEvent(new Event("pointerdown", { bubbles: true }));
    await vi.advanceTimersByTimeAsync(HOLD_MS);
  });
};
afterEach(async () => {
  vi.restoreAllMocks();
  vi.useRealTimers();
  await act(async () => root.unmount());
  host.remove();
  vi.unstubAllGlobals();
});

describe("the floating button", () => {
  it("stays on a collector dashboard, above the page it is drawn over", async () => {
    const { button, layer } = await show("collector-dashboard");
    expect(button.dataset.hit).toBe("fab");
    expect(button.className).not.toContain("opacity-0");
    expect(layer?.style.zIndex).toBe("55");
  });

  it("is where it always was on the site, with no layer of its own", async () => {
    const { button, layer } = await show("none");
    expect(button.dataset.hit).toBe("fab");
    expect(layer?.style.zIndex).toBe("");
  });

  it("keeps the optional page reload button off by default", async () => {
    useApp.setState({
      state: { reloadButton: false, bookmarks: { items: [], folders: [] } } as never,
      sessions: [pageSession(false)],
      activeId: "current",
      blankTab: false,
    });
    await show("none");
    await openFan();
    expect(host.querySelector('button[aria-label="commandBar.reload"]')).toBeNull();
  });

  it("stops a page while it loads and reloads it otherwise", async () => {
    const reload = vi.spyOn(siteView, "reload").mockResolvedValue();
    const stop = vi.spyOn(siteView, "stop").mockResolvedValue();
    useApp.setState({
      state: { reloadButton: true, bookmarks: { items: [], folders: [] } } as never,
      sessions: [pageSession(false)],
      activeId: "current",
      blankTab: false,
    });
    await show("none");
    await openFan();
    const reloadButton = host.querySelector<HTMLButtonElement>(
      'button[aria-label="commandBar.reload"]',
    );
    expect(reloadButton).not.toBeNull();
    await act(async () => reloadButton?.click());
    expect(reload).toHaveBeenCalledOnce();

    useApp.setState({ sessions: [pageSession(true)] });
    await openFan();
    const stopButton = host.querySelector<HTMLButtonElement>('button[aria-label="web.stop"]');
    expect(stopButton).not.toBeNull();
    await act(async () => stopButton?.click());
    expect(stop).toHaveBeenCalledOnce();
  });

  it.each([
    ["opens the dial for a hold whose timer came too late", HOLD_MS + 100, "true", "none"],
    ["opens the bar for a tap", 80, "false", "assistant"],
  ])("%s", async (_, heldMs, fanOpen, sheet) => {
    const { button } = await show("none");
    const send = (type: string, timeStamp: number) => {
      const event = new MouseEvent(type, { bubbles: true });
      Object.defineProperty(event, "timeStamp", { value: timeStamp });
      return act(async () => button.dispatchEvent(event));
    };
    await send("pointerdown", 1000);
    await send("pointerup", 1000 + heldMs);
    expect(button.getAttribute("aria-expanded")).toBe(fanOpen);
    expect(useApp.getState().sheet).toBe(sheet);
  });

  it("is still hidden under other pages", async () => {
    for (const sheet of ["settings", "collectors", "tabs", "assistant"] as const) {
      const { button } = await show(sheet);
      expect(button.dataset.hit, sheet).toBeUndefined();
      expect(button.className, sheet).toContain("opacity-0");
    }
  });
  it("uses the compact desktop size without changing the default", async () => {
    useApp.setState({ desktop: true });
    useKeybindings.setState({ tabLayout: "off", compactFab: false });
    const regular = await show("none");
    expect(regular.button.style.width).toBe("64px");

    useKeybindings.setState({ compactFab: true });
    await act(async () => root.render(createElement(Fab)));
    const compact = host.querySelector<HTMLButtonElement>('button[aria-label="fab.assistant"]');
    expect(compact?.style.width).toBe("44px");
  });
});
