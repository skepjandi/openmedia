import { describe, expect, it } from "vitest";
import type { DetectedBrowser, FolderChoice } from "../../shared/ipc";
import { folderSection } from "./folderChoices";

const choices: FolderChoice[] = [{ id: "safari", name: "Safari", hint: "~/Library/Safari" }];
const detected: DetectedBrowser[] = [
  { id: "safari", name: "Safari", profiles: [{ id: "default", name: "Safari" }] },
];

describe("folderSection", () => {
  it("is open when no browser was detected", () => {
    expect(folderSection([], choices, false)).toBe("open");
  });

  it("stays available, collapsed, when browsers were detected", () => {
    expect(folderSection(detected, choices, false)).toBe("collapsed");
  });

  it("opens when reading a detected browser failed", () => {
    expect(folderSection(detected, choices, true)).toBe("open");
  });

  it("is hidden where the system lists no folders", () => {
    expect(folderSection(detected, [], true)).toBe("hidden");
  });
});
