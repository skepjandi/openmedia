import { describe, expect, it } from "vitest";
import type { Favorite, FavoriteInput } from "./ipc";
import {
  MAX_FAVORITE_NAME_CHARS,
  QUICK_ACCESS_LIMIT,
  asInput,
  deleteFolder,
  displayHost,
  folderChoices,
  folderNames,
  groupByFolder,
  groupIntoFolder,
  favoriteStartUrl,
  isFavoriteSite,
  quickAccess,
  recipeForFavorite,
  resolveLanding,
  saveFolder,
  toggleSiteFavorite,
} from "./favorites";

describe("quickAccess", () => {
  it("keeps the first favorites in order and leaves the rest out", () => {
    const favorites = Array.from({ length: QUICK_ACCESS_LIMIT + 4 }, (_, index) => index);
    expect(quickAccess(favorites)).toEqual(favorites.slice(0, QUICK_ACCESS_LIMIT));
  });

  it("shows everything when there are few favorites", () => {
    expect(quickAccess(["a", "b"])).toEqual(["a", "b"]);
    expect(quickAccess([])).toEqual([]);
  });
});

describe("displayHost", () => {
  it("drops the www every site adds", () => {
    expect(displayHost("https://www.reddit.com/r/rust")).toBe("reddit.com");
    expect(displayHost("https://m.youtube.com/")).toBe("m.youtube.com");
    expect(displayHost("nonsense")).toBe("nonsense");
  });
});

describe("isFavoriteSite", () => {
  const favorites = [
    { name: "Reddit", url: "https://www.reddit.com/" },
    { name: "YouTube", url: "https://m.youtube.com/" },
  ];

  it("knows a site that is already a favorite", () => {
    expect(isFavoriteSite(favorites, "https://www.reddit.com/r/rust")).toBe(true);
    expect(isFavoriteSite(favorites, "https://old.reddit.com/")).toBe(true);
    expect(isFavoriteSite(favorites, "https://youtube.com/watch?v=1")).toBe(true);
  });

  it("knows a site that is not", () => {
    expect(isFavoriteSite(favorites, "https://example.com/")).toBe(false);
    expect(isFavoriteSite(favorites, "not a url")).toBe(false);
  });
});

describe("toggleSiteFavorite", () => {
  const favorites = [
    { name: "Reddit", url: "https://www.reddit.com/" },
    { name: "YouTube", url: "https://m.youtube.com/" },
  ];

  it("adds the site last and keeps the other favorites in order", () => {
    expect(toggleSiteFavorite(favorites, "https://example.com/page")).toEqual([
      { name: "Reddit", url: "https://www.reddit.com/" },
      { name: "YouTube", url: "https://m.youtube.com/" },
      { name: "example.com", url: "https://example.com/" },
    ]);
  });

  it("keeps a favorite's notify choice when another site is starred or unstarred", () => {
    const quiet = [{ name: "Reddit", url: "https://www.reddit.com/", notify: false }];
    const added = toggleSiteFavorite(quiet, "https://example.com/");
    expect(added[0].notify).toBe(false);
    expect(toggleSiteFavorite(added, "https://example.com/")).toEqual(quiet);
  });

  it("takes the site's favorite away instead of adding a second one", () => {
    expect(toggleSiteFavorite(favorites, "https://old.reddit.com/r/rust")).toEqual([
      { name: "YouTube", url: "https://m.youtube.com/" },
    ]);
  });

  it("does not add the same site twice", () => {
    const once = toggleSiteFavorite(favorites, "https://example.com/");
    expect(toggleSiteFavorite(once, "https://example.com/other")).toEqual([
      { name: "Reddit", url: "https://www.reddit.com/" },
      { name: "YouTube", url: "https://m.youtube.com/" },
    ]);
  });

  it("keeps the name short enough for the library to accept it", () => {
    const added = toggleSiteFavorite([], "https://a-very-long-subdomain.example.com/page");
    expect(added[0].name.length).toBeLessThanOrEqual(MAX_FAVORITE_NAME_CHARS);
    expect(added[0].name).toBe("example.com");
  });

  it("leaves the favorites alone for an address that is not one", () => {
    expect(toggleSiteFavorite(favorites, "not a url")).toEqual([
      { name: "Reddit", url: "https://www.reddit.com/" },
      { name: "YouTube", url: "https://m.youtube.com/" },
    ]);
  });
});

