import type { MessageKey } from "../../i18n/messages";
import type { LocalWidget, WidgetEntry } from "./types";

export type StatusId = "on" | "attention" | "off";

export const STATUS_IDS: readonly StatusId[] = ["on", "attention", "off"];

/** A chip in the filter sheet: a status or a widget type. */
export type FilterId = `status:${StatusId}` | `type:${string}`;

/** Chips of one kind widen the list (any of them); chips of different kinds narrow it. */
export interface WidgetFilters {
  query: string;
  selected: ReadonlySet<FilterId>;
}

export const NO_FILTERS: WidgetFilters = { query: "", selected: new Set() };

export const filtersActive = (filters: WidgetFilters) =>
  filters.query.trim() !== "" || filters.selected.size > 0;

export function toggleFilter(selected: ReadonlySet<FilterId>, id: FilterId): Set<FilterId> {
  const next = new Set(selected);
  if (!next.delete(id)) next.add(id);
  return next;
}

/** A widget is on while its collector is switched on, even if the last run failed; local widgets always are. */
export const isOn = (status: WidgetEntry["status"]) => status !== "off";

const NEEDS_ATTENTION: readonly WidgetEntry["status"][] = ["error", "stale", "empty"];

const LOCAL_TYPE_KEYS: Record<LocalWidget["kind"], MessageKey> = {
  countdown: "collectors.widgets.countdown",
  counter: "collectors.widgets.counter",
  checklist: "collectors.widgets.checklist",
};

/** The name of a widget's type, for a collector template or a local kind. */
export function widgetTypeKey(template: string): MessageKey {
  return (
    LOCAL_TYPE_KEYS[template as LocalWidget["kind"]] ??
    (`collectors.widget.template.${template}` as MessageKey)
  );
}

export interface Candidate {
  status: WidgetEntry["status"];
  template: string;
  /** Everything a search may match: the name, the collector and the type, as the reader sees them. */
  text: string;
}

function matchesStatus(status: WidgetEntry["status"], id: StatusId): boolean {
  if (id === "on") return isOn(status);
  if (id === "attention") return NEEDS_ATTENTION.includes(status);
  return status === "off";
}

function matchesQuery(text: string, query: string): boolean {
  const haystack = text.toLowerCase();
  return query
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean)
    .every((word) => haystack.includes(word));
}

export function matchesFilters(candidate: Candidate, filters: WidgetFilters): boolean {
  const statuses = [...filters.selected].filter((id) => id.startsWith("status:"));
  const types = [...filters.selected].filter((id) => id.startsWith("type:"));
  return (
    (statuses.length === 0 ||
      statuses.some((id) => matchesStatus(candidate.status, id.slice(7) as StatusId))) &&
    (types.length === 0 || types.includes(`type:${candidate.template}`)) &&
    matchesQuery(candidate.text, filters.query)
  );
}

/** How many widgets the chip would show on its own, within the search and the other kind of chip. */
export function facetCount(
  candidates: readonly Candidate[],
  filters: WidgetFilters,
  chip: FilterId,
): number {
  const kind = chip.slice(0, chip.indexOf(":"));
  const others = [...filters.selected].filter((id) => !id.startsWith(`${kind}:`));
  const alone = { query: filters.query, selected: new Set<FilterId>([...others, chip]) };
  return candidates.filter((candidate) => matchesFilters(candidate, alone)).length;
}

/** The ids of the local widgets that pass the filters. Local widgets always run. */
export function visibleLocalIds(
  widgets: readonly LocalWidget[],
  filters: WidgetFilters,
  typeName: (kind: LocalWidget["kind"]) => string,
): Set<string> {
  return new Set(
    widgets
      .filter((widget) =>
        matchesFilters(
          {
            status: "ok",
            template: widget.kind,
            text: `${widget.name} ${typeName(widget.kind)}`,
          },
          filters,
        ),
      )
      .map((widget) => widget.id),
  );
}

export interface WidgetGroup {
  collectorId: string;
  collectorName: string;
  widgets: WidgetEntry[];
  on: number;
}

const isChosen = (widget: WidgetEntry, chosen: { collectorId: string; widgetId: string } | null) =>
  chosen?.collectorId === widget.collectorId && chosen.widgetId === widget.widgetId;

/**
 * Collector widgets that pass the filters, grouped by collector. The widget chosen as the
 * default comes first, then widgets that are on, then the rest; groups follow their first widget.
 */
export function groupWidgets(
  entries: readonly WidgetEntry[],
  filters: WidgetFilters,
  searchText: (widget: WidgetEntry) => string,
  chosen: { collectorId: string; widgetId: string } | null,
): WidgetGroup[] {
  const rank = (widget: WidgetEntry) =>
    isChosen(widget, chosen) ? 0 : isOn(widget.status) ? 1 : 2;
  const byCollector = new Map<string, WidgetEntry[]>();
  for (const widget of entries) {
    if (widget.collectorId === "local") continue;
    const candidate = {
      status: widget.status,
      template: widget.template,
      text: searchText(widget),
    };
    if (!matchesFilters(candidate, filters)) continue;
    byCollector.set(widget.collectorId, [...(byCollector.get(widget.collectorId) ?? []), widget]);
  }
  return [...byCollector.values()]
    .map((widgets) => [...widgets].sort((a, b) => rank(a) - rank(b)))
    .sort((a, b) => rank(a[0]) - rank(b[0]))
    .map((widgets) => ({
      collectorId: widgets[0].collectorId,
      collectorName: widgets[0].collectorName,
      widgets,
      on: widgets.filter((widget) => isOn(widget.status)).length,
    }));
}
