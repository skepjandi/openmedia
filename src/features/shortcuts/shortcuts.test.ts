import { describe, expect, it, vi } from "vitest";
import type { Favorite, FocusMode, SiteSettings } from "../../shared/ipc";
import {
  MAX_PIN_ICON_BYTES,
  pinFavoriteDescriptor,
  runShortcut,
  shortcutItems,
  type ShortcutActions,
} from "./shortcuts";

const favorite: Favorite = {
  id: "f1",
  name: "News",
  url: "https://news.example/",
  notify: false,
};

const site = {
  recipeId: "r1",
  options: [{ id: "hide", value: false, default: false, choices: [] }],
} as unknown as SiteSettings;

const mode: FocusMode = { id: "m1", name: "Work", options: { r1: { hide: true, gone: true } } };

function actions(overrides: Partial<ShortcutActions> = {}): ShortcutActions {
  return {
    favorites: () => [favorite],
    openFavorite: vi.fn(),
    sites: () => Promise.resolve([site]),
    focusModes: () => Promise.resolve([mode]),
    writeOption: vi.fn(() => Promise.resolve()),
    reloadSites: vi.fn(() => Promise.resolve()),
    ...overrides,
  };
}

describe("shortcutItems", () => {
  it("keeps only id and a trimmed, bounded name", () => {
    expect(
      shortcutItems([
        { id: "a", name: "  Mail  " },
        { id: "b", name: "   " },
        { id: "c", name: "x".repeat(200) },
      ]),
    ).toEqual([
      { id: "a", name: "Mail" },
      { id: "c", name: "x".repeat(80) },
    ]);
  });
});

describe("pinFavoriteDescriptor", () => {
  it("keeps only the saved favorite's safe id, landing address, label, and bounded cached icon", () => {
    expect(
      pinFavoriteDescriptor({
        ...favorite,
        name: "  News  ",
        landing: "https://news.example/latest",
        icon: "data:image/png;base64,aGVsbG8=",
      }),
    ).toEqual({
      id: "f1",
      label: "News",
      url: "https://news.example/latest",
      deepLink: "openmedia://favorite/f1",
      icon: "data:image/png;base64,aGVsbG8=",
      fallback: "N",
    });
  });

  it("uses a monogram for missing, oversized, or malformed icons and refuses unsafe descriptors", () => {
    expect(pinFavoriteDescriptor(favorite)?.icon).toBeNull();
    expect(
      pinFavoriteDescriptor({
        ...favorite,
        icon: `data:image/png;base64,${"A".repeat(Math.ceil(MAX_PIN_ICON_BYTES / 3) * 4 + 1)}`,
      })?.icon,
    ).toBeNull();
    expect(pinFavoriteDescriptor({ ...favorite, id: "../x" })).toBeNull();
    expect(pinFavoriteDescriptor({ ...favorite, url: "javascript:alert(1)" })).toBeNull();
  });
});

describe("runShortcut", () => {
  it("opens a saved favorite and nothing else", async () => {
    const run = actions();
    expect(await runShortcut({ kind: "favorite", id: "f1" }, run)).toEqual({
      applied: 0,
      skipped: 0,
    });
    expect(run.openFavorite).toHaveBeenCalledWith(favorite);
    expect(run.writeOption).not.toHaveBeenCalled();
  });

  it("does nothing for a favorite that no longer exists", async () => {
    const run = actions();
    expect(await runShortcut({ kind: "favorite", id: "gone" }, run)).toBeNull();
    expect(run.openFavorite).not.toHaveBeenCalled();
  });

  it("applies a focus mode through the option write and reloads the sites", async () => {
    const run = actions();
    expect(await runShortcut({ kind: "focus", id: "m1" }, run)).toEqual({ applied: 1, skipped: 1 });
    expect(run.writeOption).toHaveBeenCalledWith("r1", "hide", true);
    expect(run.reloadSites).toHaveBeenCalledOnce();
  });

  it("counts what the settings lock refused instead of forcing it", async () => {
    const run = actions({ writeOption: vi.fn(() => Promise.reject(new Error("locked"))) });
    expect(await runShortcut({ kind: "focus", id: "m1" }, run)).toEqual({ applied: 0, skipped: 2 });
    expect(run.reloadSites).toHaveBeenCalledOnce();
  });

  it("ignores a focus mode that was deleted", async () => {
    const run = actions({ focusModes: () => Promise.resolve([]) });
    expect(await runShortcut({ kind: "focus", id: "m1" }, run)).toBeNull();
    expect(run.writeOption).not.toHaveBeenCalled();
  });
});
