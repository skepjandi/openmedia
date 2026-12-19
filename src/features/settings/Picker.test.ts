import { describe, expect, it } from "vitest";
import { filterOptions } from "./Picker";

const options = [
  { value: "", label: "Choose a model" },
  {
    value: "meta-llama/llama-3.3-70b-instruct:free",
    label: "meta-llama/llama-3.3-70b-instruct:free",
    tag: "Gratis",
  },
  { value: "openai/gpt-4o", label: "openai/gpt-4o" },
];

describe("filterOptions", () => {
  it("returns everything for a blank query", () => {
    expect(filterOptions(options, "  ")).toBe(options);
  });

  it("requires every word, in any order, ignoring case", () => {
    expect(filterOptions(options, "LLAMA 70b").map((o) => o.value)).toEqual([options[1].value]);
    expect(filterOptions(options, "gpt llama")).toEqual([]);
  });

  it("matches the tag as well as the id", () => {
    expect(filterOptions(options, "gratis").map((o) => o.value)).toEqual([options[1].value]);
  });
});
