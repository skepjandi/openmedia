// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const status = vi.hoisted(() => vi.fn<(session: string) => Promise<boolean>>());
const reportError = vi.hoisted(() => vi.fn());

vi.mock("../../shared/ipc", () => ({ favoriteLock: { status } }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));
vi.mock("../../app/store", () => ({
  appError: String,
  selectPage: (state: { page: { id: string } }) => state.page,
  useApp: (select: (state: unknown) => unknown) => select({ page: { id: "session" }, reportError }),
}));

import { FavoriteLockCover } from "./FavoriteLockCover";

let host: HTMLDivElement;
let root: Root;

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  status.mockReset();
  reportError.mockReset();
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

const render = () => act(async () => root.render(createElement(FavoriteLockCover)));
const cover = () => host.querySelector("[data-hit]");
const lockNotice = () => host.querySelector("[role=status]");

describe("FavoriteLockCover", () => {
  it("covers the page without calling it locked while the answer is on its way", async () => {
    let answer: (locked: boolean) => void = () => undefined;
    status.mockReturnValue(new Promise((resolve) => (answer = resolve)));
    await render();
    expect(cover()).not.toBeNull();
    expect(lockNotice()).toBeNull();

    await act(async () => answer(false));
    expect(cover()).toBeNull();
  });

  it("offers to unlock a page that is locked", async () => {
    status.mockResolvedValue(true);
    await render();
    expect(lockNotice()).not.toBeNull();
    expect(host.querySelector("button")).not.toBeNull();
  });

  it("stays covered with a way out when the answer never comes", async () => {
    status.mockRejectedValue("gone");
    await render();
    expect(cover()).not.toBeNull();
    expect(host.querySelector("button")).not.toBeNull();
    expect(reportError).toHaveBeenCalledWith("gone");
  });
});
