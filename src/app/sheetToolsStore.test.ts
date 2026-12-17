import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import { useApp } from "./store";
import type { AppState } from "../shared/ipc";

const stateWith = (sheetTools: AppState["sheetTools"]) => ({ sheetTools }) as AppState;

beforeEach(() => {
  invoke.mockReset().mockResolvedValue(undefined);
  useApp.setState({ state: stateWith(["find", "share"]), error: null });
});

describe("the command sheet's chosen tools", () => {
  it("saves the new choice and keeps it in the app state", async () => {
    await useApp.getState().setSheetTools(["reader", "snippets"]);

    expect(invoke).toHaveBeenCalledWith("set_sheet_tools", { tools: ["reader", "snippets"] });
    expect(useApp.getState().state?.sheetTools).toEqual(["reader", "snippets"]);
  });

  it("returns to the previous choice when saving fails", async () => {
    invoke.mockRejectedValueOnce(new Error("disk full"));
    await useApp.getState().setSheetTools(["reader"]);

    expect(useApp.getState().state?.sheetTools).toEqual(["find", "share"]);
    expect(useApp.getState().error).not.toBeNull();
  });

  it("returns to keeping every tool inline when that was the previous state", async () => {
    useApp.setState({ state: stateWith(null) });
    invoke.mockRejectedValueOnce(new Error("disk full"));
    await useApp.getState().setSheetTools(["find"]);

    expect(useApp.getState().state?.sheetTools).toBeNull();
  });
});
