// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

const send = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve({})) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));
vi.mock("../../shared/ipc", async (original) => ({
  ...(await original<object>()),
  assistantRewrite: {
    prepare: () =>
      Promise.resolve({
        id: "job",
        providerName: "Provider",
        model: null,
        action: "rewrite",
        targetLanguage: null,
        scope: "selection",
        editable: true,
        payload: "text",
        tokenEstimate: 1,
      }),
    send,
    cancel: () => Promise.resolve(),
  },
}));

import { useEntitlementStore } from "../paywall/store";
import { RewritePanel } from "./RewritePanel";

let host: HTMLDivElement;
let root: Root;

const button = (label: string) =>
  [...document.querySelectorAll("button")].find((item) => item.textContent === label);

beforeEach(async () => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  Element.prototype.scrollTo = () => undefined;
  useEntitlementStore.setState({ status: "pro" });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  await act(async () => root.render(createElement(RewritePanel, { onBack: vi.fn() })));
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

it("sends the text once for one consent, however often the button is tapped", async () => {
  send.mockImplementation(() => new Promise(() => undefined));
  await act(async () => button("pageTools.previewRequest")?.click());
  act(() => document.querySelector<HTMLInputElement>('input[type="checkbox"]')?.click());
  act(() => button("rewrite.getResult")?.click());
  act(() => button("rewrite.getResult")?.click());
  expect(send).toHaveBeenCalledTimes(1);
});
