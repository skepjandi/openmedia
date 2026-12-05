import { describe, expect, it } from "vitest";
import {
  collectorError,
  firstNumericField,
  formatValue,
  relativeAge,
  sortCollectors,
  sparklinePath,
} from "./logic";
import type { Collector } from "./ipc";

const collector = (id: string, enabled: boolean, name = id): Collector => ({
  id,
  name,
  summary: "",
  homepage: null,
  version: "1",
  origin: "official",
  source: "http",
  hosts: [],
  everyMinutes: 30,
  hasScript: false,
  widget: null,
  crossHostAck: [],
  fields: [],
  enabled,
  lastRun: null,
  failures: 0,
  paused: false,
  lastError: null,
  showOnPage: false,
  latest: [],
  available: true,
});

describe("collector display logic", () => {
  it("formats finite numbers by locale and keeps units literal", () => {
    expect(formatValue(1234.5, "USD", "en-US")).toBe("1,234.5 USD");
    expect(formatValue("12.5", "€", "de-DE")).toBe("12.5 €");
  });
  it("formats relative ages with localized units and clamps future samples", () => {
    expect(relativeAge(100, 100_000, "en")).toBe("now");
    expect(relativeAge(1, 3_601_000, "en")).toBe("1 hr. ago");
    expect(relativeAge(500, 100_000, "en")).toBe("now");
  });
  it("builds safe paths for empty, one-point, flat, and NaN-containing data", () => {
    expect(sparklinePath([])).toBe("");
    expect(sparklinePath([1])).toBe("");
    expect(sparklinePath([2, 2])).toBe("M0.00,28.00 L96.00,28.00");
    expect(sparklinePath([1, Number.NaN, 3])).toBe("M0.00,28.00 L96.00,0.00");
  });
  it("sorts enabled collectors first and then alphabetically", () => {
    expect(
      sortCollectors([
        collector("b", false),
        collector("c", true, "Zed"),
        collector("a", true, "Alpha"),
      ]).map((item) => item.id),
    ).toEqual(["a", "c", "b"]);
  });
  it("maps collector and Pro errors", () => {
    expect(collectorError("collector: host unavailable")).toBe("host unavailable");
    expect(collectorError("pro-required")).toBe("pro-required");
  });
  it("selects the first non-sensitive numeric field", () => {
    const item = collector("x", true);
    item.fields = [
      { name: "private", label: "Private", unit: null, sensitive: true },
      { name: "price", label: "Price", unit: null, sensitive: false },
    ];
    item.latest = [
      { field: "private", at: 1, value: 4 },
      { field: "price", at: 1, value: 5 },
    ];
    expect(firstNumericField(item)).toBe("price");
  });
});
