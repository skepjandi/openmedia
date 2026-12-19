import { describe, expect, it } from "vitest";
import { pageCaptureChoices } from "./pageCaptureChoices";

describe("pageCaptureChoices", () => {
  it("shows only supported capture modes and hides them in Incognito", () => {
    expect(pageCaptureChoices({ visible: true, fullPage: true }, false)).toEqual([
      "visible",
      "fullPage",
    ]);
    expect(pageCaptureChoices({ visible: true, fullPage: false }, false)).toEqual(["visible"]);
    expect(pageCaptureChoices({ visible: true, fullPage: true }, true)).toEqual([]);
    expect(pageCaptureChoices(null, false)).toEqual([]);
  });
});
