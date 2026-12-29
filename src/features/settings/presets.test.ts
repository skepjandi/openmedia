import { describe, expect, it } from "vitest";
import { isFreeModel } from "./presets";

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
