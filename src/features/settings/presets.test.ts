import { describe, expect, it } from "vitest";
import { PRESETS, isFreeModel } from "./presets";

describe("provider presets", () => {
  const hosted = PRESETS.filter((p) => p.baseUrl !== "");

  it("hosted presets use https and have no trailing slash", () => {
    for (const preset of hosted) {
      expect(preset.baseUrl.startsWith("https://"), preset.id).toBe(true);
      expect(preset.baseUrl.endsWith("/"), preset.id).toBe(false);
    }
  });

  it("ids are unique and there is exactly one blank custom entry", () => {
    expect(new Set(PRESETS.map((p) => p.id)).size).toBe(PRESETS.length);
    expect(PRESETS.filter((p) => p.baseUrl === "")).toHaveLength(1);
  });
});

describe("isFreeModel", () => {
  const openRouter = "https://openrouter.ai/api/v1";

  it("marks OpenRouter models with the :free suffix", () => {
    expect(isFreeModel(openRouter, "google/gemma-3-27b-it:free")).toBe(true);
    expect(isFreeModel(openRouter, "google/gemma-3-27b-it")).toBe(false);
  });

  it("does not mark other providers or a malformed address", () => {
    expect(isFreeModel("https://api.openai.com/v1", "x:free")).toBe(false);
    expect(isFreeModel("not a url", "x:free")).toBe(false);
  });
});
