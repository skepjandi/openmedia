// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve(null)) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));

import { useApp, type Sheet } from "../../app/store";
import { Fab } from "./Fab";

let host: HTMLDivElement;
let root: Root;

const show = async (sheet: Sheet) => {
  useApp.setState({ sheet });
  await act(async () => root.render(createElement(Fab)));
  const button = host.querySelector<HTMLButtonElement>('button[aria-label="fab.assistant"]');
  if (!button) throw new Error("the floating button is not rendered");
  return { button, layer: button.closest<HTMLElement>("div.relative") };
};

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  useApp.setState({ onboardingOpen: false, desktop: false });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
});

describe("the floating button", () => {
  it("stays on a collector dashboard, above the page it is drawn over", async () => {
    const { button, layer } = await show("collector-dashboard");
    expect(button.dataset.hit).toBe("fab");
    expect(button.className).not.toContain("opacity-0");
    expect(layer?.style.zIndex).toBe("55");
  });

  it("is where it always was on the site, with no layer of its own", async () => {
    const { button, layer } = await show("none");
    expect(button.dataset.hit).toBe("fab");
    expect(layer?.style.zIndex).toBe("");
  });

  it("is still hidden under other pages", async () => {
    for (const sheet of ["settings", "collectors", "tabs", "assistant"] as const) {
      const { button } = await show(sheet);
      expect(button.dataset.hit, sheet).toBeUndefined();
      expect(button.className, sheet).toContain("opacity-0");
    }
  });
});
