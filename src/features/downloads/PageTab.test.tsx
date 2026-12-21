// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const sniff = vi.hoisted(() => vi.fn());
const add = vi.hoisted(() => vi.fn());

vi.mock("../../shared/ipc", () => ({ downloads: { sniff, add } }));
vi.mock("./Thumb", () => ({ Thumb: () => null }));
vi.mock("../../app/store", () => ({ selectLocale: () => "en", useApp: () => "en" }));

import { PageTab } from "./PageTab";

const page = {
  page: { url: "https://example.com/", title: "Example" },
  items: [
    { url: "https://example.com/a.png", kind: "image", label: "a", width: 0, height: 0 },
    { url: "https://example.com/b.png", kind: "image", label: "b", width: 0, height: 0 },
  ],
};

let host: HTMLDivElement;
let root: Root;

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  sniff.mockReset().mockResolvedValue(page);
  add.mockReset().mockResolvedValue(undefined);
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

const render = (onError: (message: string) => void) =>
  act(async () => {
    root.render(createElement(PageTab, { onAdded: () => undefined, onError }));
  });

describe("PageTab", () => {
  it("keeps the picked items when the parent re-renders with a new error handler", async () => {
    await render(() => undefined);
    const box = host.querySelector<HTMLInputElement>('input[type="checkbox"]');
    expect(box).not.toBeNull();
    await act(async () => box?.click());
    expect(host.querySelector<HTMLInputElement>('input[type="checkbox"]')?.checked).toBe(true);

    await render(() => undefined);

    expect(sniff).toHaveBeenCalledTimes(1);
    expect(host.querySelector<HTMLInputElement>('input[type="checkbox"]')?.checked).toBe(true);
  });
});
