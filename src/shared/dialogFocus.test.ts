import { describe, expect, it } from "vitest";
import { nextTabStop } from "./dialogFocus";

describe("nextTabStop", () => {
  it("moves forward and wraps from the last item to the first", () => {
    expect(nextTabStop(0, 3, false)).toBe(1);
    expect(nextTabStop(2, 3, false)).toBe(0);
  });

  it("moves backward and wraps from the first item to the last", () => {
    expect(nextTabStop(2, 3, true)).toBe(1);
    expect(nextTabStop(0, 3, true)).toBe(2);
  });

  it("starts at the first item going forward and the last going backward when focus is outside", () => {
    expect(nextTabStop(-1, 3, false)).toBe(0);
    expect(nextTabStop(-1, 3, true)).toBe(2);
  });

  it("returns -1 when there is nothing to focus", () => {
    expect(nextTabStop(-1, 0, false)).toBe(-1);
  });
});
