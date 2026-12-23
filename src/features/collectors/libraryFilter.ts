import { registrableDomain } from "../../shared/site";
import type { Ranks } from "../feedback/ranking";
import type { CollectorItem } from "./types";

export type FilterKind = "discover" | "origin" | "status" | "category";

/** A filter chip: `discover:popular`, `origin:official`, `status:added`, `category:shopping`. */
export type FilterId = `${FilterKind}:${string}`;

export const FILTER_KINDS: readonly FilterKind[] = ["discover", "origin", "status", "category"];
export const DISCOVER = ["popular", "topRated"] as const;
export const ORIGINS = ["official", "community", "local"] as const;
export const STATUSES = ["notAdded", "added"] as const;

/** What the library shows at first, as for recipes: the official ones. */
export const DEFAULT_FILTER: ReadonlySet<FilterId> = new Set<FilterId>(["origin:official"]);

/** A collector with its place among the popular and top rated ones, once those are known. */
export type ListedCollector = CollectorItem & Partial<Ranks>;

const kindOf = (id: FilterId): FilterKind => id.slice(0, id.indexOf(":")) as FilterKind;

function facetsOf(item: ListedCollector): Set<string> {
  return new Set<string>([
    ...(item.popularRank != null ? ["discover:popular"] : []),
    ...(item.ratedRank != null ? ["discover:topRated"] : []),
    `origin:${item.origin}`,
    `status:${item.added ? "added" : "notAdded"}`,
    ...item.tags.map((tag) => `category:${tag}`),
  ]);
}

function matchesQuery(item: CollectorItem, query: string): boolean {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const text = `${item.name} ${item.summary} ${item.tags.join(" ")} ${item.hosts.join(" ")}`;
  return words.every((word) => text.toLowerCase().includes(word));
}

/** Each kind widens within itself and narrows the others, like the recipe filter. `skip` leaves one kind out. */
function matchesFilter(
  item: ListedCollector,
  filter: ReadonlySet<FilterId>,
  skip?: FilterKind,
): boolean {
  const own = facetsOf(item);
  return FILTER_KINDS.every((kind) => {
    if (kind === skip) return true;
    const chosen = [...filter].filter((id) => kindOf(id) === kind);
    return chosen.length === 0 || chosen.some((id) => own.has(id));
  });
}

/** In the library's order, or in popular or top rated order while that chip is on. */
export function visibleCollectors(
  items: readonly ListedCollector[],
  filter: ReadonlySet<FilterId>,
  query: string,
): ListedCollector[] {
  const shown = items.filter((item) => matchesFilter(item, filter) && matchesQuery(item, query));
  const rank = filter.has("discover:popular")
    ? "popularRank"
    : filter.has("discover:topRated")
      ? "ratedRank"
      : null;
  if (rank === null) return shown;
  return shown.sort(
    (a, b) => (a[rank] ?? Number.MAX_SAFE_INTEGER) - (b[rank] ?? Number.MAX_SAFE_INTEGER),
  );
}

/** How many collectors a chip would show: the other kinds' choices and the search still apply. */
export function facetCounts(
  items: readonly ListedCollector[],
  filter: ReadonlySet<FilterId>,
  query: string,
  kind: FilterKind,
): Map<string, number> {
  const counts = new Map<string, number>();
  for (const item of items) {
    if (!matchesQuery(item, query) || !matchesFilter(item, filter, kind)) continue;
    for (const facet of facetsOf(item)) {
      if (facet.startsWith(`${kind}:`)) counts.set(facet, (counts.get(facet) ?? 0) + 1);
    }
  }
  return counts;
}

export function toggleFilter(filter: ReadonlySet<FilterId>, id: FilterId): Set<FilterId> {
  const next = new Set(filter);
  if (!next.delete(id)) next.add(id);
  return next;
}

/** The categories the listed collectors carry, for the Category section. */
export function categoriesOf(items: readonly CollectorItem[]): string[] {
  return [...new Set(items.flatMap((item) => item.tags))].sort();
}

const MAX_TILE_SITES = 4;

/**
 * The sites a collector reads, one per registrable domain, its homepage first: one site gets that
 * site's icon as the collector's logo, several get the folder tile of icons.
 */
export function collectorSites(item: Pick<CollectorItem, "homepage" | "hosts">): string[] {
  const hosts = [item.homepage ? hostOfAddress(item.homepage) : null, ...item.hosts];
  const seen = new Set<string>();
  const sites: string[] = [];
  for (const entry of hosts) {
    const host = entry?.replace(/^\*\./, "").toLowerCase();
    if (!host) continue;
    const domain = registrableDomain(host);
    if (seen.has(domain)) continue;
    seen.add(domain);
    sites.push(host);
  }
  return sites.slice(0, MAX_TILE_SITES);
}

function hostOfAddress(address: string): string | null {
  try {
    return new URL(address).hostname;
  } catch {
    return null;
  }
}
