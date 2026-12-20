import { describe, expect, it } from "vitest";
import { pageInsetsAfterTabStrip } from "./tabLayout";

describe("desktop tab strip page reservation", () => {
  it("reserves a top strip at the top edge only", () => {
    expect(pageInsetsAfterTabStrip("top")).toEqual({ left: 0, top: 40, right: 0, bottom: 0 });
  });

  it("reserves a side strip at the left edge only", () => {
    expect(pageInsetsAfterTabStrip("side")).toEqual({ left: 48, top: 0, right: 0, bottom: 0 });
  });

  it("keeps the shared bottom margin clear with either strip", () => {
    expect(pageInsetsAfterTabStrip("top", 30).bottom).toBe(30);
    expect(pageInsetsAfterTabStrip("side", 30).bottom).toBe(30);
  });

  it("leaves the whole window to the page when off", () => {
    expect(pageInsetsAfterTabStrip("off")).toEqual({ left: 0, top: 0, right: 0, bottom: 0 });
  });
});
