// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve({})) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));

import { PanelScreen } from "./PanelScreen";

let host: HTMLDivElement;
let root: Root;

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  (Element.prototype as { scrollTo?: () => void }).scrollTo = () => undefined;
  host = document.createElement("div");
  host.style.backdropFilter = "blur(18px)";
  document.body.append(host);
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

describe("a command sheet sub-view", () => {
  it("renders outside the frosted sheet so it can cover the screen, and goes back", async () => {
    const onBack = vi.fn();
    await act(async () =>
      root.render(createElement(PanelScreen, { title: "QR code", onBack, children: "body text" })),
    );

    const dialog = document.querySelector<HTMLElement>('[role="dialog"]');
    expect(dialog?.textContent).toContain("body text");
    expect(host.contains(dialog)).toBe(false);

    act(() =>
      document.querySelector<HTMLButtonElement>('button[aria-label="common.back"]')?.click(),
    );
    expect(onBack).toHaveBeenCalledOnce();
  });
});
