import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import { useApp } from "./store";
import { applyState, newSession } from "../features/web/sessions";
import type { AppState, Bookmarks } from "../shared/ipc";

const calls = (name: string) => invoke.mock.calls.filter((call) => call[0] === name);

const page = applyState(newSession("p", "typed", "https://news.example/", 1), {
  session: "p",
  scope: "news.example",
  url: "https://news.example/story/42",
  title: " A story ",
  loading: false,
  progress: 0,
  canGoBack: true,
  canGoForward: false,
  playing: false,
  painted: true,
});

const withBookmarks = (bookmarks: Bookmarks) =>
  ({ theme: "system", favorites: [], history: [], bookmarks }) as unknown as AppState;

const EMPTY: Bookmarks = { items: [], folders: [] };
const SAVED: Bookmarks = {
  items: [{ url: "https://saved.example/a", title: "Saved", folder: "Work" }],
  folders: ["Work"],
};

beforeEach(() => {
  invoke.mockReset();
  invoke.mockResolvedValue({});
  useApp.setState({
    state: withBookmarks(EMPTY),
    sessions: [page],
    activeId: "p",
    action: null,
    incognito: { active: false, favorites: [], folders: [], busy: false },
    error: null,
  });
});

describe("the bookmarks", () => {
  it("saves the page the user is on, where it is now, and shows what Rust returns", async () => {
    invoke.mockImplementation(async (name: string) =>
      name === "set_bookmark"
        ? { items: [{ url: "https://news.example/story/42", title: "A story" }], folders: [] }
        : {},
    );
    await useApp.getState().saveBookmark();
    expect(calls("set_bookmark")).toEqual([
      ["set_bookmark", { url: "https://news.example/story/42", title: "A story" }],
    ]);
    expect(useApp.getState().state?.bookmarks.items[0]?.url).toBe("https://news.example/story/42");
  });

  it("can save into a folder", async () => {
    await useApp.getState().saveBookmark("Work");
    expect(calls("set_bookmark")[0]?.[1]).toMatchObject({ folder: "Work" });
  });

  it("saves nothing while incognito", async () => {
    useApp.setState({ incognito: { active: true, favorites: [], folders: [], busy: false } });
    await useApp.getState().saveBookmark();
    expect(calls("set_bookmark")).toEqual([]);
  });

  it("saves nothing when no page is showing", async () => {
    useApp.setState({ sessions: [], activeId: null });
    await useApp.getState().saveBookmark();
    expect(calls("set_bookmark")).toEqual([]);
  });

  it("switches to a bookmarked page when it is open", () => {
    useApp.setState({
      sessions: [page, newSession("other", "typed", "https://other.example/", 2)],
      activeId: "other",
    });
    useApp.getState().openBookmark("https://news.example/story/42");
    expect(useApp.getState().activeId).toBe("p");
    expect(useApp.getState().action).toMatchObject({ type: "activate", id: "p" });
  });

  it("opens a bookmarked page in a new session otherwise", () => {
    useApp.getState().openBookmark("https://saved.example/a");
    expect(useApp.getState().action).toMatchObject({
      type: "open",
      url: "https://saved.example/a",
      previousId: "p",
    });
  });

  it("removes one bookmark by address and shows what remains", async () => {
    useApp.setState({ state: withBookmarks(SAVED) });
    invoke.mockResolvedValueOnce({ items: [], folders: ["Work"] });
    await useApp.getState().removeBookmark("https://saved.example/a");
    expect(calls("remove_bookmark")).toEqual([
      ["remove_bookmark", { url: "https://saved.example/a" }],
    ]);
    expect(useApp.getState().state?.bookmarks).toEqual({ items: [], folders: ["Work"] });
  });

  it("keeps what it shows and reports the error when Rust refuses a change", async () => {
    useApp.setState({ state: withBookmarks(SAVED) });
    invoke.mockRejectedValueOnce("no such bookmark folder");
    await expect(useApp.getState().renameBookmarkFolder("Nowhere", "X")).resolves.toBe(false);
    expect(useApp.getState().state?.bookmarks).toEqual(SAVED);
    expect(useApp.getState().error).not.toBeNull();
  });

  it("moves a bookmark into a folder and out again", async () => {
    await useApp.getState().moveBookmark("https://saved.example/a", "Work");
    await useApp.getState().moveBookmark("https://saved.example/a");
    expect(calls("move_bookmark")).toEqual([
      ["move_bookmark", { url: "https://saved.example/a", folder: "Work" }],
      ["move_bookmark", { url: "https://saved.example/a", folder: undefined }],
    ]);
  });

  it("creates, renames and deletes folders through Rust", async () => {
    invoke.mockResolvedValue({ items: [], folders: ["Work"] });
    await expect(useApp.getState().addBookmarkFolder("Work")).resolves.toBe(true);
    await expect(useApp.getState().renameBookmarkFolder("Work", "Office")).resolves.toBe(true);
    await useApp.getState().removeBookmarkFolder("Office");
    expect(calls("add_bookmark_folder")).toEqual([["add_bookmark_folder", { name: "Work" }]]);
    expect(calls("rename_bookmark_folder")).toEqual([
      ["rename_bookmark_folder", { from: "Work", to: "Office" }],
    ]);
    expect(calls("remove_bookmark_folder")).toEqual([
      ["remove_bookmark_folder", { name: "Office" }],
    ]);
  });
});

describe("making a bookmark a favorite", () => {
  const url = "https://saved.example/a?x=1";
  const filed = { items: [{ url, title: "Saved" }], folders: [] } satisfies Bookmarks;

  const answer = (favoritesResult: () => unknown) =>
    invoke.mockImplementation(async (name: string) => {
      if (name === "set_favorites") return favoritesResult();
      if (name === "remove_bookmark") return EMPTY;
      return [];
    });

  beforeEach(() => useApp.setState({ state: withBookmarks(filed) }));

  it("adds the site as a favorite landing on the page, then drops the bookmark", async () => {
    answer(() => [{ id: "f", name: "saved.example", url: "https://saved.example/", notify: true }]);
    await useApp.getState().bookmarkToFavorite(url);
    expect(calls("set_favorites")[0]?.[1]).toEqual({
      favorites: [{ name: "saved.example", url: "https://saved.example/", landing: url }],
      reason: expect.any(String),
    });
    expect(calls("remove_bookmark")).toEqual([["remove_bookmark", { url }]]);
    expect(useApp.getState().state?.bookmarks).toEqual(EMPTY);
  });

  it("keeps the bookmark when Rust refuses the favorite", async () => {
    answer(() => {
      throw "a favorite needs a name of 1-20 characters";
    });
    await useApp.getState().bookmarkToFavorite(url);
    expect(calls("remove_bookmark")).toEqual([]);
    expect(useApp.getState().state?.bookmarks).toEqual(filed);
  });

  it("does nothing when the site already is a favorite", async () => {
    useApp.setState({
      state: {
        ...withBookmarks(filed),
        favorites: [{ id: "f", name: "saved", url: "https://www.saved.example/", notify: true }],
      } as unknown as AppState,
    });
    await useApp.getState().bookmarkToFavorite(url);
    expect(calls("set_favorites")).toEqual([]);
    expect(calls("remove_bookmark")).toEqual([]);
  });
});
