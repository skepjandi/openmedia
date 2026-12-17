import { describe, expect, it } from "vitest";
import type { ClearCapabilities } from "../../shared/ipc";
import {
  buildRequest,
  defaultScope,
  rangeChoices,
  scopeChoices,
  sinceFor,
  touchesSignIns,
} from "./clearData";

const NOW = 1_700_000_000;

const MAC: ClearCapabilities = {
  allSites: true,
  oneSite: true,
  oneSiteWithSince: false,
  chooseKinds: true,
  timeRange: true,
};

const ANDROID: ClearCapabilities = {
  allSites: false,
  oneSite: true,
  oneSiteWithSince: false,
  chooseKinds: false,
  timeRange: false,
};

const WINDOWS: ClearCapabilities = {
  allSites: true,
  oneSite: false,
  oneSiteWithSince: false,
  chooseKinds: true,
  timeRange: true,
};

describe("scope and range choices", () => {
  it("offers only the scopes a platform supports", () => {
    expect(scopeChoices(MAC)).toEqual(["site", "all"]);
    expect(scopeChoices(ANDROID)).toEqual(["site"]);
    expect(scopeChoices(WINDOWS)).toEqual(["all"]);
  });

  it("prefers this site only when there is one", () => {
    expect(defaultScope(MAC, true)).toBe("site");
    expect(defaultScope(MAC, false)).toBe("all");
    expect(defaultScope(WINDOWS, true)).toBe("all");
  });

  it("offers a time range only for all-sites clears on platforms that support it", () => {
    expect(rangeChoices(MAC, "all")).toEqual(["all", "day", "week", "month"]);
    expect(rangeChoices(MAC, "site")).toEqual(["all"]);
    expect(rangeChoices(ANDROID, "site")).toEqual(["all"]);
  });
});

describe("sinceFor", () => {
  it("returns null for all time and a Unix cut-off for each range", () => {
    expect(sinceFor("all", NOW)).toBeNull();
    expect(sinceFor("day", NOW)).toBe(NOW - 86_400);
    expect(sinceFor("week", NOW)).toBe(NOW - 604_800);
    expect(sinceFor("month", NOW)).toBe(NOW - 2_592_000);
  });
});

describe("buildRequest", () => {
  it("sends one site with no time cut-off", () => {
    expect(
      buildRequest({
        caps: MAC,
        scope: "site",
        site: "https://example.com",
        kinds: ["cache"],
        range: "week",
        nowSeconds: NOW,
      }),
    ).toEqual({ site: "https://example.com", kinds: ["cache"], since: null });
  });

  it("sends all sites with the chosen cut-off when the platform allows ranges", () => {
    expect(
      buildRequest({
        caps: WINDOWS,
        scope: "all",
        site: null,
        kinds: ["cookies", "storage"],
        range: "day",
        nowSeconds: NOW,
      }),
    ).toEqual({ site: null, kinds: ["cookies", "storage"], since: NOW - 86_400 });
  });

  it("sends every kind when the platform cannot choose them", () => {
    expect(
      buildRequest({
        caps: ANDROID,
        scope: "site",
        site: "https://example.com",
        kinds: ["cache"],
        range: "all",
        nowSeconds: NOW,
      }).kinds,
    ).toEqual(["cache", "cookies", "storage"]);
  });
});

describe("touchesSignIns", () => {
  it("flags cookies and site storage, which sign people out", () => {
    expect(touchesSignIns(["cache"])).toBe(false);
    expect(touchesSignIns(["cache", "cookies"])).toBe(true);
    expect(touchesSignIns(["storage"])).toBe(true);
  });
});
