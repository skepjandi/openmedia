// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  dataAsk: vi.fn(),
  dataPreview: vi.fn(),
  get: vi.fn(),
  invoke: vi.fn(),
  translate: (key: string, values?: Record<string, string>) =>
    values ? `${key} ${Object.values(values).join(" ")}` : key,
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: mocks.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({ useT: () => mocks.translate }));
vi.mock("../collectors/ipc", () => ({
  collectors: {
    dataAsk: mocks.dataAsk,
    dataPreview: mocks.dataPreview,
    dataReset: vi.fn(() => Promise.resolve(null)),
    onDataStepFor: vi.fn(() => Promise.resolve(() => undefined)),
    tabsList: vi.fn(() => Promise.resolve([])),
    get: mocks.get,
    tabsEnd: vi.fn(() => Promise.resolve(null)),
    authorReset: vi.fn(() => Promise.resolve(null)),
  },
}));

import { useApp, type AppStore } from "../../app/store";
import { DARK_MODE_DEFAULT } from "../../shared/darkMode";
import { VIDEO_CONTROLS_DEFAULT } from "../../shared/videoControls";
import { useDataChat } from "../collectors/dataChatStore";
import { useEntitlementStore } from "../paywall/store";
import { CommandBar } from "./CommandBar";

const provider = { id: "p", name: "P", kind: "anthropic", baseUrl: "", model: null, hasKey: true };

let host: HTMLDivElement;
let root: Root;

const mount = () => act(async () => root.render(createElement(CommandBar)));
const input = () => host.querySelector<HTMLInputElement>("form input");
const text = () => host.textContent ?? "";
const type = async (value: string) => {
  const field = input();
  if (!field) throw new Error("the bar has no field");
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(field, value);
    field.dispatchEvent(new Event("input", { bubbles: true }));
  });
};
const submit = () => act(async () => host.querySelector("form")?.requestSubmit());
const mode = (name: string) =>
  host.querySelector(`[data-testid="commandBar.mode.${name}"]`)?.getAttribute("aria-checked");

const onDashboardTab = (extra: Partial<AppStore> = {}) =>
  useApp.setState({
    sheet: "assistant",
    sheetTrail: [],
    dashboardTabs: [{ id: "market.nanotek", name: "Nanotek" }],
    activeDashboardId: "market.nanotek",
    blankTab: true,
    activeId: null,
    ...extra,
  });

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  Element.prototype.scrollIntoView = () => undefined;
  mocks.invoke.mockImplementation((command: string) =>
    Promise.resolve(
      command === "ai_state"
        ? { providers: [provider], activeId: "p" }
        : command === "chat_list"
          ? []
          : command === "site_permissions"
            ? []
            : null,
    ),
  );
  mocks.dataAsk.mockReset();
  mocks.dataPreview.mockReset();
  mocks.get.mockReset();
  mocks.get.mockResolvedValue({ item: { hasRender: false } });
  useDataChat.setState({ chats: {} });
  useEntitlementStore.setState({ status: "pro", configured: true, snapshot: null });
  useApp.setState({
    state: { aiPreview: false, commandBarMode: "search" } as never,
    sessions: [],
    dashboardTabs: [],
    activeDashboardId: null,
    blankTab: false,
    activeId: null,
    sheet: "none",
    sheetParent: "none",
    sheetTrail: [],
  });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
});

