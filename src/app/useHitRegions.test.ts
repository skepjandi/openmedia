// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { measureRegion } from "./useHitRegions";

describe("measureRegion", () => {
  it("keeps the Windows FAB hole within its shadow while leaving Linux padding alone", () => {
    const fab = document.createElement("button");
    fab.dataset.hit = "fab";
    fab.getBoundingClientRect = () => new DOMRect(10, 20, 64, 64);

    expect(measureRegion(fab, true)).toEqual({ x: 6, y: 16, width: 72, height: 72 });
    expect(measureRegion(fab, false)).toEqual({ x: 2, y: 12, width: 80, height: 80 });
  });
});
