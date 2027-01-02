// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

const saved = vi.hoisted(() => ({
  id: "1",
  url: "https://example.com/news/story",
  article: {
    title: "Story",
    text: "Read more",
    html: '<p>Read <a href="../more"><em>more</em></a> or <a href="javascript:alert(1)">this</a>.</p>',
  },
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn((command: string) =>
    Promise.resolve(command === "offline_pages_list" ? [saved] : null),
  ),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));

import { useApp } from "../../app/store";
import { PageTools } from "./PageTools";

const openAddress = vi.fn(() => Promise.resolve());
let host: HTMLDivElement;
let root: Root;

const button = (label: string) =>
  [...document.querySelectorAll("button")].find((found) => found.textContent?.includes(label));

const link = () => {
  const links = [...document.querySelectorAll<HTMLElement>(".reader-content a")];
  expect(links).toHaveLength(1);
  return links[0];
};

beforeEach(async () => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  Element.prototype.scrollIntoView = () => undefined;
  Element.prototype.scrollTo = () => undefined;
  openAddress.mockClear();
  useApp.setState({ openAddress });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  await act(async () => root.render(createElement(PageTools, { onDone: () => undefined })));
  await act(async () => button("pageTools.more")?.click());
  await act(async () => button("pageTools.savedPages")?.click());
  await act(async () => button("Story")?.click());
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

it("opens a saved page's link through the store on a tap", async () => {
  expect(link().getAttribute("role")).toBe("link");
  expect(link().tabIndex).toBe(0);
  expect(link().hasAttribute("href")).toBe(false);

  await act(async () => link().querySelector("em")?.click());
  expect(openAddress).toHaveBeenCalledExactlyOnceWith("https://example.com/more");
});

it("opens a link with the keyboard", async () => {
  await act(async () => {
    link().dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  });
  expect(openAddress).toHaveBeenCalledExactlyOnceWith("https://example.com/more");
});
