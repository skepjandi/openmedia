import { expect, it } from "vitest";
import { MAX_TEXT_SCALE, textScale } from "./textSize";

it("follows the system text size up to the cap that keeps the layout usable", () => {
  expect(textScale(17)).toBe(1);
  expect(textScale(23)).toBeCloseTo(23 / 17);
  expect(textScale(53)).toBe(MAX_TEXT_SCALE);
  expect(textScale(14)).toBe(0.85);
});
