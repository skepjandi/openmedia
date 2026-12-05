import type { Collector } from "./ipc";

export type CollectorOrigin = Collector["origin"] | "all";
export type CollectorSource = Collector["source"] | "all";
export type CollectorLibraryStatus = "not-on" | "on" | "broken";
export type CollectorStatusFilter = CollectorLibraryStatus | "all";

export interface CollectorLibraryFilters {
  origin: CollectorOrigin;
  source: CollectorSource;
  status: CollectorStatusFilter;
  query: string;
}

const ORIGIN_ORDER: Record<Collector["origin"], number> = {
  official: 0,
  community: 1,
  local: 2,
};

export function collectorLibraryStatus(item: Collector): CollectorLibraryStatus {
  if (item.paused || item.failures > 0) return "broken";
  return item.enabled ? "on" : "not-on";
}

export function filterCollectors(
  items: readonly Collector[],
  filters: CollectorLibraryFilters,
): Collector[] {
  const words = filters.query.toLocaleLowerCase().trim().split(/\s+/).filter(Boolean);
  return items
    .filter((item) => {
      if (filters.origin !== "all" && item.origin !== filters.origin) return false;
      if (filters.source !== "all" && item.source !== filters.source) return false;
      if (filters.status !== "all" && collectorLibraryStatus(item) !== filters.status) return false;
      const searchable = [
        item.name,
        item.summary,
        ...item.hosts,
        ...item.fields.flatMap((field) => [field.name, field.label, field.unit ?? ""]),
      ]
        .join(" ")
        .toLocaleLowerCase();
      return words.every((word) => searchable.includes(word));
    })
    .sort(
      (a, b) => ORIGIN_ORDER[a.origin] - ORIGIN_ORDER[b.origin] || a.name.localeCompare(b.name),
    );
}
