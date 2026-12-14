import path from "node:path";
import { describe, expect, it } from "vitest";
import { assess, problems, readBundled } from "./recipe-freshness.mjs";

const NOW = new Date("2026-12-15T09:30:00Z");

function statusOf(lastVerified, maxAgeDays) {
  return assess([{ id: "r", lastVerified }], NOW, maxAgeDays)[0];
}

describe("recipe freshness", () => {
  it("counts whole days from the verification date, ignoring the time of day", () => {
    expect(statusOf("2026-12-15")).toMatchObject({ status: "ok", ageDays: 0 });
    expect(statusOf("2026-11-15")).toMatchObject({ status: "ok", ageDays: 30 });
  });

  it("calls a recipe stale only after the limit has passed", () => {
    expect(statusOf("2026-09-16", 90)).toMatchObject({ status: "ok", ageDays: 90 });
    expect(statusOf("2026-09-15", 90)).toMatchObject({ status: "stale", ageDays: 91 });
    expect(statusOf("2026-12-01", 7)).toMatchObject({ status: "stale" });
  });

  it("reports a missing date, one that is not a calendar date, and one in the future", () => {
    expect(statusOf(undefined).status).toBe("missing");
    expect(statusOf("").status).toBe("missing");
    for (const bad of ["2026-13-01", "2026-02-30", "17 Nov 2026", "2026-1-5", 20261117]) {
      expect(statusOf(bad).status, String(bad)).toBe("invalid");
    }
    expect(statusOf("2027-01-01").status).toBe("future");
  });

  it("lists only the recipes that need a look", () => {
    const findings = assess(
      [
        { id: "fresh", lastVerified: "2026-12-01" },
        { id: "old", lastVerified: "2026-01-01" },
        { id: "none" },
      ],
      NOW,
    );
    expect(problems(findings).map((finding) => finding.id)).toEqual(["old", "none"]);
  });

  it("reads every bundled recipe from the repository with its id and file", () => {
    const root = path.resolve(import.meta.dirname, "../..");
    const bundled = readBundled(root);
    expect(bundled.length).toBeGreaterThan(10);
    expect(bundled.every((recipe) => recipe.id && recipe.file.startsWith("recipes/"))).toBe(true);
    const youtube = bundled.find((recipe) => recipe.id === "market.official.youtube");
    expect(youtube?.lastVerified).toMatch(/^\d{4}-\d{2}-\d{2}$/);
  });
});
