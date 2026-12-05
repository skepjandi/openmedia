import { describe, expect, it } from "vitest";
import type { Collector } from "./ipc";
import { collectorLibraryStatus, filterCollectors } from "./libraryLogic";

function collector(id: string, overrides: Partial<Collector> = {}): Collector {
  return {
    id,
    name: id,
    summary: "",
    homepage: null,
    version: "1.0.0",
    origin: "community",
    source: "http",
    hosts: ["example.com"],
    everyMinutes: 15,
    hasScript: false,
    widget: null,
    crossHostAck: [],
    fields: [{ name: "value", label: "Value", unit: "USD", sensitive: false }],
    enabled: false,
    lastRun: null,
    failures: 0,
    paused: false,
    lastError: null,
    showOnPage: false,
    latest: [],
    available: true,
    ...overrides,
  };
}

describe("collector library filtering", () => {
  it("filters by origin, source, and derived status", () => {
    const items = [
      collector("official", { origin: "official", enabled: true }),
      collector("page", { source: "page" }),
      collector("broken", { enabled: true, failures: 1 }),
      collector("local", { origin: "local" }),
    ];

    expect(
      filterCollectors(items, { origin: "official", source: "all", status: "on", query: "" }).map(
        ({ id }) => id,
      ),
    ).toEqual(["official"]);
    expect(
      filterCollectors(items, { origin: "all", source: "page", status: "all", query: "" }).map(
        ({ id }) => id,
      ),
    ).toEqual(["page"]);
    expect(
      filterCollectors(items, { origin: "all", source: "all", status: "broken", query: "" }).map(
        ({ id }) => id,
      ),
    ).toEqual(["broken"]);
    expect(collectorLibraryStatus(items[0])).toBe("on");
    expect(collectorLibraryStatus(items[2])).toBe("broken");
    expect(collectorLibraryStatus(items[1])).toBe("not-on");
  });

  it("searches across fields and hosts and sorts official collectors first", () => {
    const items = [
      collector("z-community", { name: "Zulu" }),
      collector("local", { name: "Local", origin: "local" }),
      collector("official", { name: "Alpha", origin: "official" }),
    ];

    expect(
      filterCollectors(items, {
        origin: "all",
        source: "all",
        status: "all",
        query: "usd EXAMPLE",
      }).map(({ id }) => id),
    ).toEqual(["official", "z-community", "local"]);
    expect(
      filterCollectors(items, { origin: "all", source: "all", status: "all", query: "missing" }),
    ).toEqual([]);
  });
});