describe("recipeForFavorite", () => {
  const sites = [
    { id: "a", homepage: "https://www.instagram.com/" },
    { id: "b", homepage: null },
    { id: "c", homepage: "https://alice.github.io/" },
  ];

  it("finds the recipe of the same site, whatever the subdomain", () => {
    expect(recipeForFavorite(sites, "https://m.instagram.com/explore")?.id).toBe("a");
  });

  it("finds nothing for a site without a recipe or a recipe without a homepage", () => {
    expect(recipeForFavorite(sites, "https://example.org/")).toBeUndefined();
    expect(recipeForFavorite(sites, "not a url")).toBeUndefined();
    expect(recipeForFavorite(sites, "https://bob.github.io/")).toBeUndefined();
  });
});

describe("landing pages", () => {
  const home = "https://m.youtube.com/";

  it("opens the address unless the favorite has a landing page", () => {
    expect(favoriteStartUrl({ url: home })).toBe(home);
    expect(favoriteStartUrl({ url: home, landing: null })).toBe(home);
    expect(favoriteStartUrl({ url: home, landing: "" })).toBe(home);
    expect(favoriteStartUrl({ url: home, landing: "https://m.youtube.com/feed" })).toBe(
      "https://m.youtube.com/feed",
    );
  });

  it("reads a blank field as none, so clearing it returns the favorite to its address", () => {
    expect(resolveLanding("", home)).toBeNull();
    expect(resolveLanding("   ", home)).toBeNull();
  });

  it("takes a path or an address on the favorite's own site", () => {
    expect(resolveLanding("/feed/subscriptions", home)).toBe(
      "https://m.youtube.com/feed/subscriptions",
    );
    expect(resolveLanding("https://www.youtube.com/feed", home)).toBe(
      "https://www.youtube.com/feed",
    );
  });

  it("refuses another site, another scheme and text that is not an address", () => {
    for (const input of [
      "https://evil.example/",
      "//evil.example/",
      "javascript:alert(1)",
      "ftp://m.youtube.com/",
      "/a b",
      "not a url",
    ]) {
      expect(resolveLanding(input, home), input).toBeUndefined();
    }
  });

  it("keeps a favorite's landing page when the list is rewritten", () => {
    const favorite = { name: "YouTube", url: home, notify: true, landing: "/feed" };
    expect(asInput(favorite)).toEqual(favorite);
    const kept = toggleSiteFavorite([favorite], "https://example.com/");
    expect(kept[0]?.landing).toBe("/feed");
  });
});

describe("groupByFolder", () => {
  const f = (name: string, folder?: string) => ({ name, folder });
  const list = [
    f("A"),
    f("B", "Social"),
    f("C"),
    f("D", " social "),
    f("E", "News"),
    f("F", "Social"),
  ];

  it("keeps loose favorites and puts a folder where its first shown favorite is", () => {
    const entries = groupByFolder(list, [0, 1, 2, 3, 4]);
    expect(
      entries.map((entry) => (entry.kind === "folder" ? entry.name : entry.favorite.name)),
    ).toEqual(["A", "Social", "C", "News"]);
  });

  it("holds every favorite filed in the folder, shown or not, matching names loosely", () => {
    const entry = groupByFolder(list, [0, 1])[1];
    expect(entry.kind === "folder" && entry.members.map((member) => member.index)).toEqual([
      1, 3, 5,
    ]);
  });

  it("does not list a folder none of whose favorites is shown", () => {
    expect(groupByFolder(list, [0, 2]).every((entry) => entry.kind === "favorite")).toBe(true);
  });

  it("lists every favorite and folder when nothing is said to be shown", () => {
    expect(groupByFolder(list)).toHaveLength(4);
  });
});

describe("folderNames", () => {
  it("lists each folder once, in list order", () => {
    expect(
      folderNames([{ folder: "Social" }, {}, { folder: " social" }, { folder: "News" }]),
    ).toEqual(["Social", "News"]);
  });
});

describe("asInput", () => {
  it("keeps the folder", () => {
    expect(asInput({ name: "A", url: "https://a.example/", folder: "Social" }).folder).toBe(
      "Social",
    );
  });
});

describe("folder management", () => {
  const input = (name: string, folder?: string): FavoriteInput => ({
    name,
    url: `https://${name}.example/`,
    folder,
  });

  it("renames a folder and moves its favorites with it", () => {
    const result = saveFolder(
      [input("a", "Work"), input("b")],
      [{ name: "Work", icon: "💼" }],
      "Work",
      " Job ",
      "💼",
    );
    expect(result?.folders).toEqual([{ name: "Job", icon: "💼" }]);
    expect(result?.favorites.map((favorite) => favorite.folder)).toEqual(["Job", undefined]);
  });

  it("refuses a blank name or one another folder has, but allows a case change of its own", () => {
    const folders = [{ name: "Work" }, { name: "Fun" }];
    expect(saveFolder([], folders, "Work", "fun", undefined)).toBeNull();
    expect(saveFolder([], folders, null, "  ", undefined)).toBeNull();
    expect(saveFolder([], folders, "Work", "WORK", undefined)?.folders[0].name).toBe("WORK");
  });

  it("lists a folder that only a favorite names, and an empty one that only exists as a folder", () => {
    expect(folderChoices([input("a", "Old")], [{ name: "Empty", icon: "⭐" }])).toEqual([
      { name: "Empty", icon: "⭐" },
      { name: "Old" },
    ]);
  });

  it("leaves the favorites of a deleted folder loose", () => {
    const result = deleteFolder([input("a", "Work")], [{ name: "Work" }], "work");
    expect(result.folders).toEqual([]);
    expect(result.favorites[0].folder).toBeNull();
  });
});

