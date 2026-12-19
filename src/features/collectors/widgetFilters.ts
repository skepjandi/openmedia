import type { MessageKey } from "../../i18n/messages";
import type { LocalWidget, WidgetEntry } from "./types";

export type StatusFilter = "all" | "running" | "attention" | "off";

export const STATUS_FILTERS: readonly StatusFilter[] = ["all", "running", "attention", "off"];

export interface WidgetFilters {
  query: string;
  status: StatusFilter;
  /** A widget template or local kind, or `all`. */
  template: string;
}

export const NO_FILTERS: WidgetFilters = { query: "", status: "all", template: "all" };

export const filtersActive = (filters: WidgetFilters) =>
  filters.query.trim() !== "" || filters.status !== "all" || filters.template !== "all";

/** A widget runs while its collector is switched on; a local widget always does. */
export const isRunning = (status: WidgetEntry["status"]) => status !== "off";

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

interface Candidate {
  status: WidgetEntry["status"];
  template: string;
  /** Everything a search may match: the name, the collector and the type, as the reader sees them. */
  text: string;
}

function matchesStatus(status: WidgetEntry["status"], filter: StatusFilter): boolean {
  if (filter === "running") return isRunning(status);
  if (filter === "attention") return NEEDS_ATTENTION.includes(status);
  if (filter === "off") return status === "off";
  return true;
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
  return (
    matchesStatus(candidate.status, filters.status) &&
    (filters.template === "all" || candidate.template === filters.template) &&
    matchesQuery(candidate.text, filters.query)
  );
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
  running: number;
}

const isChosen = (widget: WidgetEntry, chosen: { collectorId: string; widgetId: string } | null) =>
  chosen?.collectorId === widget.collectorId && chosen.widgetId === widget.widgetId;

/**
 * Collector widgets that pass the filters, grouped by collector. The widget chosen as the
 * default comes first, then running ones, then the rest; groups follow their first widget.
 */
export function groupWidgets(
  entries: readonly WidgetEntry[],
  filters: WidgetFilters,
  searchText: (widget: WidgetEntry) => string,
  chosen: { collectorId: string; widgetId: string } | null,
): WidgetGroup[] {
  const rank = (widget: WidgetEntry) =>
    isChosen(widget, chosen) ? 0 : isRunning(widget.status) ? 1 : 2;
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
      running: widgets.filter((widget) => isRunning(widget.status)).length,
    }));
}