describe("the command bar on a collector's dashboard", () => {
  it("opens as the dashboard's chat, whatever mode Settings chose", async () => {
    onDashboardTab();
    await mount();
    expect(mode("chat")).toBe("true");
    expect(mode("search")).toBe("false");
    expect(text()).toContain("collectors.data.title Nanotek");
    expect(text()).toContain("collectors.data.intro");
    expect(input()?.placeholder).toBe("collectors.data.placeholder");
  });

  it("sends a question to that collector's data and shows the answer", async () => {
    mocks.dataAsk.mockImplementation((request: { chatId: string }) =>
      Promise.resolve({ chatId: request.chatId, text: "Three items got cheaper." }),
    );
    onDashboardTab();
    await mount();
    await type("What got cheaper?");
    await submit();
    expect(mocks.dataAsk).toHaveBeenCalledWith(
      expect.objectContaining({ collectorId: "market.nanotek", message: "What got cheaper?" }),
    );
    expect(text()).toContain("What got cheaper?");
    expect(text()).toContain("Three items got cheaper.");
    expect(input()?.value).toBe("");
  });

  it("shows the first message and waits for a tap while previews are on", async () => {
    mocks.dataPreview.mockResolvedValue({ payload: "PAYLOAD TEXT", tokenEstimate: 1200 });
    mocks.dataAsk.mockImplementation((request: { chatId: string }) =>
      Promise.resolve({ chatId: request.chatId, text: "Done." }),
    );
    useApp.setState({ state: { aiPreview: true } as never });
    onDashboardTab();
    await mount();
    await type("What changed?");
    await submit();
    expect(text()).toContain("PAYLOAD TEXT");
    expect(mocks.dataAsk).not.toHaveBeenCalled();
    const send = [...host.querySelectorAll("button")].find(
      (b) => b.textContent === "collectors.send",
    );
    await act(async () => send?.click());
    expect(mocks.dataAsk).toHaveBeenCalledTimes(1);
    expect(text()).toContain("Done.");
  });

  it("holds the question until data read with the signed-in session is allowed", async () => {
    mocks.get.mockResolvedValue({ item: { hasRender: true } });
    mocks.dataAsk.mockImplementation((request: { chatId: string }) =>
      Promise.resolve({ chatId: request.chatId, text: "Calm." }),
    );
    onDashboardTab();
    await mount();
    expect(text()).toContain("collectors.data.sessionNotice");
    await type("How is it?");
    await submit();
    expect(mocks.dataAsk).not.toHaveBeenCalled();
    expect(text()).toContain("collectors.data.sessionNeeded");
    expect(input()?.value).toBe("How is it?");

    const allow = [...host.querySelectorAll("button")].find(
      (b) => b.textContent === "collectors.data.sessionAllow",
    );
    await act(async () => allow?.click());
    expect(text()).not.toContain("collectors.data.sessionNotice");
    await submit();
    expect(mocks.dataAsk).toHaveBeenCalledWith(
      expect.objectContaining({ collectorId: "market.nanotek", sessionDataOk: true }),
    );
  });

  it("keeps the other modes one tap away", async () => {
    onDashboardTab();
    await mount();
    const search = host.querySelector<HTMLButtonElement>('[data-testid="commandBar.mode.search"]');
    await act(async () => search?.click());
    expect(mode("search")).toBe("true");
    expect(text()).not.toContain("collectors.data.intro");
    expect(input()?.placeholder).toBe("commandBar.placeholder.search");
  });

  it("stays the ordinary bar away from a dashboard", async () => {
    useApp.setState({ sheet: "assistant" });
    await mount();
    expect(mode("search")).toBe("true");
    expect(text()).not.toContain("collectors.data.title");
    expect(input()?.placeholder).toBe("commandBar.placeholder.search");
  });

  it("sits above a dashboard page, but not above anything else", async () => {
    onDashboardTab({ sheetTrail: ["collector-dashboard"] });
    await mount();
    expect(host.firstElementChild?.className).toContain("z-[60]");
    onDashboardTab({ sheetTrail: [] });
    await mount();
    expect(host.firstElementChild?.className).toContain("z-40");
  });
  it("shows Auto's destination and lets the current text use the other route", async () => {
    useApp.setState({
      state: {
        aiPreview: false,
        commandBarMode: "auto",
        darkMode: DARK_MODE_DEFAULT,
        darkSites: {},
        videoControls: VIDEO_CONTROLS_DEFAULT,
        videoSites: {},
      } as never,
      sessions: [
        {
          id: "s",
          source: "typed",
          hubId: null,
          url: "https://youtube.com/watch?v=1",
          openedUrl: "https://youtube.com/watch?v=1",
          scope: "youtube.com",
          title: "YouTube",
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
          loadMs: 0,
          failedUrl: null,
          unopened: null,
          returnTo: null,
        },
      ],
      activeId: "s",
      blankTab: false,
      sheet: "assistant",
    });
    await mount();
    expect(text()).toContain("pageTools.thisSite");
    const thisSite = [...host.querySelectorAll("button")].find((button) =>
      button.textContent?.includes("pageTools.thisSite"),
    );
    await act(async () => thisSite?.click());
    expect(text()).toContain("settings.darkMode");
    expect(text()).toContain("settings.videoControls");
    await type("cheap flights");
    const alwaysOnChoices = [...host.querySelectorAll("button")].filter(
      (button) => button.textContent === "favorites.darkOn",
    );
    expect(alwaysOnChoices).toHaveLength(2);
    await act(async () => alwaysOnChoices[0]?.click());
    expect(useApp.getState().state?.darkSites["youtube.com"]?.mode).toBe("on");
    await act(async () => alwaysOnChoices[1]?.click());
    expect(useApp.getState().state?.videoSites["youtube.com"]?.panel).toBe(true);

    expect(text()).toContain("commandBar.autoSearch");
    const assistant = [...host.querySelectorAll("button")].find(
      (button) => button.textContent === "commandBar.autoAssistantInstead",
    );
    await act(async () => assistant?.click());
    expect(text()).toContain("commandBar.autoNow commandBar.autoAssistantDestination");

    const reset = [...host.querySelectorAll("button")].find(
      (button) => button.textContent === "commandBar.autoReset",
    );
    await act(async () => reset?.click());
    expect(text()).toContain("commandBar.autoSearch");
  });
});
