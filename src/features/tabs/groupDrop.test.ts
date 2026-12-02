import { describe, expect, it } from "vitest";
import type { Favorite } from "../../shared/ipc";
import { newSession } from "../web/sessions";
import { favoriteDropKey, folderDropKey, tabDropKey, targetOfDropKey } from "./groupDrop";

const favorite = (id: string, folder?: string): Favorite => ({
  id,
  name: id,
  url: `https://${id}.test/`,
  notify: true,
  folder,
});

describe("targetOfDropKey", () => {
  const favorites = [favorite("a"), favorite("b", " Work ")];
  const sessions = [
    newSession("s1", "typed", "https://one.test/", 0),
    { ...newSession("s2", "typed", "https://two.test/", 0), url: "https://two.test/page" },
  ];

  it("names a favorite by its id, even when the id holds a colon", () => {
    expect(targetOfDropKey(favoriteDropKey("a:b"), favorites, sessions)).toEqual({
      kind: "favorite",
      id: "a:b",
    });
  });

  it("gives a folder its name as written, whatever case the key has", () => {
    expect(targetOfDropKey(folderDropKey("WORK"), favorites, sessions)).toEqual({
      kind: "folder",
      name: "Work",
    });
  });

  it("gives an open tab the page it shows now, else the one it opened at", () => {
    expect(targetOfDropKey(tabDropKey("s1"), favorites, sessions)).toEqual({
      kind: "page",
      url: "https://one.test/",
    });
    expect(targetOfDropKey(tabDropKey("s2"), favorites, sessions)).toEqual({
      kind: "page",
      url: "https://two.test/page",
    });
  });

  it("gives nothing for a folder or tab that is gone, or a key it does not know", () => {
    expect(targetOfDropKey(folderDropKey("Gone"), favorites, sessions)).toBeNull();
    expect(targetOfDropKey(tabDropKey("s9"), favorites, sessions)).toBeNull();
    expect(targetOfDropKey("other:x", favorites, sessions)).toBeNull();
  });
});
