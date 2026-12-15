import { describe, expect, it } from "vitest";
import { formatBytes, formatEta, formatSpeed } from "./format";

describe("formatBytes", () => {
  it("scales to the largest unit that keeps the number small", () => {
    expect(formatBytes(0, "en")).toBe("0 byte");
    expect(formatBytes(999, "en")).toBe("999 byte");
    expect(formatBytes(1500, "en")).toBe("1.5 kB");
    expect(formatBytes(250_000, "en")).toBe("250 kB");
    expect(formatBytes(3_200_000_000, "en")).toBe("3.2 GB");
  });

  it("writes the number in the app language", () => {
    expect(formatBytes(1500, "de")).toContain("1,5");
  });

  it("treats a negative size as nothing", () => {
    expect(formatBytes(-5, "en")).toBe("0 byte");
  });
});

describe("formatSpeed and formatEta", () => {
  it("writes a speed per second", () => {
    expect(formatSpeed(1_200_000, "en")).toBe("1.2 MB/s");
  });

  it("writes the time left in the two largest units", () => {
    expect(formatEta(45, 1, "en")).toBe("45 sec");
    expect(formatEta(200, 1, "en")).toBe("3 min 20 sec");
    expect(formatEta(3900, 1, "en")).toBe("1 hr 5 min");
  });

  it("has no estimate without speed or without anything left", () => {
    expect(formatEta(100, 0, "en")).toBeNull();
    expect(formatEta(0, 10, "en")).toBeNull();
  });
});
