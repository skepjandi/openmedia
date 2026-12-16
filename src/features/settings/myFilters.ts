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
