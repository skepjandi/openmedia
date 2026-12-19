import { describe, expect, it } from "vitest";
import type { LocalWidget, WidgetEntry } from "./types";
import {
  NO_FILTERS,
  facetCount,
  filtersActive,
  groupWidgets,
  toggleFilter,
  visibleLocalIds,
  widgetTypeKey,
  type FilterId,
  type WidgetFilters,
} from "./widgetFilters";

function entry(collectorId: string, widgetId: string, status: WidgetEntry["status"]): WidgetEntry {
  return {
    collectorId,
    collectorName: collectorId.toUpperCase(),
    widgetId,
    name: `${widgetId} widget`,
    template: widgetId.startsWith("s") ? "spark" : "stat",
    status,
    updatedAt: null,
    nextRunAt: null,
    headline: null,
    spark: [],
    tiles: [],
    rows: [],
  };
}

const filters = (query: string, ...ids: FilterId[]): WidgetFilters => ({
  query,
  selected: new Set(ids),
});
const textOf = (widget: WidgetEntry) => `${widget.name} ${widget.collectorName}`;
const ids = (groups: ReturnType<typeof groupWidgets>) =>
  groups.map((group) => [group.collectorId, group.widgets.map((widget) => widget.widgetId)]);

const entries = [
  entry("off-one", "a", "off"),
  entry("live", "b", "off"),
  entry("live", "c", "ok"),
  entry("sick", "s1", "error"),
];

describe("groupWidgets", () => {
  it("puts widgets that are on, and their collectors, before ones that are off", () => {
    expect(ids(groupWidgets(entries, NO_FILTERS, textOf, null))).toEqual([
      ["live", ["c", "b"]],
      ["sick", ["s1"]],
      ["off-one", ["a"]],
    ]);
  });

  it("puts the default widget, and its collector, first", () => {
    const chosen = { collectorId: "off-one", widgetId: "a" };
    expect(ids(groupWidgets(entries, NO_FILTERS, textOf, chosen))[0]).toEqual(["off-one", ["a"]]);
  });

  it("counts the widgets that are on in each group", () => {
    const [live] = groupWidgets(entries, NO_FILTERS, textOf, null);
    expect(live.on).toBe(1);
    expect(live.widgets).toHaveLength(2);
  });

  it("counts a failed or paused collector as on, since it is still switched on", () => {
    const status = (id: FilterId) => ids(groupWidgets(entries, filters("", id), textOf, null));
    expect(status("status:on")).toEqual([
      ["live", ["c"]],
      ["sick", ["s1"]],
    ]);
    expect(status("status:attention")).toEqual([["sick", ["s1"]]]);
    expect(status("status:off")).toEqual([
      ["off-one", ["a"]],
      ["live", ["b"]],
    ]);
  });

  it("widens within one kind of chip and narrows across kinds", () => {
    const both = filters("", "status:attention", "status:off");
    expect(ids(groupWidgets(entries, both, textOf, null))).toEqual([
      ["sick", ["s1"]],
      ["off-one", ["a"]],
      ["live", ["b"]],
    ]);
    const narrowed = filters("", "status:attention", "status:off", "type:spark");
    expect(ids(groupWidgets(entries, narrowed, textOf, null))).toEqual([["sick", ["s1"]]]);
  });

  it("matches every word of the search, in any order", () => {
    expect(ids(groupWidgets(entries, filters("WIDGET live"), textOf, null))).toEqual([
      ["live", ["c", "b"]],
    ]);
    expect(groupWidgets(entries, filters("live nothing"), textOf, null)).toEqual([]);
  });

  it("leaves local widgets to their own section", () => {
    expect(groupWidgets([entry("local", "x", "ok")], NO_FILTERS, textOf, null)).toEqual([]);
  });
});

describe("facetCount", () => {
  const candidates = entries.map((widget) => ({
    status: widget.status,
    template: widget.template,
    text: textOf(widget),
  }));

  it("counts what a chip alone would show, within the other kind of chip and the search", () => {
    expect(facetCount(candidates, NO_FILTERS, "status:off")).toBe(2);
    expect(facetCount(candidates, filters("", "type:spark"), "status:on")).toBe(1);
    expect(facetCount(candidates, filters("", "status:off"), "status:on")).toBe(2);
    expect(facetCount(candidates, filters("live"), "type:stat")).toBe(2);
  });
});

describe("visibleLocalIds", () => {
  const widgets: LocalWidget[] = [
    {
      kind: "countdown",
      schema: 1,
      id: "c1",
      name: "Launch",
      label: "",
      target: "2027-01-14",
      showDays: true,
      showTime: false,
    },
    { kind: "checklist", schema: 1, id: "k1", name: "Packing", items: [], resetEvery: "never" },
  ];
  const name = (kind: LocalWidget["kind"]) => kind;
  const visible = (query: string, ...chips: FilterId[]) => [
    ...visibleLocalIds(widgets, filters(query, ...chips), name),
  ];

  it("treats local widgets as on", () => {
    expect(visible("", "status:on")).toEqual(["c1", "k1"]);
    expect(visible("", "status:off")).toEqual([]);
  });

  it("matches the name and the type", () => {
    expect(visible("pack")).toEqual(["k1"]);
    expect(visible("countdown")).toEqual(["c1"]);
    expect(visible("", "type:checklist")).toEqual(["k1"]);
  });
});

describe("filters", () => {
  it("are active only when something narrows the list", () => {
    expect(filtersActive(NO_FILTERS)).toBe(false);
    expect(filtersActive(filters("  "))).toBe(false);
    expect(filtersActive(filters("", "status:off"))).toBe(true);
  });

  it("toggle a chip without changing the set they came from", () => {
    const first = new Set<FilterId>();
    const on = toggleFilter(first, "status:on");
    expect([...on]).toEqual(["status:on"]);
    expect(first.size).toBe(0);
    expect(toggleFilter(on, "status:on").size).toBe(0);
  });

  it("name local kinds and collector templates", () => {
    expect(widgetTypeKey("counter")).toBe("collectors.widgets.counter");
    expect(widgetTypeKey("spark")).toBe("collectors.widget.template.spark");
  });
});
