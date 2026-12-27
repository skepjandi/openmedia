// @vitest-environment jsdom

import { readFileSync } from "node:fs";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { evaluate, resetDocument } from "../test-support/injectedScript";

const CLEANUP = Symbol.for("openmedia.cleanup");

interface OfficialRule {
  id: string;
  type: string;
  option?: string;
  code?: string;
}

interface OfficialRecipe {
  options: { id: string; default: unknown }[];
  rules: OfficialRule[];
}

function recipe(site: string): OfficialRecipe {
  return JSON.parse(readFileSync(`recipes/official/${site}.json`, "utf8")) as OfficialRecipe;
}

/** The text the page runs for a script rule: the function the compiler wraps around the code. */
function scriptOf(site: string, id: string): string {
  const rule = recipe(site).rules.find((candidate) => candidate.id === id);
  if (!rule?.code) throw new Error(`${site} has no script rule ${id}`);
  return `(function(){"use strict";\n${rule.code}\n})`;
}

type Win = Record<string | symbol, unknown>;

function fakeWindow(options: { frame?: boolean } = {}): Win {
  const win: Win = { addEventListener: vi.fn() };
  win.top = options.frame ? {} : win;
  return win;
}

/** What the page script does before it installs the recipes again: run and empty the cleanups. */
function switchOff(win: Win) {
  const cleanups = (win[CLEANUP] ?? []) as (() => void)[];
  win[CLEANUP] = [];
  cleanups.forEach((cleanup) => cleanup());
}

const network = vi.fn(() => {
  throw new Error("a script rule must not use the network");
});

function loadFixture(path: string) {
  const html = readFileSync(path, "utf8");
  resetDocument(new DOMParser().parseFromString(html, "text/html").body.innerHTML);
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(new Date("2026-12-01T00:00:00Z"));
  network.mockClear();
});

afterEach(() => {
  vi.useRealTimers();
  resetDocument();
});

describe("official script rules: shape", () => {
  it.each(["facebook", "instagram", "linkedin", "twitter", "youtube", "youtube-music"])(
    "%s: every script rule sits behind an option that is off until the reader turns it on",
    (site) => {
      const found = recipe(site);
      const scripts = found.rules.filter((rule) => rule.type === "script");
      expect(scripts.length).toBeGreaterThan(0);
      for (const rule of scripts) {
        const option = found.options.find((candidate) => candidate.id === rule.option);
        expect(option?.default, `${site}/${rule.id}`).toBe(false);
      }
    },
  );
});

