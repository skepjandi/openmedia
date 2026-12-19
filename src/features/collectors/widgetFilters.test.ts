import { describe, expect, it } from "vitest";
import type { LocalWidget, WidgetEntry } from "./types";
import {
  NO_FILTERS,
  filtersActive,
  groupWidgets,
  visibleLocalIds,
  widgetTypeKey,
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
  it("puts running widgets and collectors before off ones", () => {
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

  it("counts the running widgets of each group", () => {
    const [live] = groupWidgets(entries, NO_FILTERS, textOf, null);
    expect(live.running).toBe(1);
    expect(live.widgets).toHaveLength(2);
  });

  it("filters by status", () => {
    const status = (value: "running" | "attention" | "off") =>
      ids(groupWidgets(entries, { ...NO_FILTERS, status: value }, textOf, null));
    expect(status("running")).toEqual([
      ["live", ["c"]],
      ["sick", ["s1"]],
    ]);
    expect(status("attention")).toEqual([["sick", ["s1"]]]);
    expect(status("off")).toEqual([
      ["off-one", ["a"]],
      ["live", ["b"]],
    ]);
  });

  it("filters by template and by every word of the search, in any order", () => {
    expect(ids(groupWidgets(entries, { ...NO_FILTERS, template: "spark" }, textOf, null))).toEqual([
      ["sick", ["s1"]],
    ]);
    expect(
      ids(groupWidgets(entries, { ...NO_FILTERS, query: "WIDGET live" }, textOf, null)),
    ).toEqual([["live", ["c", "b"]]]);
    expect(groupWidgets(entries, { ...NO_FILTERS, query: "live nothing" }, textOf, null)).toEqual(
      [],
    );
  });

  it("leaves local widgets to their own section", () => {
    expect(groupWidgets([entry("local", "x", "ok")], NO_FILTERS, textOf, null)).toEqual([]);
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

  it("treats local widgets as running", () => {
    expect([...visibleLocalIds(widgets, { ...NO_FILTERS, status: "running" }, name)]).toEqual([
      "c1",
      "k1",
    ]);
    expect(visibleLocalIds(widgets, { ...NO_FILTERS, status: "off" }, name).size).toBe(0);
  });

  it("matches the name and the type", () => {
    expect([...visibleLocalIds(widgets, { ...NO_FILTERS, query: "pack" }, name)]).toEqual(["k1"]);
    expect([...visibleLocalIds(widgets, { ...NO_FILTERS, query: "countdown" }, name)]).toEqual([
      "c1",
    ]);
    expect([...visibleLocalIds(widgets, { ...NO_FILTERS, template: "checklist" }, name)]).toEqual([
      "k1",
    ]);
  });
});

describe("filters", () => {
  it("are active only when something narrows the list", () => {
    expect(filtersActive(NO_FILTERS)).toBe(false);
    expect(filtersActive({ ...NO_FILTERS, query: "  " })).toBe(false);
    expect(filtersActive({ ...NO_FILTERS, status: "off" })).toBe(true);
  });

  it("name local kinds and collector templates", () => {
    expect(widgetTypeKey("counter")).toBe("collectors.widgets.counter");
    expect(widgetTypeKey("spark")).toBe("collectors.widget.template.spark");
  });
});
