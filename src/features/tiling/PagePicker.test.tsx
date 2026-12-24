// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve([])) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));

import { useApp } from "../../app/store";
import { PagePicker } from "./PagePicker";

const dropPage = useApp.getState().dropPage;
let host: HTMLDivElement;
let root: Root;

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  Element.prototype.scrollIntoView = () => undefined;
  host = document.body.appendChild(document.createElement("div"));
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
  useApp.setState({ dropPage });
});

it("stays until the chosen page opens, and opens it once however often Enter is pressed", async () => {
  let opened = () => {};
  const drop = vi.fn(() => new Promise<void>((resolve) => (opened = resolve)));
  const onClose = vi.fn();
  useApp.setState({ dropPage: drop });
  await act(async () => root.render(createElement(PagePicker, { side: "right", onClose })));

  const input = host.querySelector("input");
  if (!input) throw new Error("no field");
  const setValue = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
  await act(async () => {
    setValue?.call(input, "https://typed.example/");
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
  const enter = () => new KeyboardEvent("keydown", { key: "Enter", bubbles: true });
  await act(async () => {
    input.dispatchEvent(enter());
    input.dispatchEvent(enter());
  });
  expect(drop).toHaveBeenCalledOnce();
  expect(onClose).not.toHaveBeenCalled();

  await act(async () => opened());
  expect(onClose).toHaveBeenCalledOnce();
});
