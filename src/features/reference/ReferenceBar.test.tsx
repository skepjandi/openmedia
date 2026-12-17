// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve({})) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));

import { useApp } from "../../app/store";
import { ReferenceBar } from "./ReferenceBar";

const SETTINGS = { opacity: 50, blend: "normal" as const };

let host: HTMLDivElement;
let root: Root;

const render = async () => {
  await act(async () => root.render(createElement(ReferenceBar)));
};

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  useApp.setState({ reference: null });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

describe("ReferenceBar", () => {
  it("renders nothing while no picture is on or being chosen", async () => {
    await render();

    expect(host.querySelector('[role="toolbar"]')).toBeNull();
  });

  it("offers opacity and Difference controls once a picture is shown", async () => {
    useApp.setState({ reference: { status: "shown", settings: SETTINGS } });
    await render();

    expect(host.querySelector<HTMLInputElement>('input[type="range"]')?.disabled).toBe(false);
    expect(
      host.querySelector<HTMLButtonElement>("button[aria-pressed]")?.getAttribute("aria-pressed"),
    ).toBe("false");
    expect(host.querySelector<HTMLButtonElement>("button[aria-pressed]")?.disabled).toBe(false);
  });

  it("reports a refused picture and disables the controls", async () => {
    useApp.setState({ reference: { status: "failed", settings: SETTINGS } });
    await render();

    expect(host.querySelector('[role="alert"]')?.textContent).toBe("referenceOverlay.failed");
    expect(host.querySelector<HTMLInputElement>('input[type="range"]')?.disabled).toBe(true);
    expect(host.querySelector<HTMLButtonElement>("button[aria-pressed]")?.disabled).toBe(true);
  });
});
