import { describe, expect, it } from "vitest";
import {
  collectorStatus,
  formatInterval,
  pageOffset,
  panelSpan,
  relativeTime,
  sparklinePath,
  signedDelta,
  safeHttpUrl,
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
  it("produces an accessible chart path for flat and changing data", () => {
    expect(sparklinePath([])).toBe("");
    expect(sparklinePath([3, 3])).toBe("M0,32 L100,32");
    expect(sparklinePath([0, 10])).toBe("M0,32 L100,0");
  });
  it("adds explicit signs to tone-only deltas without changing signed values", () => {
    expect(signedDelta("12", "good")).toBe("+12");
    expect(signedDelta("12", "bad")).toBe("−12");
    expect(signedDelta("-12", "good")).toBe("-12");
    expect(signedDelta("unchanged", "neutral")).toBe("unchanged");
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
});
