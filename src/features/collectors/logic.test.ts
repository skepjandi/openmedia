import { describe, expect, it } from "vitest";
import {
  widgetDescriptionKey,
  widgetTemplateKey,
  chartTicks,
  scaleChartPoints,
  groupEventsByDay,
  relativeTimeLabel,
  countdownLabel,
  collectorStatus,
  formatInterval,
  pageOffset,
  panelSpan,
  relativeTime,
  safeHttpUrl,
  signedDelta,
  sparklinePath,
  statDeltaParts,
  statValueClass,
  widgetStatusKey,
  libraryOriginKey,
  deltaArrow,
} from "./logic";

describe("collector external URLs", () => {
  it("accepts only absolute HTTP URLs", () => {
    expect(safeHttpUrl("https://example.test/product")).toBe("https://example.test/product");
    expect(safeHttpUrl("javascript:alert(1)")).toBeNull();
    expect(safeHttpUrl("not a URL")).toBeNull();
  });
});

describe("collector display and paging logic", () => {
  it("formats minute, hour, and day intervals", () => {
    expect(formatInterval(15)).toBe("15 min");
    expect(formatInterval(90)).toBe("1 h 30 min");
    expect(formatInterval(1440)).toBe("1 d");
  });
  it("formats past and future timestamps", () => {
    expect(relativeTime(0, 60_000)).toBe("1m ago");
    expect(relativeTime(120, 60_000)).toBe("in 1m");
    expect(relativeTime(null, 0)).toBe("—");
  });
  it("maps widget templates, descriptions, and non-healthy statuses to localized keys", () => {
    expect(widgetTemplateKey("watchlist")).toBe("collectors.widget.template.watchlist");
    expect(widgetTemplateKey("progress")).toBe("collectors.widget.template.progress");
    expect(widgetDescriptionKey("status")).toBe("collectors.widget.description.status");
    expect(widgetTemplateKey("stat")).toBe("collectors.widget.template.stat");
    expect(widgetDescriptionKey("watchlist")).toBe("collectors.widget.description.watchlist");
    expect(widgetDescriptionKey("stat")).toBe("collectors.widget.description.stat");
    expect(widgetStatusKey("stale")).toBe("collectors.widget.status.stale");
    expect(widgetStatusKey("off")).toBe("collectors.widget.status.off");
    expect(widgetStatusKey("ok")).toBeNull();
  });
  it("maps collector origins to localized labels", () => {
    expect(libraryOriginKey("official")).toBe("collectors.library.origin.official");
    expect(libraryOriginKey("community")).toBe("collectors.library.origin.community");
    expect(libraryOriginKey("local")).toBe("collectors.library.origin.local");
  });
  it("produces an accessible chart path for flat and changing data", () => {
    expect(sparklinePath([])).toBe("");
    expect(sparklinePath([3, 3])).toBe("M0,32 L100,32");
    expect(sparklinePath([0, 10])).toBe("M0,32 L100,0");
  });
  it("adds explicit signs to tone-only deltas without changing signed values", () => {
    expect(signedDelta("-12")).toBe("-12");
    expect(signedDelta("+12")).toBe("+12");
    expect(signedDelta("unchanged")).toBe("unchanged");
  });
  it("clamps spans and page offsets", () => {
    expect(panelSpan(5, true)).toBe(12);
    expect(panelSpan(20, false)).toBe(12);
    expect(pageOffset(0, 20, -1)).toBe(0);
    expect(pageOffset(20, 10, 1)).toBe(30);
  });
  it("prioritizes running and broken state", () => {
    expect(
      collectorStatus({ running: true, paused: true, lastStatus: "failed", enabled: false }),
    ).toBe("running");
    expect(collectorStatus({ running: false, paused: true, lastStatus: null, enabled: true })).toBe(
      "broken",
    );
  });
  it("keeps long stat values readable and separates percent from absolute deltas", () => {
    expect(statValueClass("38,600")).toBe("text-2xl");
    expect(statValueClass("38,600 LKR")).toBe("text-xl");
    expect(statValueClass("1,234,567.89 LKR")).toBe("text-lg");
    expect(statDeltaParts("-277.78 LKR (-0.7%)")).toEqual({
      change: "-0.7%",
      amount: "-277.78 LKR",
    });
    expect(statDeltaParts("+3")).toEqual({ change: "+3", amount: null });
  });
  it("scales chart coordinates into the plot and keeps flat single points valid", () => {
    expect(chartTicks(2, 10)).toEqual([10, 6, 2]);
    expect(
      scaleChartPoints(
        [
          [100, 20],
          [200, 30],
        ],
        200,
        60,
        20,
        30,
        100,
        200,
      ),
    ).toEqual([
      { at: 100, value: 20, x: 0, y: 60 },
      { at: 200, value: 30, x: 200, y: 0 },
    ]);
    expect(scaleChartPoints([[100, 20]], 200, 60, 20, 20, 100, 100)).toEqual([
      { at: 100, value: 20, x: 0, y: 60 },
    ]);
  });
  it("formats localized relative time and groups event dates without dropping order", () => {
    expect(relativeTimeLabel(3600, "en-US", 0)).toBe("in 1 hour");
    const events = groupEventsByDay([
      { at: Date.UTC(2026, 0, 1, 12) / 1000, id: "first" },
      { at: Date.UTC(2026, 0, 1, 13) / 1000, id: "second" },
      { at: Date.UTC(2026, 0, 2, 12) / 1000, id: "third" },
    ]);
    expect(events.map(({ events: day }) => day.map(({ id }) => id))).toEqual([
      ["first", "second"],
      ["third"],
    ]);
  });
});

describe("widget preview helpers", () => {
  it("points the arrow the way the number moved, whatever its tone", () => {
    expect(deltaArrow("+3")).toBe("▲");
    expect(deltaArrow("-6.1%")).toBe("▼");
    expect(deltaArrow("\u22126.1%")).toBe("▼");
    expect(deltaArrow("0")).toBe("");
  });
});

describe("countdownLabel", () => {
  const now = new Date(2026, 11, 19, 15, 30);

  it("counts whole days from today, whatever the time of day", () => {
    expect(countdownLabel("2026-12-31", "en-US", now)).toBe("in 12 days");
    expect(countdownLabel("2026-12-20", "en-US", now)).toBe("tomorrow");
    expect(countdownLabel("2026-12-19", "en-US", now)).toBe("today");
    expect(countdownLabel("2026-12-18", "en-US", now)).toBe("yesterday");
    expect(countdownLabel("2026-12-10", "en-US", now)).toBe("9 days ago");
  });

  it("follows the app language", () => {
    expect(countdownLabel("2026-12-31", "de", now)).toBe("in 12 Tagen");
  });

  it("leaves anything that is not a real date alone", () => {
    expect(countdownLabel("soon", "en-US", now)).toBeNull();
    expect(countdownLabel("2027-02-29", "en-US", now)).toBeNull();
  });
});
