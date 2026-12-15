import { describe, expect, it } from "vitest";
import { buildCoverage, renderReport } from "./catalog-coverage.mjs";

describe("catalog coverage", () => {
  it("derives official/community site, category and platform gaps from entries", () => {
    const report = buildCoverage({
      recipes: [
        { channel: "official", id: "market.official.example", name: "Example", tags: ["mobile"] },
        {
          channel: "community",
          id: "market.example",
          name: "Example community",
          tags: ["desktop"],
        },
      ],
      collectors: [
        {
          channel: "official",
          id: "market.official.data",
          name: "Data",
          meta: { tags: ["science"] },
          source: { hosts: ["data.test"] },
        },
      ],
      categories: { "market.official.example": ["news"], "market.example": ["video"] },
      categoryTags: ["news", "video", "music"],
      platformTags: ["mobile", "desktop"],
    });

    expect(report.totals).toEqual({
      recipes: { official: 1, community: 1 },
      collectors: { official: 1, community: 0 },
    });
    expect(report.recipeSites).toEqual([
      {
        site: "example",
        official: ["Example"],
        community: ["Example community"],
        platforms: ["desktop", "mobile"],
      },
    ]);
    expect(report.categoryRows).toEqual([
      { category: "news", official: 1, community: 0, platforms: { mobile: 1, desktop: 0 } },
      { category: "video", official: 0, community: 1, platforms: { mobile: 0, desktop: 1 } },
      { category: "music", official: 0, community: 0, platforms: { mobile: 0, desktop: 0 } },
    ]);
    expect(report.categoryGaps).toContain("music: no official or community recipes");
    expect(report.collectorTags).toEqual([{ tag: "science", official: 1, community: 0 }]);
    expect(renderReport(report)).toContain("Collector platform coverage is not available");
  });
});
