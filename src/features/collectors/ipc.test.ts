import { describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import { collectors } from "./ipc";

describe("collectors.dashboardPanel", () => {
  it("returns the panel result the shell renders, not the id, span and hint around it", async () => {
    const result = { type: "text", title: "Note", body: "hello" };
    invoke.mockResolvedValue({ id: "all", span: 12, hint: null, result });
    await expect(
      collectors.dashboardPanel({ kind: "collector", id: "c" }, "all", { search: "x" }),
    ).resolves.toEqual(result);
    expect(invoke).toHaveBeenCalledWith("dashboard_panel", {
      target: { kind: "collector", id: "c" },
      panelId: "all",
      ctx: { search: "x" },
    });
  });
});
