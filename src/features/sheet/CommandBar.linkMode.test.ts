// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  invoke: vi.fn(),
  translate: (key: string, values?: Record<string, string>) =>
    values ? `${key} ${Object.values(values).join(" ")}` : key,
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: mocks.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({ useT: () => mocks.translate }));

import { useApp } from "../../app/store";
import { useEntitlementStore } from "../paywall/store";
import { CommandBar } from "./CommandBar";

const provider = { id: "p", name: "P", kind: "anthropic", baseUrl: "", model: null, hasKey: true };
const session = {
  id: "s",
  source: "typed",
  hubId: null,
  url: "https://example.com/a",
  openedUrl: "https://example.com/a",
  scope: "example.com",
  title: "Example",
  loading: false,
  progress: 1,
  canGoBack: false,
  canGoForward: false,
  playing: false,
  restoredBack: [],
  failureReason: null,
  painted: true,
  lastUsed: 0,
};

let host: HTMLDivElement;
let root: Root;

const mount = () => act(async () => root.render(createElement(CommandBar)));
const field = () => host.querySelector<HTMLInputElement>("form input")?.value;

const openBar = (commandBarMode: string, page: boolean) =>
  useApp.setState({
    state: { aiPreview: false, commandBarMode } as never,
    sessions: page ? [session as never] : [],
    activeId: page ? "s" : null,
    blankTab: !page,
    sheet: "assistant",
    sheetTrail: [],
    assistant: { status: "idle", draft: "" } as never,
  });

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  Element.prototype.scrollIntoView = () => undefined;
  mocks.invoke.mockImplementation((command: string) =>
    Promise.resolve(
      command === "ai_state"
        ? { providers: [provider], activeId: "p" }
        : command === "chat_list" || command === "site_permissions"
          ? []
          : null,
    ),
  );
  useEntitlementStore.setState({ status: "free", configured: true, snapshot: null });
  useApp.setState({ dashboardTabs: [], activeDashboardId: null, sheetParent: "none" });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
});

describe("the command bar's Link mode", () => {
  it("shows the current tab's address over a loaded page", async () => {
    openBar("link", true);
    await mount();
    expect(field()).toBe("https://example.com/a");
  });

  it("stays empty over an empty tab", async () => {
    openBar("link", false);
    await mount();
    expect(field()).toBe("");
  });

  it("leaves other modes empty", async () => {
    openBar("search", true);
    await mount();
    expect(field()).toBe("");
  });
});
