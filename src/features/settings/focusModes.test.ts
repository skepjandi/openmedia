import { describe, expect, it } from "vitest";
import type { FocusMode, SiteSettings } from "../../shared/ipc";
import {
  applyFocusMode,
  defaultFocusOptions,
  previewFocusMode,
  snapshotFocusOptions,
} from "./focusModeUtils";

const site: SiteSettings = {
  recipeId: "recipe",
  name: "Example",
  homepage: "https://example.com/",
  favorite: false,
  options: [
    {
      id: "toggle",
      label: "Toggle",
      description: "A switch",
      group: "content",
      choices: [],
      value: false,
      default: false,
    },
    {
      id: "choice",
      label: "Choice",
      description: "A choice",
      group: "content",
      choices: [
        { id: "show", label: "Show" },
        { id: "hide", label: "Hide" },
      ],
      value: "show",
      default: "show",
    },
  ],
  muteTargets: [],
  blockLists: [],
  bottomMargin: null,
  origin: "user",
  author: null,
  hub: null,
  recipeVersion: "1.0.0",
  health: [],
  repairedRules: [],
};

const mode: FocusMode = {
  id: "mode-1",
  name: "Reading",
  options: { recipe: { toggle: true, choice: "hide", removed: true, choiceRenamed: "gone" } },
};

describe("focus modes", () => {
  it("snapshots current choices and previews missing or renamed options without guessing", () => {
    expect(snapshotFocusOptions([site])).toEqual({ recipe: { toggle: false, choice: "show" } });
    const preview = previewFocusMode(mode, [site]);
    expect(
      preview.changes.map(({ optionId, current, value }) => ({ optionId, current, value })),
    ).toEqual([
      { optionId: "toggle", current: false, value: true },
      { optionId: "choice", current: "show", value: "hide" },
    ]);
    expect(preview.unavailable).toEqual([
      { recipeId: "recipe", optionId: "removed" },
      { recipeId: "recipe", optionId: "choiceRenamed" },
    ]);
  });

  it("keeps successful assignments when the settings lock refuses one, then applies both when unlocked", async () => {
    const preview = previewFocusMode(mode, [site]);
    const locked = await applyFocusMode(preview, async (_recipeId, optionId) => {
      if (optionId === "toggle") throw new Error("usage-locked");
    });
    expect(locked.applied).toBe(1);
    expect(locked.refused.map((entry) => entry.optionId)).toEqual(["toggle"]);

    const unlocked = await applyFocusMode(preview, async () => undefined);
    expect(unlocked).toEqual({ applied: 2, refused: [] });
  });

  it("builds a reversible default-values plan for the current recipe set", () => {
    const current = {
      ...site,
      options: site.options.map((option) =>
        option.id === "toggle" ? { ...option, value: true } : { ...option, value: "hide" },
      ),
    };
    const defaults: FocusMode = {
      id: "defaults",
      name: "",
      options: defaultFocusOptions([current]),
    };
    expect(previewFocusMode(defaults, [current]).changes.map((entry) => entry.value)).toEqual([
      false,
      "show",
    ]);
  });
});
