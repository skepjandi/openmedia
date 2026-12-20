import { describe, expect, it } from "vitest";
import {
  DEFAULT_SHEET_TOOLS,
  SHEET_TOOLS,
  SHEET_TOOL_LIMIT,
  sheetToolShown,
  type SheetTool,
} from "./sheetTools";

const shownInline = (choice: readonly SheetTool[] | null) =>
  SHEET_TOOLS.filter((tool) => sheetToolShown(tool, choice));

describe("which tools the command sheet shows inline", () => {
  it("shows only the chosen tools", () => {
    expect(shownInline(["find", "reader"])).toEqual(["find", "reader"]);
  });

  it("shows the defaults for a library saved before the choice existed", () => {
    expect(shownInline(null)).toEqual([...DEFAULT_SHEET_TOOLS]);
    expect(shownInline(null).length).toBeLessThanOrEqual(SHEET_TOOL_LIMIT);
  });

  it("shows nothing when the user chose no tools", () => {
    expect(shownInline([])).toEqual([]);
  });

  it("starts a new library with a choice that fits the limit", () => {
    expect(DEFAULT_SHEET_TOOLS).toEqual(["find", "share"]);
    expect(DEFAULT_SHEET_TOOLS.length).toBeLessThanOrEqual(SHEET_TOOL_LIMIT);
  });
});
