import { describe, expect, it } from "vitest";
import { phraseFromSelection, sentenceAt, wordAt } from "./glossText";

const text = "The river rose. Water filled the valley!";

describe("wordAt", () => {
  it("returns the whole word under the offset, not just the letter tapped", () => {
    expect(wordAt(text, 6, "en")).toEqual({ word: "river", start: 4, end: 9 });
  });

  it("returns null when the offset is on a space or punctuation", () => {
    expect(wordAt(text, 3, "en")).toBeNull();
    expect(wordAt(text, 15, "en")).toBeNull();
  });
});

describe("sentenceAt", () => {
  it("returns the sentence containing the offset, with whitespace collapsed", () => {
    expect(sentenceAt("Water  filled   the valley. Next one.", 2, "en")).toBe(
      "Water filled the valley.",
    );
  });

  it("returns null when the sentence is too long to send", () => {
    expect(sentenceAt(`${"word ".repeat(100)}end.`, 0, "en")).toBeNull();
  });
});

describe("phraseFromSelection", () => {
  it("collapses whitespace and rejects an empty or oversized selection", () => {
    expect(phraseFromSelection("  high\n  tide ")).toBe("high tide");
    expect(phraseFromSelection("   ")).toBeNull();
    expect(phraseFromSelection("x".repeat(121))).toBeNull();
  });
});
