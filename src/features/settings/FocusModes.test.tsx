// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type * as Ipc from "../../shared/ipc";
import type { FocusMode, SiteOption, SiteSettings } from "../../shared/ipc";

const ipc = vi.hoisted(() => ({
  getFocusModes: vi.fn(),
  saveFocusMode: vi.fn(),
  removeFocusMode: vi.fn(),
  setSiteOption: vi.fn(),
}));
const confirmDelete = vi.hoisted(() => vi.fn());

vi.mock("../../shared/ipc", async (original) => ({
  ...(await original<typeof Ipc>()),
  library: ipc,
}));
vi.mock("../confirm/confirmAction", () => ({ confirmDelete }));
vi.mock("../stats/lock", () => ({
  refusesRelaxing: () => false,
  useUsageLock: () => ({ phase: "off" }),
  usageLock: { load: () => Promise.resolve() },
}));
vi.mock("../shortcuts/handle", () => ({ syncShortcuts: () => Promise.resolve() }));

import { useApp } from "../../app/store";
import { FocusModes } from "./FocusModes";

const toggle = (id: string, label: string, value: boolean): SiteOption => ({
  id,
  label,
  description: "",
  group: "content",
  choices: [],
  value,
  default: false,
});
const site = (recipeId: string, name: string, options: SiteOption[]): SiteSettings => ({
  recipeId,
  name,
  homepage: null,
  favorite: false,
  options,
  muteTargets: [],
  blockLists: [],
  bottomMargin: null,
  origin: "imported",
  author: null,
  hub: null,
  recipeVersion: "1.0.0",
  health: [],
  repairedRules: [],
});
const sites = [
  site("photos", "Photos", [
    toggle("reels", "Hide reels", true),
    {
      ...toggle("thumbs", "Thumbnails", false),
      choices: [
        { id: "show", label: "Show" },
        { id: "blur", label: "Blur" },
      ],
      value: "show",
      default: "show",
    },
  ]),
  site("videos", "Videos", [toggle("shorts", "Hide shorts", false)]),
  site("hub", "Hub", []),
];

let host: HTMLDivElement;
let root: Root;

const buttons = () => [...host.querySelectorAll<HTMLButtonElement>("button")];
const button = (name: string) =>
  buttons().find(
    (entry) => (entry.getAttribute("aria-label") ?? entry.textContent)?.trim() === name,
  );
const box = (name: string) =>
  host.querySelector<HTMLInputElement>(`input[type="checkbox"][aria-label="${name}"]`);
const press = (target: HTMLElement | null | undefined) =>
  act(async () => {
    if (!target) throw new Error("nothing to press");
    target.click();
  });
const typeName = (text: string) =>
  act(async () => {
    const input = host.querySelector<HTMLInputElement>("input:not([type=checkbox])");
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(input, text);
    input?.dispatchEvent(new Event("input", { bubbles: true }));
  });
const render = async (modes: FocusMode[] = []) => {
  ipc.getFocusModes.mockResolvedValue(modes);
  await act(async () => root.render(<FocusModes sites={sites} />));
};

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  vi.clearAllMocks();
  ipc.saveFocusMode.mockResolvedValue([]);
  ipc.setSiteOption.mockResolvedValue(null);
  useApp.setState({ loadSites: () => Promise.resolve() });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
});

describe("focus mode editor", () => {
  it("lists sites, and a site's options in plain words only once it is opened", async () => {
    await render();
    expect(host.textContent).not.toContain("Photos");

    await press(button("New focus mode"));
    expect(host.textContent).toContain("Photos2/2");
    expect(host.textContent).not.toContain("Hub");
    expect(host.textContent).not.toContain("Hide reels");

    await press(button("Photos options"));
    expect(host.textContent).toContain("Hide reelsOn");
    expect(host.textContent).toContain("ThumbnailsShow");
    expect(host.textContent).not.toMatch(/true|false/);
  });

  it("saves only what is ticked, by whole site and by single option", async () => {
    await render();
    await press(button("New focus mode"));
    await typeName("Reading");
    await press(box("Videos"));
    await press(button("Photos options"));
    await press(
      [...host.querySelectorAll("label")]
        .find((label) => label.textContent?.startsWith("Thumbnails"))
        ?.querySelector("input"),
    );
    expect(box("Photos")?.indeterminate).toBe(true);

    await press(button("Save"));
    expect(ipc.saveFocusMode).toHaveBeenCalledWith(null, "Reading", { photos: { reels: true } });
  });

  it("completes a partly ticked site before it clears it, and cannot save an empty mode", async () => {
    await render();
    await press(button("New focus mode"));
    await typeName("Reading");
    await press(button("Photos options"));
    await press(host.querySelector("label input[type=checkbox]") as HTMLElement);
    await press(box("Photos"));
    expect(box("Photos")?.checked).toBe(true);
    await press(box("Photos"));
    await press(box("Videos"));
    expect(button("Save")?.disabled).toBe(true);
  });

  it("applies a saved mode from its row", async () => {
    await render([{ id: "m1", name: "Quiet", options: { videos: { shorts: true } } }]);
    await press(button("Apply mode: Quiet"));
    expect(ipc.setSiteOption).toHaveBeenCalledExactlyOnceWith("videos", "shorts", true, false);
    expect(host.querySelector('[role="status"]')?.textContent).toContain("1 applied");
  });

  it("asks before putting every recipe back to its defaults", async () => {
    await render();
    confirmDelete.mockResolvedValue(false);
    await press(button("Restore recipe defaults"));
    expect(ipc.setSiteOption).not.toHaveBeenCalled();

    confirmDelete.mockResolvedValue(true);
    await press(button("Restore recipe defaults"));
    expect(ipc.setSiteOption).toHaveBeenCalledExactlyOnceWith("photos", "reels", false, false);
  });

  it("renames a mode without touching its values, dropping what no recipe offers any more", async () => {
    await render([
      {
        id: "m1",
        name: "Quiet",
        options: { photos: { reels: false, thumbs: "gone" }, removed: { feed: true } },
      },
    ]);
    await press(button("Edit: Quiet"));
    await press(button("Photos options"));
    expect(host.textContent).toContain("Hide reelsOff");
    await typeName("Calm");
    await press(button("Save"));
    expect(ipc.saveFocusMode).toHaveBeenCalledWith("m1", "Calm", { photos: { reels: false } });
  });

  it("previews what the editor holds, not what was saved", async () => {
    await render([{ id: "m1", name: "Quiet", options: { videos: { shorts: true } } }]);
    await press(button("Edit: Quiet"));
    expect(host.textContent).toContain("Videos · Hide shorts: Off → On");
    await press(box("Videos"));
    expect(host.textContent).not.toContain("Off → On");
  });

  it("asks before deleting a mode", async () => {
    await render([{ id: "m1", name: "Quiet", options: { videos: { shorts: true } } }]);
    ipc.removeFocusMode.mockResolvedValue([]);
    await press(button("Edit: Quiet"));
    confirmDelete.mockResolvedValue(false);
    await press(button("Delete"));
    expect(ipc.removeFocusMode).not.toHaveBeenCalled();
    confirmDelete.mockResolvedValue(true);
    await press(button("Delete"));
    expect(ipc.removeFocusMode).toHaveBeenCalledExactlyOnceWith("m1");
  });
});
