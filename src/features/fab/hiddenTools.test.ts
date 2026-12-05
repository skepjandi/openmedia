import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import { useApp } from "../../app/store";
import { withoutHiddenTools } from "./hiddenTools";

const entries = [
  "stats",
  "tabs",
  "history",
  "profiles",
  "bookmark",
  "settings",
  "incognito",
  "controls",
  "darkMode",
  "favorite",
].map((kind) => ({ target: { kind } }));
const kinds = (list: typeof entries) => list.map(({ target }) => target.kind);

describe("withoutHiddenTools", () => {
  it("leaves every button when nothing is hidden", () => {
    expect(withoutHiddenTools(entries, [])).toBe(entries);
    expect(withoutHiddenTools(entries, undefined)).toBe(entries);
  });

  it("drops each hideable button and nothing else", () => {
    const left = kinds(withoutHiddenTools(entries, ["tabs", "darkMode"]));
    expect(left).toEqual([
      "stats",
      "history",
      "profiles",
      "bookmark",
      "settings",
      "incognito",
      "controls",
      "favorite",
    ]);
  });

  it("never drops Settings, Incognito or a site button, even if a saved file lists them", () => {
    const left = kinds(
      withoutHiddenTools(entries, ["settings", "incognito", "favorite", "bookmark"]),
    );
    expect(left).toEqual(kinds(entries));
  });
});

describe("hiding a fan button from Settings", () => {
  beforeEach(() => {
    invoke.mockReset().mockResolvedValue(undefined);
    useApp.setState({ state: { fanHidden: [] } as never, error: null });
  });

  it("reaches the fan: the saved list is what the fan filters by", async () => {
    await useApp.getState().setFanButtonHidden("history", true);
    await useApp.getState().setFanButtonHidden("darkMode", true);
    expect(invoke).toHaveBeenCalledWith("set_fan_button_hidden", {
      button: "history",
      hidden: true,
    });
    const hidden = useApp.getState().state?.fanHidden;
    expect(kinds(withoutHiddenTools(entries, hidden))).not.toContain("history");
    expect(kinds(withoutHiddenTools(entries, hidden))).not.toContain("darkMode");

    await useApp.getState().setFanButtonHidden("history", false);
    expect(kinds(withoutHiddenTools(entries, useApp.getState().state?.fanHidden))).toContain(
      "history",
    );
  });

  it("puts the button back when Rust refuses", async () => {
    invoke.mockRejectedValueOnce("no such fan button");
    await useApp.getState().setFanButtonHidden("tabs", true);
    expect(useApp.getState().state?.fanHidden).toEqual([]);
    expect(useApp.getState().error).not.toBeNull();
  });
});
