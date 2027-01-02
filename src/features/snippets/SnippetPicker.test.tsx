// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

const insert = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve({})) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));
vi.mock("../../shared/ipc", async (original) => ({
  ...(await original<object>()),
  snippets: {
    settings: () =>
      Promise.resolve({
        snippets: [{ id: "s1", name: "Signature", text: "Best regards" }],
        triggers: false,
        triggerSites: {},
      }),
    insert,
  },
}));

import { SnippetPicker } from "./SnippetPicker";

let host: HTMLDivElement;
let root: Root;

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  Element.prototype.scrollTo = () => undefined;
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

it("inserts a snippet once when its row is tapped twice", async () => {
  let finish: (result: string) => void = () => undefined;
  insert.mockImplementation(() => new Promise((resolve) => (finish = resolve)));
  const onInserted = vi.fn();
  await act(async () =>
    root.render(
      createElement(SnippetPicker, { url: "https://example.com/", onBack: vi.fn(), onInserted }),
    ),
  );
  const row = [...document.querySelectorAll("button")].find((button) =>
    button.textContent?.includes("Best regards"),
  );
  act(() => row?.click());
  act(() => row?.click());
  await act(async () => finish("inserted"));
  expect(insert).toHaveBeenCalledTimes(1);
  expect(onInserted).toHaveBeenCalledTimes(1);
});
