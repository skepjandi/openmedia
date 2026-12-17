import { describe, expect, it } from "vitest";
import type { BlockListSettings } from "../../shared/ipc";
import { allowedWithout, blockedWithout } from "./blockLists";

const ann = { key: "/@ann", label: "Ann" };
const bob = { key: "/@bob", label: "Bob" };
const cat = { key: "/@cat", label: "Cat" };
const channels: BlockListSettings = {
  id: "channels",
  label: "Channels",
  blocked: [ann, bob],
  allowed: [cat],
};

describe("blockedWithout", () => {
  it("drops the one account with that key and keeps the rest in order", () => {
    expect(blockedWithout(channels, ann.key)).toEqual([bob]);
  });

  it("leaves the list unchanged when no account has that key", () => {
    expect(blockedWithout(channels, "/@nobody")).toEqual([ann, bob]);
  });
});

describe("allowedWithout", () => {
  it("drops the kept account with that key and leaves the blocked accounts alone", () => {
    expect(allowedWithout(channels, cat.key)).toEqual([]);
    expect(blockedWithout(channels, cat.key)).toEqual([ann, bob]);
  });
});