describe.each([
  {
    site: "facebook",
    id: "following-feed",
    homes: ["/", "/home.php"],
    other: "/watch/",
    followingSearch: "?filter=all&sk=h_chr",
    target: "/?filter=all&sk=h_chr",
  },
  {
    site: "instagram",
    id: "following-feed",
    homes: ["/"],
    other: "/reels/",
    followingSearch: "?variant=following",
    target: "/?variant=following",
  },
])("official script rule: $site opens its following feed", (feed) => {
  function open(pathname: string, search = "", frame = false) {
    const win = fakeWindow({ frame });
    const location = { pathname, search, replace: vi.fn() };
    const stored = new Map<string, string>();
    const sessionStorage = {
      getItem: (key: string) => stored.get(key) ?? null,
      setItem: (key: string, value: string) => void stored.set(key, value),
    };
    const history = { pushState: vi.fn(), replaceState: vi.fn() };
    const popstate: (() => void)[] = [];
    win.addEventListener = (type: string, listener: () => void) => {
      if (type === "popstate") popstate.push(listener);
    };
    const scope = { window: win, location, sessionStorage, history, fetch: network };
    const original = history.pushState;
    const run = () => evaluate<() => void>(scriptOf(feed.site, feed.id), scope)();
    return { win, location, history, original, popstate, run };
  }

  it("sends the home page to the following feed", () => {
    for (const home of feed.homes) {
      const page = open(home);
      page.run();
      expect(page.location.replace).toHaveBeenCalledExactlyOnceWith(feed.target);
    }
    expect(network).not.toHaveBeenCalled();
  });

  it("leaves the following feed, other pages and frames exactly as the site made them", () => {
    const following = open(feed.homes[0] ?? "/", feed.followingSearch);
    following.run();
    const elsewhere = open(feed.other);
    elsewhere.run();
    const frame = open("/", "", true);
    frame.run();
    for (const page of [following, elsewhere, frame]) {
      expect(page.location.replace).not.toHaveBeenCalled();
    }
    expect(frame.win[Symbol.for("openmedia.following-only")]).toBeUndefined();
  });

  it("follows the page's own navigation: a push to the home page, and the back button", () => {
    const page = open(feed.other);
    page.run();
    page.location.pathname = "/";
    page.history.pushState();
    expect(page.location.replace).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(6000);
    for (const listener of page.popstate) listener();
    expect(page.location.replace).toHaveBeenCalledTimes(2);
  });

  it("gives up after three tries in five seconds, so a site that sends the reader back cannot loop", () => {
    const page = open(feed.homes[0] ?? "/");
    page.run();
    for (let attempt = 0; attempt < 6; attempt++) page.history.replaceState();
    expect(page.location.replace).toHaveBeenCalledTimes(3);
    vi.advanceTimersByTime(5001);
    page.history.replaceState();
    expect(page.location.replace).toHaveBeenCalledTimes(4);
  });

  it("is off again as soon as the option is switched off, and on again when it is switched back", () => {
    const page = open(feed.other);
    page.run();
    switchOff(page.win);
    page.location.pathname = "/";
    page.history.pushState();
    expect(page.location.replace).not.toHaveBeenCalled();
    page.run();
    expect(page.location.replace).toHaveBeenCalledTimes(1);
  });

  it("wraps the history methods once however often the script is installed", () => {
    const page = open(feed.other);
    page.run();
    switchOff(page.win);
    page.run();
    page.history.pushState();
    expect(page.original).toHaveBeenCalledTimes(1);
    expect(page.popstate).toHaveLength(1);
  });
});

describe("official script rule: facebook on its phone site", () => {
  it("leaves m.facebook.com alone, because that site drops the address of the following feed", () => {
    const win = fakeWindow();
    const location = { hostname: "m.facebook.com", pathname: "/", search: "", replace: vi.fn() };
    const history = { pushState: vi.fn(), replaceState: vi.fn() };
    const scope = { window: win, location, history, fetch: network };
    evaluate<() => void>(scriptOf("facebook", "following-feed"), scope)();
    history.replaceState();
    expect(location.replace).not.toHaveBeenCalled();
  });
});

