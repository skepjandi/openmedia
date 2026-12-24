// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve([])) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));

import { useApp } from "../../app/store";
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
  useApp.setState({ sheet: "none" });
});

it("is out of reach of Tab and screen readers while closed, and takes the typing when opened", async () => {
  const bar = host.querySelector<HTMLElement>(".command-bar");
  expect(bar?.hasAttribute("inert")).toBe(true);
  await act(async () => useApp.getState().openSheet("assistant"));
  expect(bar?.hasAttribute("inert")).toBe(false);
  expect(document.activeElement).toBe(bar?.querySelector("input"));
});
