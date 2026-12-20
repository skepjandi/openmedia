import { describe, expect, it } from "vitest";
import { pageInsetsAfterChrome } from "./tabLayout";

describe("desktop chrome page reservation", () => {
  it("reserves a top strip at the top edge only", () => {
    expect(pageInsetsAfterChrome("top", false)).toEqual({ left: 0, top: 40, right: 0, bottom: 0 });
  });

  it("reserves a side strip at the left edge only", () => {
    expect(pageInsetsAfterChrome("side", false)).toEqual({
      left: 48,
      top: 0,
      right: 0,
      bottom: 0,
    });
  });

  it("keeps the shared bottom margin clear with either strip", () => {
    expect(pageInsetsAfterChrome("top", false, 30).bottom).toBe(30);
    expect(pageInsetsAfterChrome("side", false, 30).bottom).toBe(30);
  });

  it("leaves the whole window to the page when off", () => {
    expect(pageInsetsAfterChrome("off", false)).toEqual({ left: 0, top: 0, right: 0, bottom: 0 });
  });

  it("starts the page below the title bar, and below the top strip under it", () => {
    expect(pageInsetsAfterChrome("off", true).top).toBe(40);
    expect(pageInsetsAfterChrome("side", true)).toMatchObject({ left: 48, top: 40 });
    expect(pageInsetsAfterChrome("top", true).top).toBe(80);
  });
});
