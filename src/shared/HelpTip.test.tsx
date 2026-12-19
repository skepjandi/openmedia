// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve({})) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../i18n/useT", () => ({
  useT: () => (key: string, params?: { name?: string }) =>
    params?.name ? `${key}:${params.name}` : key,
}));

import { HelpTip } from "./HelpTip";

let host: HTMLDivElement;
let root: Root;

const render = () =>
  act(async () =>
    root.render(
      createElement(HelpTip, { title: "Snippets", children: "Reusable text for pages." }),
    ),
  );
const trigger = () => host.querySelector<HTMLButtonElement>("button[aria-haspopup='dialog']");
const dialog = () => document.body.querySelector("[role='dialog']");

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

describe("the help button", () => {
  it("is named for what it explains and opens nothing until tapped", async () => {
    await render();

    expect(trigger()?.getAttribute("aria-label")).toBe("help.about:Snippets");
    expect(dialog()).toBeNull();
  });

  it("shows the explanation under the title when tapped", async () => {
    await render();
    act(() => trigger()?.click());

    expect(dialog()?.getAttribute("aria-label")).toBe("Snippets");
    expect(dialog()?.textContent).toContain("Reusable text for pages.");
  });

  it("closes from Got it, from a tap outside the card, and from Escape", async () => {
    await render();

    act(() => trigger()?.click());
    act(() => document.body.querySelector<HTMLButtonElement>("[role='dialog'] button")?.click());
    expect(dialog()).toBeNull();

    act(() => trigger()?.click());
    act(() => (dialog() as HTMLElement).click());
    expect(dialog()).toBeNull();

    act(() => trigger()?.click());
    act(() => {
      dialog()?.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    });
    expect(dialog()).toBeNull();
  });

  it("stays open when the card itself is tapped", async () => {
    await render();
    act(() => trigger()?.click());
    act(() => document.body.querySelector<HTMLElement>("[role='dialog'] h2")?.click());

    expect(dialog()).not.toBeNull();
  });
});
