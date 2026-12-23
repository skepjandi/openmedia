import { describe, expect, it } from "vitest";
import {
  categoriesOf,
  collectorSites,
  DEFAULT_FILTER,
  facetCounts,
  toggleFilter,
  visibleCollectors,
  type FilterId,
} from "./libraryFilter";
import type { CollectorItem } from "./types";

const item = (overrides: Partial<CollectorItem>): CollectorItem =>
  ({
    id: "x",
    name: "Shop",
    summary: "Prices",
    homepage: null,
    tags: [],
    origin: "official",
    hosts: [],
    added: false,
    ...overrides,
  }) as CollectorItem;

const official = item({ id: "a", name: "Nanotek", tags: ["shopping"], hosts: ["www.nanotek.lk"] });
const community = item({ id: "b", name: "Jobs", origin: "community", tags: ["work"], added: true });
const mine = item({ id: "c", name: "Mine", origin: "local", added: true });
const all = [official, community, mine];
const ids = (list: CollectorItem[]) => list.map((entry) => entry.id);

describe("visibleCollectors", () => {
  it("starts on the official collectors", () => {
    expect(ids(visibleCollectors(all, DEFAULT_FILTER, ""))).toEqual(["a"]);
  });

  it("widens within a kind and narrows across kinds", () => {
    const both = new Set<FilterId>(["origin:official", "origin:community"]);
    expect(ids(visibleCollectors(all, both, ""))).toEqual(["a", "b"]);
    both.add("status:added");
    expect(ids(visibleCollectors(all, both, ""))).toEqual(["b"]);
  });

  it("shows everything with no chip, and searches name, summary, tags and hosts", () => {
    const none = new Set<FilterId>();
    expect(ids(visibleCollectors(all, none, ""))).toEqual(["a", "b", "c"]);
    expect(ids(visibleCollectors(all, none, "nanotek.lk"))).toEqual(["a"]);
    expect(ids(visibleCollectors(all, none, "work jobs"))).toEqual(["b"]);
    expect(ids(visibleCollectors(all, none, "nothing"))).toEqual([]);
  });
});

describe("facetCounts", () => {
  it("counts what a chip would show, leaving its own kind out of the filter", () => {
    const counts = facetCounts(all, DEFAULT_FILTER, "", "origin");
    expect(counts.get("origin:official")).toBe(1);
    expect(counts.get("origin:community")).toBe(1);
    expect(counts.get("origin:local")).toBe(1);
  });

  it("applies the other kinds and the search", () => {
    const added = new Set<FilterId>(["status:added"]);
    expect(facetCounts(all, added, "", "origin").get("origin:official")).toBeUndefined();
    expect(facetCounts(all, new Set(), "jobs", "origin").get("origin:community")).toBe(1);
    expect(facetCounts(all, new Set(), "jobs", "origin").get("origin:official")).toBeUndefined();
  });
});

describe("filter helpers", () => {
  it("toggles a chip without changing the set it was given", () => {
    const next = toggleFilter(DEFAULT_FILTER, "origin:community");
    expect([...next]).toEqual(["origin:official", "origin:community"]);
    expect(toggleFilter(next, "origin:official").has("origin:official")).toBe(false);
    expect([...DEFAULT_FILTER]).toEqual(["origin:official"]);
  });

  it("lists the categories once, sorted", () => {
    expect(categoriesOf([...all, item({ tags: ["shopping", "a"] })])).toEqual([
      "a",
      "shopping",
      "work",
    ]);
  });
});

describe("collectorSites", () => {
  it("puts the homepage first and counts one site once, whatever its subdomain", () => {
    expect(
      collectorSites({
        homepage: "https://www.nanotek.lk/",
        hosts: ["www.nanotek.lk", "api.nanotek.lk", "*.example.com"],
      }),
    ).toEqual(["www.nanotek.lk", "example.com"]);
  });

  it("copes with no homepage, a broken one and no hosts", () => {
    expect(collectorSites({ homepage: null, hosts: ["shop.example.org"] })).toEqual([
      "shop.example.org",
    ]);
    expect(collectorSites({ homepage: "not a url", hosts: [] })).toEqual([]);
  });

  it("keeps at most four sites, as a folder tile shows", () => {
    const hosts = ["a.com", "b.com", "c.com", "d.com", "e.com"];
    expect(collectorSites({ homepage: null, hosts })).toEqual(hosts.slice(0, 4));
  });
});

describe("popular and top rated", () => {
  const ranked = [
    { ...official, popularRank: 1, ratedRank: 0 },
    { ...community, popularRank: 0, ratedRank: null },
    { ...mine, popularRank: null, ratedRank: null },
  ];

  it("keeps only the ranked collectors, in rank order, and counts them", () => {
    const popular = new Set<FilterId>(["discover:popular"]);
    expect(ids(visibleCollectors(ranked, popular, ""))).toEqual(["b", "a"]);
    expect(ids(visibleCollectors(ranked, new Set(["discover:topRated"]), ""))).toEqual(["a"]);
    const counts = facetCounts(ranked, popular, "", "discover");
    expect([counts.get("discover:popular"), counts.get("discover:topRated")]).toEqual([2, 1]);
  });
});
