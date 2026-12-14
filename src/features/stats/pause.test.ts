import { describe, expect, it } from "vitest";
import {
  AWAY_MS,
  escalatedPauseDelay,
  needsPause,
  pauseCanContinue,
  pauseDelayFor,
  pauseDone,
} from "./pause";
import { NO_LIMITS } from "./policy";

describe("when the pause screen shows", () => {
  it("shows for a session that was never in front", () => {
    expect(needsPause(null, 1_000)).toBe(true);
  });

  it("does not show again for a brief look elsewhere", () => {
    expect(needsPause(10_000, 10_000 + AWAY_MS - 1)).toBe(false);
  });

  it("shows again after being away long enough", () => {
    expect(needsPause(10_000, 10_000 + AWAY_MS)).toBe(true);
  });
});

describe("which delay applies", () => {
  const limits = { ...NO_LIMITS, pauses: { "example.com": 10, "m.example.com": 30 } };

  it("uses the longest delay among the domains around the host", () => {
    expect(pauseDelayFor(limits, "example.com")).toBe(30);
    expect(pauseDelayFor(limits, "www.example.com")).toBe(10);
    expect(pauseDelayFor(limits, "other.test")).toBeNull();
    expect(pauseDelayFor(limits, "notexample.com")).toBeNull();
  });

  it("shows none when pause screens are off for every site", () => {
    expect(pauseDelayFor({ ...limits, pauseEnabled: false }, "example.com")).toBeNull();
  });

  it("enables Continue exactly when the delay has passed", () => {
    expect(pauseDone(10, 9.9)).toBe(false);
    expect(pauseDone(10, 10)).toBe(true);
  });

  it("requires an intention only when intention-setting is enabled", () => {
    expect(pauseCanContinue(10, 10, "", false)).toBe(true);
    expect(pauseCanContinue(10, 10, "  ", true)).toBe(false);
    expect(pauseCanContinue(10, 10, "check the recipe", true)).toBe(true);
    expect(pauseCanContinue(10, 9, "check the recipe", true)).toBe(false);
  });

  it("doubles the wait after each resume, up to two minutes", () => {
    expect(escalatedPauseDelay(10, 0)).toBe(10);
    expect(escalatedPauseDelay(10, 1)).toBe(20);
    expect(escalatedPauseDelay(10, 4)).toBe(120);
    expect(escalatedPauseDelay(10, 10)).toBe(120);
  });
});

describe("pause options", () => {
  it("keeps optional behavior off for existing users", () => {
    expect(NO_LIMITS.pauseOptions).toEqual({
      intentions: false,
      repause: false,
      escalatingDelay: false,
    });
  });
});
