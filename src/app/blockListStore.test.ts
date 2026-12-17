import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import { useApp } from "./store";
import type { BlockListSettings, SiteSettings } from "../shared/ipc";

const ann = { key: "/@ann", label: "Ann" };
const bob = { key: "/@bob", label: "Bob" };
const cat = { key: "/@cat", label: "Cat" };
const channels: BlockListSettings = {
  id: "channels",
  label: "Channels",
  blocked: [ann, bob],
  allowed: [],
};
const site = { recipeId: "youtube", blockLists: [channels] } as unknown as SiteSettings;

beforeEach(() => {
  invoke.mockReset().mockResolvedValue(null);
  useApp.setState({ sites: [site], error: null });
});

describe("editing a block list", () => {
  it("saves the shortened blocked list and passes the allowed list through", async () => {
    const saved = await useApp
      .getState()
      .setLocalBlockList("youtube", "channels", [ann], channels.allowed);

    expect(saved).toBe(true);
    expect(useApp.getState().sites[0].blockLists[0].blocked).toEqual([ann]);
    expect(invoke).toHaveBeenCalledWith("set_local_block_list", {
      recipeId: "youtube",
      ruleId: "channels",
      blocked: [ann],
      allowed: [],
    });
  });

  it("restores the previous list and reports the error when saving fails", async () => {
    invoke.mockRejectedValueOnce(new Error("disk full"));

    const saved = await useApp
      .getState()
      .setLocalBlockList("youtube", "channels", [ann], channels.allowed);

    expect(saved).toBe(false);
    expect(useApp.getState().sites[0].blockLists[0].blocked).toEqual([ann, bob]);
    expect(useApp.getState().error).not.toBeNull();
  });
});

describe("importing a block list file", () => {
  it("merges the lists Rust returns into the site without a reload", async () => {
    invoke.mockResolvedValueOnce({ channels: { blocked: [ann, bob, cat], allowed: [] } });

    const imported = await useApp.getState().importLocalBlockLists("youtube", "{}");

    expect(imported).toBe(true);
    expect(useApp.getState().sites[0].blockLists[0].blocked).toEqual([ann, bob, cat]);
    expect(invoke).toHaveBeenCalledWith("import_block_lists", {
      recipeId: "youtube",
      text: "{}",
    });
  });

  it("keeps the lists and reports the error when Rust refuses the file", async () => {
    invoke.mockRejectedValueOnce(new Error("bad file"));

    const imported = await useApp.getState().importLocalBlockLists("youtube", "nope");

    expect(imported).toBe(false);
    expect(useApp.getState().sites[0].blockLists[0].blocked).toEqual([ann, bob]);
    expect(useApp.getState().error).not.toBeNull();
  });
});
