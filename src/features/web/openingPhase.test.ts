import { describe, expect, it } from "vitest";
import {
  msUntilNextPhase,
  openingPhase,
  OPENING_TIMEOUT_MS,
  SLOW_OPENING_MS,
} from "./openingPhase";

describe("openingPhase", () => {
  it("is loading until the slow limit, slow until the timeout, then timed out", () => {
    expect(openingPhase(0)).toBe("loading");
    expect(openingPhase(SLOW_OPENING_MS - 1)).toBe("loading");
    expect(openingPhase(SLOW_OPENING_MS)).toBe("slow");
    expect(openingPhase(OPENING_TIMEOUT_MS - 1)).toBe("slow");
    expect(openingPhase(OPENING_TIMEOUT_MS)).toBe("timedOut");
  });

  it("says how long until the next phase, and nothing after the last", () => {
    expect(msUntilNextPhase("loading", 5_000)).toBe(SLOW_OPENING_MS - 5_000);
    expect(msUntilNextPhase("slow", SLOW_OPENING_MS)).toBe(OPENING_TIMEOUT_MS - SLOW_OPENING_MS);
    expect(msUntilNextPhase("timedOut", OPENING_TIMEOUT_MS + 1)).toBeNull();
  });
});
