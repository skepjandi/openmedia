import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import { selectQuickFavorites, useApp } from "./store";
import type { AppState, Favorite } from "../shared/ipc";
import { useEntitlementStore } from "../features/paywall/store";
import { newSession } from "../features/web/sessions";

const favorite = (name: string, url: string): Favorite => ({ id: name, name, url, notify: true });
const normal = [favorite("Reddit", "https://www.reddit.com/")];
const secret = [favorite("Secret", "https://secret.example/")];

const appState = {
  theme: "system",
  locale: "en",
  favorites: normal,
  history: [],
} as unknown as AppState;

const calls = (name: string) => invoke.mock.calls.filter((call) => call[0] === name);

beforeEach(() => {
  invoke.mockReset();
  useApp.setState({
    state: appState,
    sessions: [],
    activeId: null,
    incognito: { active: false, favorites: [], folders: [], busy: false },
    incognitoSites: [],
    closedTabs: [],
    error: null,
  });
  useEntitlementStore.setState({ status: "pro", configured: true, snapshot: null });
});

const names = (favorites: readonly Favorite[]) => favorites.map((entry) => entry.name);

describe("incognito mode", () => {
  it("shows the normal favorites until a biometric check passes", async () => {
    invoke.mockResolvedValue(null);
    await useApp.getState().enterIncognito();
    expect(invoke).toHaveBeenCalledWith("enter_incognito", { reason: expect.any(String) });
    expect(useApp.getState().incognito).toEqual({
      active: false,
      favorites: [],
      folders: [],
      busy: false,
    });
    expect(names(selectQuickFavorites(useApp.getState()))).toEqual(["Reddit"]);
  });

  it("swaps the quick-access set when entered, and drops it again on leaving", async () => {
    invoke.mockImplementation(async (name: string) => (name === "enter_incognito" ? secret : null));
    await useApp.getState().enterIncognito();
    expect(useApp.getState().incognito.active).toBe(true);
    expect(names(selectQuickFavorites(useApp.getState()))).toEqual(["Secret"]);

    await useApp.getState().exitIncognito();
    expect(calls("exit_incognito")).toHaveLength(1);
    expect(useApp.getState().incognito).toEqual({
      active: false,
      favorites: [],
      folders: [],
      busy: false,
    });
    expect(names(selectQuickFavorites(useApp.getState()))).toEqual(["Reddit"]);
  });

  it("covers the open page with a blank one when the mode changes either way", async () => {
    invoke.mockImplementation(async (name: string) => (name === "enter_incognito" ? secret : null));
    useApp.setState({ blankTab: false });
    await useApp.getState().enterIncognito();
    expect(useApp.getState().blankTab).toBe(true);

    useApp.setState({ blankTab: false });
    await useApp.getState().exitIncognito();
    expect(useApp.getState().blankTab).toBe(true);
  });

  it("forgets the recently closed sites when the mode changes, both ways", async () => {
    invoke.mockImplementation(async (name: string) => (name === "enter_incognito" ? secret : null));
    useApp.setState({
      sessions: [
        newSession("n", "typed", "https://normal.example/", 1),
        newSession("m", "typed", "https://more.example/", 1),
      ],
      activeId: "m",
    });
    useApp.getState().closeSession("n");
    expect(useApp.getState().closedTabs).toHaveLength(1);
    await useApp.getState().enterIncognito();
    expect(useApp.getState().closedTabs).toEqual([]);

    useApp.setState({
      sessions: [
        newSession("i", "typed", "https://secret.example/", 1),
        newSession("m", "typed", "https://more.example/", 1),
      ],
      activeId: "m",
    });
    useApp.getState().closeSession("i");
    expect(useApp.getState().closedTabs.map((tab) => tab.url)).toEqual(["https://secret.example/"]);
    await useApp.getState().exitIncognito();
    expect(useApp.getState().closedTabs).toEqual([]);
  });

  it("closes the pages opened in incognito when it ends, and keeps the others", async () => {
    invoke.mockImplementation(async (name: string) => (name === "enter_incognito" ? secret : null));
    const normal = newSession("n", "typed", "https://normal.example/", Date.now());
    useApp.setState({ sessions: [normal], activeId: "n" });
    await useApp.getState().enterIncognito();
    useApp.setState({
      sessions: [normal, newSession("i", "typed", "https://secret.example/", Date.now())],
      activeId: "i",
    });
    await useApp.getState().exitIncognito();

    expect(useApp.getState().sessions.map((session) => session.id)).toEqual(["n"]);
    expect(useApp.getState().activeId).toBeNull();
    expect(useApp.getState().closedTabs).toEqual([]);
    expect(calls("plugin:siteview|close")).toEqual([
      ["plugin:siteview|close", { request: { session: "i" } }],
    ]);
  });

  it("leaves incognito only once its pages are closed, so none is recorded afterwards", async () => {
    let closed!: () => void;
    invoke.mockImplementation((name: string) => {
      if (name === "enter_incognito") return Promise.resolve(secret);
      if (name === "plugin:siteview|close") return new Promise<void>((done) => (closed = done));
      return Promise.resolve(null);
    });
    await useApp.getState().enterIncognito();
    useApp.setState({
      sessions: [newSession("i", "typed", "https://secret.example/", Date.now())],
      activeId: "i",
    });
    const leaving = useApp.getState().exitIncognito();
    await Promise.resolve();
    expect(useApp.getState().activeId).toBeNull();
    expect(calls("exit_incognito")).toEqual([]);
    closed();
    await leaving;
    expect(calls("exit_incognito")).toHaveLength(1);
    expect(useApp.getState().incognito.active).toBe(false);
  });

  it("drops an open assistant turn when the mode changes, so it cannot be seen in the other mode", async () => {
    invoke.mockImplementation(async (name: string) => (name === "enter_incognito" ? secret : null));
    await useApp.getState().enterIncognito();
    useApp.setState({
      assistant: { status: "idle", draft: "hide the stories from my private feed" },
    });

    await useApp.getState().exitIncognito();

    expect(useApp.getState().assistant).toEqual({ status: "idle", draft: "" });
  });

  it("stays in the normal set and reports the error when the check cannot run", async () => {
    invoke.mockRejectedValue("this device cannot check who is holding it");
    await useApp.getState().enterIncognito();
    expect(useApp.getState().incognito.active).toBe(false);
    expect(useApp.getState().incognito.busy).toBe(false);
    expect(useApp.getState().error).toBeTruthy();
  });

  it("ignores a second press while the check is open", async () => {
    invoke.mockImplementation(async () => secret);
    await Promise.all([useApp.getState().enterIncognito(), useApp.getState().enterIncognito()]);
    expect(calls("enter_incognito")).toHaveLength(1);
    expect(useApp.getState().incognito.active).toBe(true);
  });

  it("keeps the incognito favorites while it is on, but forgets an unlocked section's copy otherwise", () => {
    useApp.setState({ incognito: { active: false, favorites: secret, folders: [], busy: false } });
    useApp.getState().forgetIncognitoFavorites();
    expect(useApp.getState().incognito.favorites).toEqual([]);

    useApp.setState({ incognito: { active: true, favorites: secret, folders: [], busy: false } });
    useApp.getState().forgetIncognitoFavorites();
    expect(useApp.getState().incognito.favorites).toEqual(secret);
  });

  it("saves recipe switches to the incognito set, not the normal one", async () => {
    invoke.mockResolvedValue(undefined);
    useApp.setState({
      incognitoSites: [
        {
          recipeId: "youtube.default",
          name: "YouTube",
          homepage: null,
          hub: null,
          origin: "user",
          author: null,
          favorite: false,
          recipeVersion: "1.0.0",
          health: [],
          repairedRules: [],
          options: [
            {
              id: "shorts",
              label: "Shorts",
              description: "",
              group: "content",
              choices: [],
              value: false,
              default: false,
            },
          ],
          bottomMargin: null,
          muteTargets: [],
          blockLists: [],
        },
      ],
    });
    await useApp.getState().setIncognitoSiteOption("youtube.default", "shorts", true);
    expect(invoke).toHaveBeenCalledWith("set_site_option", {
      recipeId: "youtube.default",
      optionId: "shorts",
      value: true,
      incognito: true,
    });
    expect(useApp.getState().incognitoSites[0].options[0].value).toBe(true);
  });
});
