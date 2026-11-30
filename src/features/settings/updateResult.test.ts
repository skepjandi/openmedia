import { describe, expect, it } from "vitest";
import { summarizeUpdate } from "./updateResult";

describe("summarizeUpdate", () => {
  it("offers a newer app version", () => {
    expect(summarizeUpdate({ version: "1.1.0", notes: null })).toEqual({
      kind: "app",
      version: "1.1.0",
    });
  });

  it("says current when there is nothing newer", () => {
    expect(summarizeUpdate(null)).toEqual({ kind: "current" });
  });
});
