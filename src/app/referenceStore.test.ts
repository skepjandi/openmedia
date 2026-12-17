import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import { useApp } from "./store";
import type { AppState } from "../shared/ipc";

const SETTINGS = { opacity: 50, blend: "normal" as const };

beforeEach(() => {
  invoke.mockReset();
  invoke.mockResolvedValue({});
  useApp.setState({
    state: { referenceOverlay: false } as unknown as AppState,
    reference: null,
    error: null,
  });
});

describe("setReferenceOverlay", () => {
  it("persists the switch when it is turned on", async () => {
    await useApp.getState().setReferenceOverlay(true);

    const saved = invoke.mock.calls.filter((call) => call[0] === "set_reference_overlay");
    expect(saved).toEqual([["set_reference_overlay", { enabled: true }]]);
    expect(useApp.getState().state?.referenceOverlay).toBe(true);
  });

  it("removes a shown overlay when it is turned off", async () => {
    useApp.setState({
      state: { referenceOverlay: true } as unknown as AppState,
      reference: { status: "shown", settings: SETTINGS },
    });

    await useApp.getState().setReferenceOverlay(false);

    expect(useApp.getState().reference).toBeNull();
    const saved = invoke.mock.calls.filter((call) => call[0] === "set_reference_overlay");
    expect(saved).toEqual([["set_reference_overlay", { enabled: false }]]);
  });

  it("rolls the switch back when saving fails", async () => {
    invoke.mockImplementation((name: string) =>
      name === "set_reference_overlay"
        ? Promise.reject(new Error("disk full"))
        : Promise.resolve({}),
    );

    await useApp.getState().setReferenceOverlay(true);

    expect(useApp.getState().state?.referenceOverlay).toBe(false);
  });
});
