// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));

import { useApp } from "../../app/store";
import { useFeedback } from "../feedback/feedbackStore";
import { LibraryScreen } from "./LibraryScreen";

const recipe = (id: string, change: Record<string, unknown> = {}) => ({
  id,
  name: `name-${id}`,
  version: "1.1.0",
  author: "OpenMedia",
  summary: "",
  hosts: [],
  tags: ["official", "desktop", "mobile"],
  homepage: null,
  popularRank: null,
  isNew: false,
  installedVersion: null,
  updateAvailable: false,
  ...change,
});

const preview = { id: "", name: "", version: "1", sites: [], options: [], rules: [] };

let answers: Record<string, unknown>;
let host: HTMLDivElement;
let root: Root;

const buttons = () => Array.from(host.querySelectorAll("button"));
const click = (text: string) =>
  act(async () => {
    const button =
      buttons().find((entry) => entry.textContent === text) ??
      buttons().find((entry) => entry.textContent?.includes(text));
    if (!button) throw new Error(`no button ${text}`);
    button.click();
  });
const counted = () =>
  invoke.mock.calls.filter(([name]) => name === "feedback_count_download").map(([, args]) => args);

async function open(items: unknown[], incognito = false) {
  answers.library_list = { items };
  useApp.setState((state) => ({
    sheet: "library",
    incognito: { ...state.incognito, active: incognito },
  }));
  await act(async () => root.render(createElement(LibraryScreen)));
}

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  Element.prototype.scrollTo = () => undefined;
  answers = {
    library_preview: preview,
    feedback_totals: [],
    feedback_mine: null,
    share_status_available: true,
    get_sites: [],
  };
  invoke.mockImplementation(async (command: string) => answers[command] ?? null);
  useFeedback.setState({ totals: {}, mine: null });
  useApp.setState({
    loadSites: async () => undefined,
    setSiteFavorite: async () => undefined,
    unlockIncognito: async () => true,
    loadIncognitoFavorites: async () => undefined,
    forgetIncognitoFavorites: () => undefined,
  } as never);
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
  vi.clearAllMocks();
});

describe("counting downloads", () => {
  it("counts a first add once", async () => {
    await open([recipe("fresh")]);
    await click("name-fresh");
    await click("library.add");
    expect(counted()).toEqual([{ kind: "recipe", id: "fresh" }]);
  });

  it("does not count an update", async () => {
    await open([recipe("old", { installedVersion: "1.0.0", updateAvailable: true })]);
    await click("name-old");
    await click("library.update");
    expect(invoke.mock.calls.some(([name]) => name === "library_install")).toBe(true);
    expect(counted()).toEqual([]);
  });

  it("sends nothing about a recipe added for Incognito, from inside or outside it", async () => {
    await open([recipe("private")]);
    await click("name-private");
    await click("library.addIncognito");
    await open([recipe("private")], true);
    await click("name-private");
    await click("library.add");
    expect(invoke.mock.calls.filter(([name]) => name === "library_install")).toHaveLength(2);
    expect(counted()).toEqual([]);
  });
});

describe("what people made of the recipes", () => {
  it("shows the counts in the row and shelves by them", async () => {
    answers.feedback_totals = [
      { kind: "recipe", id: "loved", downloads: 50, likes: 20, dislikes: 0, reviews: 0 },
    ];
    await open([recipe("pick", { popularRank: 0 }), recipe("loved")]);
    const shelf = (name: string) =>
      host.querySelector(`section[aria-label="library.tag.${name}"]`)?.textContent ?? "";
    expect(shelf("popular").indexOf("name-loved")).toBeLessThan(
      shelf("popular").indexOf("name-pick"),
    );
    expect(shelf("topRated")).toContain("name-loved");
    expect(shelf("topRated")).not.toContain("name-pick");
    expect(host.textContent).toContain("100% (20)");
  });

  it("lists the recipes all the same when the counts cannot be read", async () => {
    invoke.mockImplementation(async (command: string) => {
      if (command.startsWith("feedback_")) throw "feedback-offline";
      return answers[command] ?? null;
    });
    await open([recipe("pick", { popularRank: 0 }), recipe("plain")]);
    expect(host.textContent).toContain("name-plain");
    expect(host.querySelector('section[aria-label="library.tag.popular"]')).not.toBeNull();
    expect(host.querySelector('section[aria-label="library.tag.topRated"]')).toBeNull();
  });
});

describe("an add the free plan refuses", () => {
  it("opens the paywall over the recipe, shows no code, and returns to the recipe", async () => {
    await open([recipe("fourth")]);
    await click("name-fourth");
    invoke.mockImplementation(async (command: string) => {
      if (command === "library_install") throw "pro-required";
      return answers[command] ?? null;
    });
    await click("library.add");
    expect(useApp.getState().sheet).toBe("paywall");
    expect(host.textContent).not.toContain("pro-required");
    await act(async () => useApp.getState().closeSheet());
    expect(useApp.getState().sheet).toBe("library");
    expect(buttons().some((entry) => entry.textContent === "library.add")).toBe(true);
  });
});
