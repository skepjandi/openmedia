/** Every tool the command sheet can show inline. A tool not shown inline sits behind "More". */
export const SHEET_TOOLS = [
  "find",
  "pickElement",
  "audit",
  "reader",
  "saveOffline",
  "savedPages",
  "snippets",
  "qrCode",
  "rewrite",
  "pageTranslate",
  "share",
  "saveImage",
  "saveMedia",
  "saveFullPage",
  "myDetails",
  "fill",
  "desktop",
  "clearData",
] as const;

export type SheetTool = (typeof SHEET_TOOLS)[number];

/** How many tools the user may choose to show inline. */
export const SHEET_TOOL_LIMIT = 3;

/** What a new library shows inline; mirrors `DEFAULT_SHEET_TOOLS` in `library.rs`. */
export const DEFAULT_SHEET_TOOLS: readonly SheetTool[] = ["find", "share"];

/**
 * The tools the sheet shows inline. A missing choice (a library saved before the choice existed)
 * gets the defaults: keeping every tool inline put all of them in one row, which overflows the
 * sheet and runs the labels together.
 */
export function inlineSheetTools(choice: readonly SheetTool[] | null): readonly SheetTool[] {
  return choice ?? DEFAULT_SHEET_TOOLS;
}

export function sheetToolShown(tool: SheetTool, choice: readonly SheetTool[] | null): boolean {
  return inlineSheetTools(choice).includes(tool);
}
