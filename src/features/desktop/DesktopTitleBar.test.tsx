// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useApp } from "../../app/store";
import type { AppState } from "../../shared/ipc";
import { DesktopTitleBar } from "./DesktopTitleBar";

const windowCalls = vi.hoisted(() => ({
  minimize: vi.fn(),
  toggleMaximize: vi.fn(),
  close: vi.fn(),
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    ...windowCalls,
    isMaximized: () => Promise.resolve(false),
    onResized: () => Promise.resolve(() => undefined),
  }),
}));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));

let host: HTMLDivElement;
let root: Root;
const openAddress = vi.fn();
const openSearch = vi.fn();
const openSheet = vi.fn();

const render = () => act(async () => root.render(createElement(DesktopTitleBar)));
const button = (label: string) =>
  host.querySelector<HTMLButtonElement>(`button[aria-label="${label}"]`);

async function type(text: string) {
  const input = host.querySelector("input");
  if (!input) throw new Error("no address field");
  await act(async () => {
    input.focus();
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
    setter?.call(input, text);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
  await act(async () => {
    host
      .querySelector("form")
      ?.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
  });
}

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  Object.defineProperty(navigator, "userAgent", {
    configurable: true,
    value: "Mozilla/5.0 (Windows NT 10.0; Win64; x64)",
  });
  Object.defineProperty(window, "matchMedia", {
    configurable: true,
    value: () => ({ matches: false, addEventListener: vi.fn(), removeEventListener: vi.fn() }),
  });
  useApp.setState({
    desktop: true,
    state: { favorites: [], folders: [] } as unknown as AppState,
    sessions: [],
    activeId: null,
    blankTab: false,
    openAddress,
    openSearch,
    openSheet,
  });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  for (const mock of [openAddress, openSearch, openSheet, ...Object.values(windowCalls)])
    mock.mockClear();
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
});

describe("desktop title bar", () => {
  it("opens a typed address and searches other text, like a browser's address bar", async () => {
    await render();
    await type("example.com");
    expect(openAddress).toHaveBeenCalledWith("https://example.com/");
    await type("tauri window controls");
    expect(openSearch).toHaveBeenCalledTimes(1);
    expect(openSearch.mock.calls[0][0]).toContain("tauri%20window%20controls");
  });

  it("drives the window from its own buttons", async () => {
    await render();
    await act(async () => button("titleBar.minimize")?.click());
    await act(async () => button("titleBar.maximize")?.click());
    await act(async () => button("commandBar.close")?.click());
    expect(windowCalls.minimize).toHaveBeenCalled();
    expect(windowCalls.toggleMaximize).toHaveBeenCalled();
    expect(windowCalls.close).toHaveBeenCalled();
  });

  it("opens Settings from the bar", async () => {
    await render();
    await act(async () => button("settings.title")?.click());
    expect(openSheet).toHaveBeenCalledWith("settings");
  });

  it("drops the site's controls while Settings is on screen but keeps the window buttons", async () => {
    useApp.setState({ sheet: "settings", sheetParent: "none" });
    await render();
    expect(host.querySelector("input")).toBeNull();
    expect(button("common.back")).toBeNull();
    expect(button("commandBar.reload")).toBeNull();
    expect(button("settings.title")).toBeNull();
    expect(button("commandBar.close")).not.toBeNull();
    useApp.setState({ sheet: "none" });
  });

  it("is a hit region of its own box, or Linux shapes the shell without it and the bar vanishes", async () => {
    await render();
    expect(host.querySelector("header")?.getAttribute("data-hit")).toBe("tight");
  });

  it("is not drawn on a Mac, which keeps its own title bar", async () => {
    Object.defineProperty(navigator, "userAgent", {
      configurable: true,
      value: "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0)",
    });
    await render();
    expect(host.querySelector("header")).toBeNull();
  });
});
