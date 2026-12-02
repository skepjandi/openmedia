import { describe, expect, it } from "vitest";
import type { DetectedBrowser, FolderChoice } from "../../shared/ipc";
import { folderChoicesToOffer } from "./folderChoices";

const choice = (id: string): FolderChoice => ({ id, name: id, hint: `~/${id}` });
const detected = (id: string): DetectedBrowser => ({
  id,
  name: id,
  profiles: [{ id: "Default", name: "Default" }],
});
const all = ["chrome", "chromium", "firefox", "safari"].map(choice);

describe("folderChoicesToOffer", () => {
  it("offers every browser when none was detected", () => {
    expect(folderChoicesToOffer([], all).map((c) => c.id)).toEqual([
      "chrome",
      "chromium",
      "firefox",
      "safari",
    ]);
  });

  it("still offers the browsers that were not detected when others were", () => {
    const offered = folderChoicesToOffer([detected("chromium"), detected("safari")], all);
    expect(offered.map((c) => c.id)).toEqual(["chrome", "firefox"]);
  });

  it("offers nothing where the system lists no folders", () => {
    expect(folderChoicesToOffer([detected("chromium")], [])).toEqual([]);
  });
});
