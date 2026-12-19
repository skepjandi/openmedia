// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve({})) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));
vi.mock("../../shared/ipc", () => ({
  pageTools: {
    audit: vi.fn(() => Promise.resolve({ total: 0, findings: [], counts: {}, truncated: false })),
    auditHighlight: vi.fn(() => Promise.resolve("cleared")),
  },
}));

import { AuditPanel } from "./AuditPanel";
import { useAudit } from "./auditStore";

let host: HTMLDivElement;
let root: Root;

const panel = () => host.querySelector<HTMLElement>('[role="region"]');

const pointer = (type: string, clientY: number) =>
  Object.assign(new Event(type, { bubbles: true }), { clientY, pointerId: 1 });

beforeEach(async () => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  Element.prototype.setPointerCapture = () => undefined;
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  await act(async () => root.render(createElement(AuditPanel)));
  act(() => useAudit.setState({ open: true, status: "done", report: null, error: null }));
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
  useAudit.setState({ open: false });
});

describe("the page check card", () => {
  it("takes touches in the shell, so its buttons are not swallowed by the page", () => {
    expect(panel()?.hasAttribute("data-hit")).toBe(true);
  });

  it("closes from a large close button", () => {
    act(() => host.querySelector<HTMLButtonElement>('button[aria-label="audit.close"]')?.click());
    expect(useAudit.getState().open).toBe(false);
  });

  it("closes when the grip is dragged down far enough, and stays when dragged a little", () => {
    const grip = host.querySelector<HTMLElement>(".touch-none");
    act(() => {
      grip?.dispatchEvent(pointer("pointerdown", 100));
      grip?.dispatchEvent(pointer("pointermove", 120));
      grip?.dispatchEvent(pointer("pointerup", 120));
    });
    expect(useAudit.getState().open).toBe(true);

    act(() => {
      grip?.dispatchEvent(pointer("pointerdown", 100));
      grip?.dispatchEvent(pointer("pointermove", 200));
      grip?.dispatchEvent(pointer("pointerup", 200));
    });
    expect(useAudit.getState().open).toBe(false);
  });
});
