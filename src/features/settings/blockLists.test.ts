import { describe, expect, it } from "vitest";
import type { BlockListSettings } from "../../shared/ipc";
import { blockedWithout, listsWithBlockedAccounts } from "./blockLists";

const ann = { key: "/@ann", label: "Ann" };
const bob = { key: "/@bob", label: "Bob" };
const empty: BlockListSettings = {
  id: "communities",
  label: "Communities",
  blocked: [],
  allowed: [],
};
const channels: BlockListSettings = {
  id: "channels",
  label: "Channels",
  blocked: [ann, bob],
  allowed: [],
};

describe("listsWithBlockedAccounts", () => {
  it("keeps only the lists that hide at least one account", () => {
    expect(listsWithBlockedAccounts([empty, channels])).toEqual([channels]);
  });
});

describe("blockedWithout", () => {
  it("drops the one account with that key and keeps the rest in order", () => {
    expect(blockedWithout(channels, ann.key)).toEqual([bob]);
  });

  it("leaves the list unchanged when no account has that key", () => {
    expect(blockedWithout(channels, "/@nobody")).toEqual([ann, bob]);
  });
});
