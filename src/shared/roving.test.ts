import { describe, expect, it } from "vitest";
import { rovingIndex, rovingStop } from "./roving";

describe("rovingIndex", () => {
  it("moves with the arrow keys and wraps at both ends", () => {
    expect(rovingIndex("ArrowRight", 0, 3)).toBe(1);
    expect(rovingIndex("ArrowRight", 2, 3)).toBe(0);
    expect(rovingIndex("ArrowLeft", 0, 3)).toBe(2);
    expect(rovingIndex("ArrowLeft", 1, 3)).toBe(0);
  });

  it("swaps the horizontal keys in right-to-left layouts", () => {
    expect(rovingIndex("ArrowLeft", 0, 3, true)).toBe(1);
    expect(rovingIndex("ArrowRight", 0, 3, true)).toBe(2);
  });

  it("jumps to the ends with Home and End", () => {
    expect(rovingIndex("Home", 2, 4)).toBe(0);
    expect(rovingIndex("End", 1, 4)).toBe(3);
  });

  it("starts from the matching end when no item is current", () => {
    expect(rovingIndex("ArrowRight", -1, 3)).toBe(0);
    expect(rovingIndex("ArrowLeft", -1, 3)).toBe(2);
  });

  it("ignores other keys and empty groups", () => {
    expect(rovingIndex("Enter", 0, 3)).toBeNull();
    expect(rovingIndex("ArrowRight", 0, 0)).toBeNull();
  });
});

describe("rovingStop", () => {
  it("makes only the selected item a tab stop", () => {
    expect(rovingStop(1, 1)).toBe(0);
    expect(rovingStop(0, 1)).toBe(-1);
  });

  it("makes the first item the tab stop when nothing is selected", () => {
    expect(rovingStop(0, -1)).toBe(0);
    expect(rovingStop(2, -1)).toBe(-1);
  });
});
