import { USER_FILTERS_MAX_BYTES } from "../../shared/ipc";

const encoder = new TextEncoder();

/** Whether the text is more than the app keeps; counted in bytes, as the app counts it. */
export function filtersTooLong(text: string): boolean {
  return encoder.encode(text).length > USER_FILTERS_MAX_BYTES;
}

/** Lines that would be looked at: not blank and not a comment. */
export function ruleLineCount(text: string): number {
  return text
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "" && !line.startsWith("!") && !/^\[.*\]$/.test(line)).length;
}

/** Whether a chosen file is small enough to read at all: the app keeps no more than the limit. */
export const fitsFiltersLimit = (fileBytes: number): boolean => fileBytes <= USER_FILTERS_MAX_BYTES;

/** The text with an imported file added after it, one rule per line; a leading byte-order mark goes. */
export function withImportedRules(current: string, imported: string): string {
  const added = imported.replace(/^\uFEFF/, "");
  if (current.trim() === "") return added;
  return `${current.replace(/\s+$/, "")}\n${added}`;
}
