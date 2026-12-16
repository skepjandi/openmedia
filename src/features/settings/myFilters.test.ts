import { describe, expect, it } from "vitest";
import { USER_FILTERS_MAX_BYTES } from "../../shared/ipc";
import { filtersTooLong, fitsFiltersLimit, ruleLineCount, withImportedRules } from "./myFilters";

describe("filtersTooLong", () => {
  it("allows exactly the limit and refuses one byte more", () => {
    expect(filtersTooLong("a".repeat(USER_FILTERS_MAX_BYTES))).toBe(false);
    expect(filtersTooLong("a".repeat(USER_FILTERS_MAX_BYTES + 1))).toBe(true);
  });

  it("counts bytes, not characters, so a text of two-byte letters is not undercounted", () => {
    const halfLimit = USER_FILTERS_MAX_BYTES / 2;
    expect(filtersTooLong("é".repeat(halfLimit))).toBe(false);
    expect(filtersTooLong("é".repeat(halfLimit + 1))).toBe(true);
  });
});

describe("ruleLineCount", () => {
  it("skips blank lines, comments and a list header", () => {
    const text = "[Adblock Plus 2.0]\n! my rules\n\n  \n||ads.example.com^\nexample.org##.banner\n";
    expect(ruleLineCount(text)).toBe(2);
  });

  it("is zero for an empty text", () => {
    expect(ruleLineCount("")).toBe(0);
  });
});

describe("importing a file", () => {
  it("reads files up to the limit and no larger", () => {
    expect(fitsFiltersLimit(USER_FILTERS_MAX_BYTES)).toBe(true);
    expect(fitsFiltersLimit(USER_FILTERS_MAX_BYTES + 1)).toBe(false);
  });

  it("replaces an empty text and adds to a written one on its own line", () => {
    expect(withImportedRules("", "||a.com^\n")).toBe("||a.com^\n");
    expect(withImportedRules("  \n", "||a.com^")).toBe("||a.com^");
    expect(withImportedRules("||mine.com^\n\n", "||a.com^")).toBe("||mine.com^\n||a.com^");
  });

  it("drops a byte-order mark so the first rule is not read as part of it", () => {
    expect(withImportedRules("", "\uFEFF||a.com^")).toBe("||a.com^");
    expect(withImportedRules("x", "\uFEFF||a.com^")).toBe("x\n||a.com^");
  });
});
