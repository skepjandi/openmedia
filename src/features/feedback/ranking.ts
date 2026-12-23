import type { ItemKind, Totals } from "./ipc";
import { itemKey } from "./feedbackStore";

/** Below this an item's count says little, and the maintainers' list ranks it instead. */
export const MIN_POPULAR_DOWNLOADS = 10;
/** An item is rated once this many people voted. */
export const MIN_VOTES = 5;
export const TOP_RATED_SHARE = 0.7;

/** Places in the popular and top rated lists, 0 for the first; null for an item not on the list. */
export interface Ranks {
  popularRank: number | null;
  ratedRank: number | null;
}

/** The share of votes that are likes, as a whole percentage; null before anyone voted. */
export function likedPercent({ likes, dislikes }: Pick<Totals, "likes" | "dislikes">) {
  const votes = likes + dislikes;
  return votes === 0 ? null : Math.round((likes / votes) * 100);
}

/**
 * The lower end of the 95% Wilson interval of the liked share: 60 of 62 ranks above 5 of 5,
 * because five votes prove little.
 */
function rating(likes: number, votes: number): number {
  const z = 1.96;
  const share = likes / votes;
  const spread = z * Math.sqrt((share * (1 - share) + (z * z) / (4 * votes)) / votes);
  return (share + (z * z) / (2 * votes) - spread) / (1 + (z * z) / votes);
}

/** The place of each id once sorted from the highest score to the lowest. */
const places = (scored: { id: string; score: number }[]): Map<string, number> =>
  new Map(scored.sort((a, b) => b.score - a.score).map(({ id }, place) => [id, place]));

/**
 * Ranks what a library lists. Popular is by downloads, followed by the maintainers' own list
 * (`popularRank` as Rust sends it) for what has not been downloaded enough to say. Top rated is by
 * likes against dislikes.
 */
export function rankItems<T extends { id: string; popularRank?: number | null }>(
  kind: ItemKind,
  items: readonly T[],
  totals: Readonly<Record<string, Totals>>,
): (T & Ranks)[] {
  const popular: { id: string; score: number }[] = [];
  const rated: { id: string; score: number }[] = [];
  for (const { id, popularRank } of items) {
    const { downloads = 0, likes = 0, dislikes = 0 } = totals[itemKey(kind, id)] ?? {};
    if (downloads >= MIN_POPULAR_DOWNLOADS) popular.push({ id, score: downloads });
    else if (popularRank != null) popular.push({ id, score: -popularRank });
    const votes = likes + dislikes;
    if (votes >= MIN_VOTES && likes / votes >= TOP_RATED_SHARE) {
      rated.push({ id, score: rating(likes, votes) });
    }
  }
  const popularPlaces = places(popular);
  const ratedPlaces = places(rated);
  return items.map((item) => ({
    ...item,
    popularRank: popularPlaces.get(item.id) ?? null,
    ratedRank: ratedPlaces.get(item.id) ?? null,
  }));
}