describe("groupIntoFolder", () => {
  const favorite = (id: string, folder?: string): Favorite => ({
    id,
    name: id,
    url: `https://${id}.test/`,
    notify: true,
    folder,
  });
  const byName = (result: { favorites: FavoriteInput[] } | null) =>
    Object.fromEntries((result?.favorites ?? []).map((f) => [f.name, f.folder ?? null]));

  it("puts two loose favorites in a new folder", () => {
    const result = groupIntoFolder(
      [favorite("a"), favorite("b"), favorite("c")],
      [],
      { kind: "favorite", id: "a" },
      { kind: "favorite", id: "b" },
      "Folder",
    );
    expect(result?.folder).toBe("Folder");
    expect(byName(result)).toEqual({ a: "Folder", b: "Folder", c: null });
  });

  it("does not reuse the name of an existing folder", () => {
    const result = groupIntoFolder(
      [favorite("a"), favorite("b"), favorite("c", "folder")],
      [],
      { kind: "favorite", id: "a" },
      { kind: "favorite", id: "b" },
      "Folder",
    );
    expect(result?.folder).toBe("Folder 2");
  });

  it("files a favorite dropped on a folder, or on a favorite in one, under that folder", () => {
    const favorites = [favorite("a"), favorite("b", "Work"), favorite("c", "Work")];
    const source = { kind: "favorite", id: "a" } as const;
    const onFolder = groupIntoFolder(
      favorites,
      [],
      source,
      { kind: "folder", name: "Work" },
      "Folder",
    );
    const onMember = groupIntoFolder(
      favorites,
      [],
      source,
      { kind: "favorite", id: "b" },
      "Folder",
    );
    expect(byName(onFolder)).toEqual({ a: "Work", b: "Work", c: "Work" });
    expect(byName(onMember)).toEqual(byName(onFolder));
  });

  it("moves a favorite out of its folder onto the folder of the one it is dropped on", () => {
    const favorites = [favorite("a", "Old"), favorite("b", "Work")];
    const result = groupIntoFolder(
      favorites,
      [],
      { kind: "favorite", id: "a" },
      { kind: "favorite", id: "b" },
      "Folder",
    );
    expect(byName(result)).toEqual({ a: "Work", b: "Work" });
  });

  it("changes nothing for a drop on itself or within its own folder", () => {
    const favorites = [favorite("a", "Work"), favorite("b", "work")];
    const a = { kind: "favorite", id: "a" } as const;
    expect(groupIntoFolder(favorites, [], a, a, "Folder")).toBeNull();
    expect(groupIntoFolder(favorites, [], a, { kind: "favorite", id: "b" }, "Folder")).toBeNull();
    expect(
      groupIntoFolder(favorites, [], a, { kind: "folder", name: "WORK" }, "Folder"),
    ).toBeNull();
  });

  it("makes favorites of open pages that are not, at their site with the page as landing", () => {
    const result = groupIntoFolder(
      [favorite("a")],
      [],
      { kind: "page", url: "https://news.test/world/1" },
      { kind: "page", url: "https://mail.test/" },
      "Folder",
    );
    expect(result?.favorites.map((f) => [f.url, f.landing ?? null, f.folder])).toEqual([
      ["https://a.test/", null, undefined],
      ["https://news.test/", "https://news.test/world/1", "Folder"],
      ["https://mail.test/", null, "Folder"],
    ]);
  });

  it("uses the favorite of a page's site, and ignores a page with no site", () => {
    const favorites = [favorite("a"), favorite("b")];
    const result = groupIntoFolder(
      favorites,
      [],
      { kind: "page", url: "https://a.test/inbox" },
      { kind: "favorite", id: "b" },
      "Folder",
    );
    expect(result?.favorites).toHaveLength(2);
    expect(byName(result)).toEqual({ a: "Folder", b: "Folder" });
    expect(
      groupIntoFolder(
        favorites,
        [],
        { kind: "page", url: "about:blank" },
        { kind: "favorite", id: "b" },
        "Folder",
      ),
    ).toBeNull();
  });
});
