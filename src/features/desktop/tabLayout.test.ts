import { describe, expect, it } from "vitest";
import { pageRectAfterTabStrip } from "./tabLayout";

describe("desktop tab strip page reservation", () => {
  it("reserves a top strip without changing the window width", () => {
    expect(pageRectAfterTabStrip(1100, 800, "top")).toEqual({
      x: 0,
      y: 48,
      width: 1100,
      height: 752,
    });
  });

  it("reserves a side strip without changing the window height", () => {
    expect(pageRectAfterTabStrip(1100, 800, "side")).toEqual({
      x: 72,
      y: 0,
      width: 1028,
      height: 800,
    });
  });
  it("keeps the shared bottom margin clear with either strip", () => {
    expect(pageRectAfterTabStrip(1100, 800, "top", 30).height).toBe(722);
    expect(pageRectAfterTabStrip(1100, 800, "side", 30).height).toBe(770);
  });

  it("leaves the full page available when off and never returns negative dimensions", () => {
    expect(pageRectAfterTabStrip(1100, 800, "off")).toEqual({
      x: 0,
      y: 0,
      width: 1100,
      height: 800,
    });
    expect(pageRectAfterTabStrip(20, 20, "side").width).toBe(0);
  });
});
