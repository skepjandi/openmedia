// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve([])) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));

import { invoke } from "@tauri-apps/api/core";
import { useApp } from "../../app/store";
import { newSession } from "../web/sessions";
import { CommandBar } from "./CommandBar";

let host: HTMLDivElement;
let root: Root;

beforeEach(async () => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  window.matchMedia = vi.fn().mockReturnValue({
    matches: false,
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
  });
  Element.prototype.scrollTo = () => undefined;
  Element.prototype.scrollIntoView = () => undefined;
  useApp.setState({ sheet: "none" });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  await act(async () => root.render(createElement(CommandBar)));
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
  useApp.setState({ sheet: "none", sessions: [], activeId: null, blankTab: true });
  vi.mocked(invoke).mockImplementation(() => Promise.resolve([]));
});

it("is out of reach of Tab and screen readers while closed, and takes the typing when opened", async () => {
  const bar = host.querySelector<HTMLElement>(".command-bar");
  expect(bar?.hasAttribute("inert")).toBe(true);
  await act(async () => useApp.getState().openSheet("assistant"));
  expect(bar?.hasAttribute("inert")).toBe(false);
  expect(document.activeElement).toBe(bar?.querySelector("input"));
});

it("offers the reader the first time it opens on an article, also while the page still loads", async () => {
  const url = "https://example.com/story";
  let loaded = false;
  vi.mocked(invoke).mockImplementation((command) =>
    Promise.resolve(
      command !== "reader_extract"
        ? []
        : loaded
          ? { title: "Story", html: "<p>Text</p>", text: "Text" }
          : null,
    ),
  );
  const page = (loading: boolean) => ({ ...newSession("one", "typed", url, 0), url, loading });
  const show = async (session: ReturnType<typeof page>) =>
    act(async () => useApp.setState({ sessions: [session], activeId: "one", blankTab: false }));
  const more = () =>
    [...host.querySelectorAll("button")].find((button) => button.textContent === "pageTools.more");
  const reader = () => host.textContent?.includes("pageTools.reader") ?? false;

  await show(page(true));
  await act(async () => useApp.getState().openSheet("assistant"));
  await act(async () => more()?.click());
  expect(reader()).toBe(false);

  loaded = true;
  await show(page(false));
  expect(reader()).toBe(true);

  await act(async () => useApp.getState().closeSheet());
  await act(async () => useApp.getState().openSheet("assistant"));
  await act(async () => more()?.click());
  expect(reader()).toBe(true);
});
