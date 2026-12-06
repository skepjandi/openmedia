// @vitest-environment jsdom
import { createElement, act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  start: vi.fn(),
  account: vi.fn(),
  status: vi.fn(),
  cancel: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve(null)) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));
vi.mock("./ipc", () => ({
  share: {
    start: mocks.start,
    account: mocks.account,
    status: mocks.status,
    cancel: mocks.cancel,
    signOut: vi.fn(),
    open: vi.fn(),
  },
}));

import { useApp } from "../../app/store";
import type { SiteSettings } from "../../shared/ipc";
import { ShareRecipeScreen } from "./ShareRecipeScreen";

const site = (recipeId: string, origin: string) =>
  ({ recipeId, name: `name-${recipeId}`, origin }) as unknown as SiteSettings;

let host: HTMLDivElement;
let root: Root;

const buttonNamed = (text: string) =>
  Array.from(host.querySelectorAll<HTMLButtonElement>("button")).find((button) =>
    button.textContent?.includes(text),
  );

beforeEach(async () => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  (Element.prototype as { scrollTo?: () => void }).scrollTo = () => undefined;
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  mocks.start.mockResolvedValue({ id: "share-1" });
  mocks.account.mockResolvedValue("octo");
  mocks.status.mockResolvedValue({ state: "waiting" });
  mocks.cancel.mockResolvedValue(undefined);
  useApp.setState({
    sheet: "share-recipe",
    sheetParent: "settings",
    sites: [site("imported-1", "imported"), site("mine-1", "user"), site("mine-ai", "ai")],
  });
  await act(async () => root.render(createElement(ShareRecipeScreen)));
  await act(async () => {});
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
  vi.clearAllMocks();
});

describe("ShareRecipeScreen", () => {
  it("offers only your own recipes and sends the first with its suggested summary", async () => {
    const options = Array.from(host.querySelectorAll("option")).map((option) => option.value);
    expect(options).toEqual(["mine-1", "mine-ai"]);

    await act(async () => buttonNamed("share.github.send")?.click());

    expect(mocks.start).toHaveBeenCalledWith("mine-1", "name-mine-1");
  });

  it("shows the waiting step after sending, and cancelling brings the form back", async () => {
    await act(async () => buttonNamed("share.github.send")?.click());
    expect(host.textContent).toContain("share.github.waiting");
    expect(host.querySelector("select")).toBeNull();

    await act(async () => buttonNamed("common.cancel")?.click());

    expect(mocks.cancel).toHaveBeenCalledWith("share-1");
    expect(host.querySelector("select")).not.toBeNull();
  });
});
