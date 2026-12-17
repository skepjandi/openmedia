import { describe, expect, it } from "vitest";
import type { Favorite, FavoriteInput } from "./ipc";
import {
  addPageAsFavorite,
  MAX_FAVORITE_NAME_CHARS,
  QUICK_ACCESS_LIMIT,
  asInput,
  deleteFolder,
  displayHost,
  folderChoices,
  folderNames,
  groupByFolder,
  fileInFolder,
  newFolderName,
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

  it("keeps the lock", () => {
    expect(asInput({ name: "A", url: "https://a.example/", lock: true }).lock).toBe(true);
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

describe("fileInFolder", () => {
  const favorite = (id: string, folder?: string): Favorite => ({
    id,
    name: id,
    url: `https://${id}.test/`,
    notify: true,
    folder,
  });
  const folderOf = (result: FavoriteInput[] | null) =>
    Object.fromEntries((result ?? []).map((f) => [f.name, f.folder ?? null]));

  it("files a favorite in a folder and leaves the others alone", () => {
    const result = fileInFolder(
      [favorite("a"), favorite("b", "Work")],
      { kind: "favorite", id: "a" },
      "Work",
    );
    expect(folderOf(result)).toEqual({ a: "Work", b: "Work" });
  });

  it("takes a favorite out of its folder with a blank name", () => {
    const favorites = [favorite("a", "Work")];
    expect(folderOf(fileInFolder(favorites, { kind: "favorite", id: "a" }, null))).toEqual({
      a: null,
    });
    expect(folderOf(fileInFolder(favorites, { kind: "favorite", id: "a" }, "  "))).toEqual({
      a: null,
    });
  });

  it("changes nothing when the favorite is already there, whatever the case", () => {
    const favorites = [favorite("a", "Work")];
    expect(fileInFolder(favorites, { kind: "favorite", id: "a" }, " WORK ")).toBeNull();
    expect(fileInFolder([favorite("a")], { kind: "favorite", id: "a" }, null)).toBeNull();
    expect(fileInFolder(favorites, { kind: "favorite", id: "gone" }, "Work")).toBeNull();
  });

  it("makes a favorite of an open page that is not one, at its site with the page as landing", () => {
    const result = fileInFolder(
      [favorite("a")],
      { kind: "page", url: "https://news.test/w/1" },
      "N",
    );
    expect(result?.map((f) => [f.url, f.landing ?? null, f.folder ?? null])).toEqual([
      ["https://a.test/", null, null],
      ["https://news.test/", "https://news.test/w/1", "N"],
    ]);
  });

  it("uses the favorite of a page's site, and ignores a page with no site", () => {
    const result = fileInFolder(
      [favorite("a")],
      { kind: "page", url: "https://a.test/inbox" },
      "N",
    );
    expect(result).toHaveLength(1);
    expect(folderOf(result)).toEqual({ a: "N" });
    expect(fileInFolder([favorite("a")], { kind: "page", url: "about:blank" }, "N")).toBeNull();
  });
});

describe("newFolderName", () => {
  it("takes the base name, then the first number no folder has", () => {
    expect(newFolderName([], [], "Folder")).toBe("Folder");
    expect(newFolderName([{ folder: "folder" }], [{ name: "Folder 2" }], "Folder")).toBe(
      "Folder 3",
    );
  });
});

describe("addPageAsFavorite", () => {
  const favorites = [{ name: "Reddit", url: "https://www.reddit.com/" }];

  it("adds the page's site last, landing on the exact page", () => {
    expect(addPageAsFavorite(favorites, "https://news.example/story/42?x=1")).toEqual([
      { name: "Reddit", url: "https://www.reddit.com/" },
      {
        name: "news.example",
        url: "https://news.example/",
        landing: "https://news.example/story/42?x=1",
      },
    ]);
  });

  it("gives a site's root page no landing page", () => {
    expect(addPageAsFavorite([], "https://news.example/")?.[0].landing).toBeNull();
  });

  it("refuses a site that already is a favorite, and an address that is not a page", () => {
    expect(addPageAsFavorite(favorites, "https://old.reddit.com/r/rust")).toBeNull();
    expect(addPageAsFavorite(favorites, "not a url")).toBeNull();
  });
});
