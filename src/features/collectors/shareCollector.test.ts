// @vitest-environment jsdom
import { createElement, act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  list: vi.fn(),
  sharePreview: vi.fn(),
  shareStart: vi.fn(),
  available: vi.fn(),
  account: vi.fn(),
  status: vi.fn(),
  cancel: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve(null)) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({
  useT: () => (key: string, values?: Record<string, unknown>) =>
    values?.login ? `${key} ${String(values.login)}` : key,
}));
vi.mock("./ipc", () => ({
  collectors: {
    list: mocks.list,
    sharePreview: mocks.sharePreview,
    shareStart: mocks.shareStart,
  },
}));
vi.mock("../library/ipc", () => ({
  share: {
    available: mocks.available,
    account: mocks.account,
    status: mocks.status,
    cancel: mocks.cancel,
    signOut: vi.fn(),
    open: vi.fn(),
  },
}));

import { useApp } from "../../app/store";
import { CollectorGroup, RecipeGroup } from "../settings/SitesGroups";
import { ShareCollectorScreen } from "./ShareCollectorScreen";

const collector = (id: string, origin: "local" | "official") => ({
  id,
  name: `name-${id}`,
  origin,
});
const definitionOf = (id: string) => `{"id":"${id}"}`;

let host: HTMLDivElement;
let root: Root;

const render = async (element: ReturnType<typeof createElement>) => {
  await act(async () => root.render(element));
};
const settle = () => act(async () => {});
const buttons = () => Array.from(host.querySelectorAll<HTMLButtonElement>("button"));
const buttonNamed = (text: string) =>
  buttons().find((button) => button.textContent?.includes(text));
const sendButton = () => buttonNamed("share.github.continue") ?? buttonNamed("share.github.send");
const select = () => host.querySelector<HTMLButtonElement>('button[aria-haspopup="listbox"]');
const choices = () => Array.from(document.querySelectorAll<HTMLElement>('[role="option"]'));

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  (Element.prototype as { scrollTo?: () => void }).scrollTo = () => undefined;
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  mocks.list.mockResolvedValue([
    collector("official-1", "official"),
    collector("mine-1", "local"),
    collector("mine-2", "local"),
  ]);
  mocks.sharePreview.mockImplementation((id: string) => Promise.resolve(definitionOf(id)));
  mocks.shareStart.mockResolvedValue({ id: "share-1" });
  mocks.available.mockResolvedValue(true);
  mocks.account.mockResolvedValue(null);
  mocks.status.mockResolvedValue({ state: "waiting" });
  mocks.cancel.mockResolvedValue(undefined);
  useApp.setState({
    sheet: "share-collector",
    sheetParent: "settings",
    sites: [],
    shareCollectorId: null,
  });
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
  vi.useRealTimers();
  vi.clearAllMocks();
});

