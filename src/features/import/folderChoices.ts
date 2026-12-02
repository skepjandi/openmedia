import type { DetectedBrowser, FolderChoice } from "../../shared/ipc";

export type FolderSection = "hidden" | "collapsed" | "open";

/**
 * How the "choose a browser's folder" section shows. Every browser stays on offer, detected or
 * not: detection only checks that a folder exists, and the system may still refuse to let the app
 * read inside it (Safari's files, Chrome's or Firefox's folders behind a permission). The section
 * opens when nothing was detected or a direct read failed, and stays a collapsed fallback
 * otherwise.
 */
export function folderSection(
  detected: readonly DetectedBrowser[],
  choices: readonly FolderChoice[],
  directReadFailed: boolean,
): FolderSection {
  if (choices.length === 0) return "hidden";
  return detected.length === 0 || directReadFailed ? "open" : "collapsed";
}