describe("official script rule: twitter selects the Following tab", () => {
  const FIXTURE = "recipes/fixtures/twitter/home-tabs.html";

  function open(pathname: string, options: { frame?: boolean } = {}) {
    loadFixture(FIXTURE);
    const win = fakeWindow(options);
    const location = { pathname };
    const tabs = Array.from(document.querySelectorAll<HTMLElement>('[role="tab"]'));
    const clicked: string[] = [];
    for (const tab of tabs) {
      tab.addEventListener("click", (event) => {
        event.preventDefault();
        clicked.push(tab.textContent?.trim() ?? "");
      });
    }
    const run = () =>
      evaluate<() => void>(scriptOf("twitter", "following-tab"), {
        window: win,
        location,
        fetch: network,
      })();
    return { win, location, tabs, clicked, run };
  }

  it("clicks the Following tab on the Home timeline, once", () => {
    const page = open("/home");
    page.run();
    vi.advanceTimersByTime(2000);
    expect(page.clicked).toEqual(["Following"]);
    expect(network).not.toHaveBeenCalled();
  });

  it("leaves a tab that is already selected alone", () => {
    const page = open("/home");
    page.tabs[0]?.setAttribute("aria-selected", "false");
    page.tabs[1]?.setAttribute("aria-selected", "true");
    page.run();
    vi.advanceTimersByTime(2000);
    expect(page.clicked).toEqual([]);
  });

  it("leaves a label that is not exactly Following alone", () => {
    const page = open("/home");
    if (page.tabs[1]) page.tabs[1].textContent = "Following 3";
    page.run();
    vi.advanceTimersByTime(2000);
    expect(page.clicked).toEqual([]);
  });

  it("leaves pages other than Home alone", () => {
    const page = open("/example");
    page.run();
    vi.advanceTimersByTime(2000);
    expect(page.clicked).toEqual([]);
  });

  it("waits for the tab bar to be built and for the reader to come back to Home", () => {
    const page = open("/i/bookmarks");
    page.run();
    vi.advanceTimersByTime(1000);
    expect(page.clicked).toEqual([]);
    page.location.pathname = "/home";
    vi.advanceTimersByTime(400);
    expect(page.clicked).toEqual(["Following"]);
    page.location.pathname = "/explore";
    vi.advanceTimersByTime(400);
    page.location.pathname = "/home";
    vi.advanceTimersByTime(400);
    expect(page.clicked).toEqual(["Following", "Following"]);
  });

  it("does nothing in a frame", () => {
    const page = open("/home", { frame: true });
    page.run();
    vi.advanceTimersByTime(2000);
    expect(page.clicked).toEqual([]);
  });

  it("stops completely when the option is switched off", () => {
    const page = open("/i/bookmarks");
    page.run();
    switchOff(page.win);
    page.location.pathname = "/home";
    vi.advanceTimersByTime(5000);
    expect(page.clicked).toEqual([]);
    expect(vi.getTimerCount()).toBe(0);
  });
});

describe("official script rule: linkedin hides posts it labels Suggested", () => {
  const FIXTURE = "recipes/fixtures/linkedin/feed-suggested.html";

  function open(options: { frame?: boolean } = {}) {
    loadFixture(FIXTURE);
    const win = fakeWindow(options);
    const run = () =>
      evaluate<() => void>(scriptOf("linkedin", "following-suggested"), {
        window: win,
        fetch: network,
      })();
    const post = (id: string) => document.getElementById(id) as HTMLElement;
    return { win, run, post };
  }

  it("hides the suggested post and keeps the reader's own feed, without removing anything", () => {
    const page = open();
    const before = document.body.textContent;
    page.run();
    expect(page.post("suggested-post").style.display).toBe("none");
    expect(page.post("organic-post").style.display).toBe("");
    expect(document.body.textContent).toBe(before);
    expect(network).not.toHaveBeenCalled();
  });

  it("only acts on a header that starts with the label, not on one that mentions it", () => {
    const page = open();
    const header = page.post("organic-post").querySelector(".update-components-header");
    if (header) header.textContent = "A friend found this suggested for you";
    page.run();
    expect(page.post("organic-post").style.display).toBe("");
  });

  it("hides suggested posts the feed loads later", () => {
    const page = open();
    page.run();
    document
      .querySelector("main")
      ?.insertAdjacentHTML(
        "beforeend",
        '<div class="feed-shared-update-v2" id="late-post"><div class="update-components-header">Suggested</div></div>',
      );
    expect(page.post("late-post").style.display).toBe("");
    vi.advanceTimersByTime(1000);
    expect(page.post("late-post").style.display).toBe("none");
  });

  it("puts every post back and stops looking when the option is switched off", () => {
    const page = open();
    page.run();
    switchOff(page.win);
    expect(page.post("suggested-post").style.display).toBe("");
    document
      .querySelector("main")
      ?.insertAdjacentHTML(
        "beforeend",
        '<div class="feed-shared-update-v2" id="late-post"><div class="update-components-header">Suggested</div></div>',
      );
    vi.advanceTimersByTime(3000);
    expect(page.post("late-post").style.display).toBe("");
    expect(vi.getTimerCount()).toBe(0);
  });

  it("does nothing in a frame", () => {
    const page = open({ frame: true });
    page.run();
    expect(page.post("suggested-post").style.display).toBe("");
    expect(vi.getTimerCount()).toBe(0);
  });
});