describe("ShareCollectorScreen", () => {
  it("offers only your own collectors and previews the first", async () => {
    await render(createElement(ShareCollectorScreen));
    await settle();

    await act(async () => select()?.click());
    expect(choices().map((choice) => choice.textContent)).toEqual(["name-mine-1", "name-mine-2"]);
    await act(async () => select()?.click());
    expect(host.querySelector("pre")?.textContent).toBe(definitionOf("mine-1"));
  });

  it("starts on the collector it was opened from and sends that one", async () => {
    useApp.setState({ shareCollectorId: "mine-2" });
    await render(createElement(ShareCollectorScreen));
    await settle();

    expect(host.querySelector("pre")?.textContent).toBe(definitionOf("mine-2"));
    await act(async () => sendButton()?.click());
    expect(mocks.shareStart).toHaveBeenCalledWith(definitionOf("mine-2"));
  });

  it("sends exactly the previewed definition", async () => {
    await render(createElement(ShareCollectorScreen));
    await settle();

    await act(async () => sendButton()?.click());

    expect(mocks.shareStart).toHaveBeenCalledTimes(1);
    expect(mocks.shareStart).toHaveBeenCalledWith(definitionOf("mine-1"));
  });

  it("previews and sends the collector picked later, never the earlier one", async () => {
    await render(createElement(ShareCollectorScreen));
    await settle();

    await act(async () => select()?.click());
    await act(async () => choices()[1]?.click());
    await settle();
    expect(host.querySelector("pre")?.textContent).toBe(definitionOf("mine-2"));

    await act(async () => sendButton()?.click());
    expect(mocks.shareStart).toHaveBeenCalledWith(definitionOf("mine-2"));
  });

  it("blocks sending and shows the reason when the preview fails", async () => {
    mocks.sharePreview.mockRejectedValue("collector is not valid");
    await render(createElement(ShareCollectorScreen));
    await settle();

    expect(host.querySelector('[role="alert"]')?.textContent).toBe("collector is not valid");
    expect(host.querySelector("pre")).toBeNull();
    expect(sendButton()?.disabled).toBe(true);
    expect(mocks.shareStart).not.toHaveBeenCalled();
  });

  it("says so when there is nothing of your own to share", async () => {
    mocks.list.mockResolvedValue([collector("official-1", "official")]);
    await render(createElement(ShareCollectorScreen));
    await settle();

    expect(host.textContent).toContain("shareCollector.none");
    expect(select()).toBeNull();
    expect(sendButton()).toBeUndefined();
  });

  it("shows why the device refused the share and keeps the form", async () => {
    mocks.shareStart.mockRejectedValue(new Error("Too many shares today."));
    await render(createElement(ShareCollectorScreen));
    await settle();

    await act(async () => sendButton()?.click());
    await settle();

    expect(host.querySelector('[role="alert"]')?.textContent).toBe("Too many shares today.");
    expect(select()).not.toBeNull();
  });

  it("waits for GitHub, then thanks, and Done returns to the form", async () => {
    vi.useFakeTimers();
    mocks.status.mockResolvedValue({
      state: "done",
      prUrl: "https://example.test/pr/1",
      login: "octo",
      error: null,
      errorCode: null,
    });
    await render(createElement(ShareCollectorScreen));
    await settle();

    await act(async () => sendButton()?.click());
    expect(host.textContent).toContain("share.github.waiting");
    expect(select()).toBeNull();

    await act(async () => vi.advanceTimersByTimeAsync(2100));
    expect(host.textContent).toContain("share.github.thanks");

    await act(async () => buttonNamed("common.done")?.click());
    expect(select()).not.toBeNull();
  });

  it("cancelling while waiting drops the share and shows the form again", async () => {
    await render(createElement(ShareCollectorScreen));
    await settle();

    await act(async () => sendButton()?.click());
    await act(async () => buttonNamed("common.cancel")?.click());

    expect(mocks.cancel).toHaveBeenCalledWith("share-1");
    expect(select()).not.toBeNull();
  });

  it("the back button returns to Settings", async () => {
    useApp.setState({ sheet: "share-collector", sheetParent: "settings" });
    await render(createElement(ShareCollectorScreen));
    await settle();

    await act(async () =>
      host.querySelector<HTMLButtonElement>('button[aria-label="common.back"]')?.click(),
    );

    expect(useApp.getState().sheet).toBe("settings");
  });
});

describe("Settings groups", () => {
  it("puts recipe rows in one card and collector rows in another", async () => {
    await render(
      createElement("div", null, createElement(RecipeGroup), createElement(CollectorGroup)),
    );
    await settle();

    const cards = Array.from(host.querySelectorAll("section")).map((section) => ({
      heading: section.querySelector("h2")?.textContent,
      rows: Array.from(section.querySelectorAll("button")).map(
        (button) => button.querySelector("span span")?.textContent,
      ),
    }));
    expect(cards).toEqual([
      { heading: "recipes.title", rows: ["recipes.title", "library.title", "shareRecipe.link"] },
      {
        heading: "collectors.title",
        rows: [
          "collectors.title",
          "collectors.library.title",
          "collectors.widgets",
          "shareCollector.link",
        ],
      },
    ]);
  });

  it("hides both share rows in a build without a share address", async () => {
    mocks.available.mockResolvedValue(false);
    await render(
      createElement("div", null, createElement(RecipeGroup), createElement(CollectorGroup)),
    );
    await settle();

    expect(host.textContent).not.toContain("shareRecipe.link");
    expect(host.textContent).not.toContain("shareCollector.link");
  });

  it("opens the Share a collector page from its row", async () => {
    useApp.setState({ sheet: "settings" });
    await render(createElement(CollectorGroup));
    await settle();

    await act(async () => buttonNamed("shareCollector.link")?.click());

    expect(useApp.getState().sheet).toBe("share-collector");
  });
});
