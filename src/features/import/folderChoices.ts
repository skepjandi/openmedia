import type { DetectedBrowser, FolderChoice } from "../../shared/ipc";

/**
 * The browsers to offer by folder: every one the app cannot read directly. A browser the app
 * detected has its own button, but one it cannot reach (macOS keeps Chrome's and Firefox's
 * folders behind a permission even when others are found) still needs the picker.
 */
export function folderChoicesToOffer(
  detected: readonly DetectedBrowser[],
  choices: readonly FolderChoice[],
): FolderChoice[] {
  const direct = new Set(detected.map((browser) => browser.id));
  return choices.filter((choice) => !direct.has(choice.id));
}
