import { describe, expect, it } from "vitest";
import { issueUrl, platformName, type IssueKind } from "./issueLinks";

describe("platformName", () => {
  it("names the system from the user agent, telling Android from Linux", () => {
    expect(platformName("Mozilla/5.0 (Linux; Android 14; Pixel 8)")).toBe("Android");
    expect(platformName("Mozilla/5.0 (X11; Linux x86_64)")).toBe("Linux");
    expect(platformName("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")).toBe("Windows");
    expect(platformName("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)")).toBe("iOS");
    expect(platformName("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)")).toBe("macOS");
  });
});

describe("issueUrl", () => {
  it("opens a new bug issue on the project repository with version and platform filled in", () => {
    const url = new URL(issueUrl("bug", "1.0.5", "Windows"));
    expect(url.origin + url.pathname).toBe("https://github.com/skepjandi/openmedia/issues/new");
    expect(url.searchParams.get("template")).toBe("bug_report.md");
    expect(url.searchParams.get("title")).toBeNull();
    expect(url.searchParams.get("body")).toContain("Windows, OpenMedia 1.0.5");
  });

  it("still works when the version could not be read", () => {
    const body = new URL(issueUrl("bug", null, "Linux")).searchParams.get("body");
    expect(body).toContain("Linux, OpenMedia unknown version");
  });

  it.each([
    ["feature", "Feature request: ", "feature_request.md", "**Proposed solution**"],
    ["recipe", "Recipe request: ", "recipe_request.md", "**Site address**"],
    ["collector", "Collector request: ", "collector_request.md", "**What to track**"],
  ] as [IssueKind, string, string, string][])(
    "opens a %s request on the same repository with its own title, template and questions",
    (kind, title, template, question) => {
      const url = new URL(issueUrl(kind, "1.0.5", "macOS"));
      expect(url.origin + url.pathname).toBe("https://github.com/skepjandi/openmedia/issues/new");
      expect(url.searchParams.get("title")).toBe(title);
      expect(url.searchParams.get("template")).toBe(template);
      expect(url.searchParams.get("body")).toContain(question);
      expect(url.searchParams.get("body")).toContain("macOS, OpenMedia 1.0.5");
    },
  );
});
