// @vitest-environment jsdom
import { createElement, act, Fragment } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve(null)) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));
vi.mock("./ipc", () => ({
  collectors: {
    dashboardPage: vi.fn(() => new Promise(() => undefined)),
    get: vi.fn(() => new Promise(() => undefined)),
    onChanged: vi.fn(() => Promise.resolve(() => undefined)),
    onProgress: vi.fn(() => Promise.resolve(() => undefined)),
    alertRule: vi.fn(() => Promise.resolve(null)),
    setAlertRule: vi.fn(() => Promise.resolve(null)),
  },
}));

import { useApp } from "../../app/store";
import { DashboardLayer } from "./DashboardLayer";

let host: HTMLDivElement;
let root: Root;

const mount = () =>
  act(async () =>
    root.render(
      createElement(
        Fragment,
        null,
        createElement(DashboardLayer),
        createElement(DashboardLayer, { asPage: true }),
      ),
    ),
  );
const sections = () => Array.from(host.querySelectorAll("section"));
const back = () =>
  host.querySelector<HTMLButtonElement>('button[aria-label="common.back"]') ?? null;

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  useApp.setState({
    sheet: "none",
    sheetParent: "none",
    sheetTrail: [],
    dashboardTabs: [{ id: "market.nanotek", name: "Nanotek" }],
    activeDashboardId: "market.nanotek",
    blankTab: true,
    activeId: null,
  });
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
});

describe("DashboardLayer", () => {
  it("opened from a collector page, is one page above it and Back returns to that page", async () => {
    useApp.setState({
      sheet: "collector-dashboard",
      sheetParent: "settings",
      sheetTrail: ["collectors"],
    });
    await mount();

    expect(sections()).toHaveLength(1);
    expect(sections()[0].className).toContain("fixed");
    expect(sections()[0].hasAttribute("inert")).toBe(false);

    await act(async () => back()?.click());
    expect(useApp.getState().sheet).toBe("collectors");
    expect(useApp.getState().dashboardTabs).toEqual([]);
    expect(sections()).toHaveLength(0);
  });

  it("stays mounted but takes no touches under a page opened from it", async () => {
    useApp.setState({
      sheet: "collector-widgets",
      sheetParent: "settings",
      sheetTrail: ["collectors", "collector-dashboard"],
    });
    await mount();

    expect(sections()).toHaveLength(1);
    expect(sections()[0].hasAttribute("inert")).toBe(true);
  });

  it("opened from Tabs, fills the page area like a tab and Back closes the tab", async () => {
    await mount();

    expect(sections()).toHaveLength(1);
    expect(sections()[0].className).toContain("absolute");

    await act(async () => back()?.click());
    expect(useApp.getState().dashboardTabs).toEqual([]);
    expect(useApp.getState().activeDashboardId).toBeNull();
  });

  it("takes no touches while Tabs or another sheet is on top of the tab", async () => {
    useApp.setState({ sheet: "tabs" });
    await mount();

    expect(sections()[0].hasAttribute("inert")).toBe(true);
  });
});
