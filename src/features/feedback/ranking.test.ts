import { describe, expect, it } from "vitest";
import type { ItemKind, Totals } from "./ipc";
import { itemKey } from "./feedbackStore";
import { likedPercent, rankItems } from "./ranking";

const item = (id: string, popularRank: number | null = null) => ({ id, popularRank });

const totals = (kind: ItemKind, counts: Record<string, Partial<Totals>>) =>
  Object.fromEntries(
    Object.entries(counts).map(([id, count]) => [
      itemKey(kind, id),
      { kind, id, downloads: 0, likes: 0, dislikes: 0, reviews: 0, ...count },
    ]),
  );

const order = (ranked: { id: string; popularRank: number | null; ratedRank: number | null }[]) => {
  const by = (rank: "popularRank" | "ratedRank") =>
    ranked
      .filter((entry) => entry[rank] !== null)
      .sort((a, b) => (a[rank] ?? 0) - (b[rank] ?? 0))
      .map(({ id }) => id);
  return { popular: by("popularRank"), rated: by("ratedRank") };
};

describe("rankItems", () => {
  it("is the maintainers' list while nothing is known", () => {
    const ranked = rankItems("recipe", [item("b", 1), item("none"), item("a", 0)], {});
    expect(order(ranked)).toEqual({ popular: ["a", "b"], rated: [] });
  });

  it("puts real downloads first, then the maintainers' picks", () => {
    const items = [item("pick", 0), item("some"), item("most"), item("second", 1), item("few")];
    const counts = { some: { downloads: 10 }, most: { downloads: 400 }, few: { downloads: 9 } };
    const ranked = rankItems("recipe", items, totals("recipe", counts));
    expect(order(ranked).popular).toEqual(["most", "some", "pick", "second"]);
  });

  it("rates only what enough people voted on and most of them like", () => {
    const items = ["proven", "perfect", "disliked", "early"].map((id) => item(id));
    const counts = {
      perfect: { likes: 5 },
      proven: { likes: 95, dislikes: 5 },
      disliked: { likes: 6, dislikes: 6 },
      early: { likes: 4 },
    };
    const ranked = rankItems("recipe", items, totals("recipe", counts));
    expect(order(ranked).rated).toEqual(["proven", "perfect"]);
  });

  it("never takes a recipe's counts for a collector with the same id", () => {
    const ranked = rankItems(
      "collector",
      [{ id: "same" }],
      totals("recipe", { same: { downloads: 500, likes: 50 } }),
    );
    expect(ranked).toEqual([{ id: "same", popularRank: null, ratedRank: null }]);
  });
});

describe("likedPercent", () => {
  it("is null before anyone voted, and a whole percentage after", () => {
    expect(likedPercent({ likes: 0, dislikes: 0 })).toBeNull();
    expect(likedPercent({ likes: 2, dislikes: 1 })).toBe(67);
    expect(likedPercent({ likes: 0, dislikes: 3 })).toBe(0);
  });
});
