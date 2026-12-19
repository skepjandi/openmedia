import { describe, expect, it } from "vitest";
import { en } from "../../i18n/locales/en";
import { SHEET_TOOLS } from "../../shared/sheetTools";
import { SHEET_TOOL_HELP, SHEET_TOOL_LABELS } from "./toolText";

describe("the sheet tool help", () => {
  it("has a label and an explanation in English for every tool", () => {
    for (const tool of SHEET_TOOLS) {
      expect(en[SHEET_TOOL_LABELS[tool]], tool).toBeTruthy();
      expect(en[SHEET_TOOL_HELP[tool]].length, tool).toBeGreaterThan(20);
    }
  });

  it("does not promise that Clear data leaves other sites alone: it can erase every site", () => {
    expect(en["help.tool.clearData"]).toMatch(/all sites/i);
    expect(en["help.tool.clearData"]).not.toMatch(/other sites are not/i);
  });
});
