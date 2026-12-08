import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import { useApp } from "./store";
import { openingMode } from "../features/ai/route";
import type { AppState } from "../shared/ipc";

const stateWith = (commandBarMode: AppState["commandBarMode"]) => ({ commandBarMode }) as AppState;

beforeEach(() => {
  invoke.mockReset().mockResolvedValue(undefined);
  useApp.setState({ state: stateWith("chat"), error: null });
});

describe("the command bar's opening mode after Pro lapses", () => {
  it("opens in Auto while Pro is off, and a stored Chat choice can be replaced", async () => {
    const stored = () => useApp.getState().state?.commandBarMode ?? "auto";
    expect(openingMode(stored(), { pro: false, siteHasChat: false, dashboard: false })).toBe(
      "auto",
    );

    await useApp.getState().setCommandBarMode("auto");

    expect(invoke).toHaveBeenCalledWith("set_command_bar_mode", { mode: "auto" });
    expect(stored()).toBe("auto");
    expect(openingMode(stored(), { pro: true, siteHasChat: false, dashboard: false })).toBe("auto");
  });

  it("returns to Chat when Pro is restored and Chat was never replaced", () => {
    const stored = useApp.getState().state?.commandBarMode ?? "auto";
    expect(openingMode(stored, { pro: true, siteHasChat: false, dashboard: false })).toBe("chat");
  });

  it("keeps the previous choice when saving fails", async () => {
    invoke.mockRejectedValueOnce(new Error("disk full"));
    await useApp.getState().setCommandBarMode("link");
    expect(useApp.getState().state?.commandBarMode).toBe("chat");
  });
});