describe.each([
  { site: "youtube", fixture: "recipes/fixtures/youtube/desktop-paused-dialog.html" },
  { site: "youtube-music", fixture: "recipes/fixtures/youtube-music/desktop-paused-dialog.html" },
])("official script rule: $site keeps playing past the pause prompt", ({ site, fixture }) => {
  function open(options: { frame?: boolean; withPrompt?: boolean } = {}) {
    loadFixture(fixture);
    const win = fakeWindow(options);
    const player = document.getElementById("movie_player") as HTMLElement & {
      updateLastActiveTime?: () => void;
    };
    const dialog = document.querySelector<HTMLElement>('[role="dialog"]');
    const confirm = document.getElementById("confirm-button");
    if (!dialog || !confirm) throw new Error(`${fixture} has no pause prompt`);
    player.updateLastActiveTime = vi.fn();
    if (options.withPrompt === false) dialog.remove();
    const clicks = vi.fn();
    confirm.addEventListener("click", clicks);
    const run = () =>
      evaluate<() => void>(scriptOf(site, "keep-playing"), {
        window: win,
        fetch: network,
      })();
    return { win, player, dialog, clicks, run };
  }

  it("answers the pause prompt once with the site's own confirm control", () => {
    const page = open();
    page.run();
    vi.advanceTimersByTime(1000);
    expect(page.clicks).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(20000);
    expect(page.clicks).toHaveBeenCalledTimes(1);
    expect(network).not.toHaveBeenCalled();
  });

  it("answers a later prompt that the site shows again in the same dialog", () => {
    const page = open();
    page.run();
    vi.advanceTimersByTime(1000);
    page.dialog.hidden = true;
    vi.advanceTimersByTime(1000);
    page.dialog.hidden = false;
    vi.advanceTimersByTime(1000);
    expect(page.clicks).toHaveBeenCalledTimes(2);
  });

  it("leaves a dialog that is not the pause prompt alone", () => {
    const page = open();
    const text = page.dialog.querySelector("yt-formatted-string");
    if (!text) throw new Error("the fixture's prompt text is missing");
    text.textContent = "Remove from history?";
    page.run();
    vi.advanceTimersByTime(5000);
    expect(page.clicks).not.toHaveBeenCalled();
  });

  it("keeps the player's activity timestamp fresh every five minutes and no more often", () => {
    const page = open({ withPrompt: false });
    page.run();
    expect(page.player.updateLastActiveTime).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(5 * 60 * 1000 - 1000);
    expect(page.player.updateLastActiveTime).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(1000);
    expect(page.player.updateLastActiveTime).toHaveBeenCalledTimes(2);
    expect(page.clicks).not.toHaveBeenCalled();
  });

  it("does nothing in a frame", () => {
    const page = open({ frame: true });
    page.run();
    vi.advanceTimersByTime(6 * 60 * 1000);
    expect(page.clicks).not.toHaveBeenCalled();
    expect(page.player.updateLastActiveTime).not.toHaveBeenCalled();
    expect(vi.getTimerCount()).toBe(0);
  });

  it("stops completely when the option is switched off", () => {
    const page = open();
    page.dialog.hidden = true;
    page.run();
    switchOff(page.win);
    expect(vi.getTimerCount()).toBe(0);
    page.dialog.hidden = false;
    vi.advanceTimersByTime(6 * 60 * 1000);
    expect(page.clicks).not.toHaveBeenCalled();
    expect(page.player.updateLastActiveTime).toHaveBeenCalledTimes(1);
  });
});
