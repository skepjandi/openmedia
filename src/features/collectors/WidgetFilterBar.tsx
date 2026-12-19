import { useState } from "react";
import { useT } from "../../i18n/useT";
import { FilterIcon } from "../../shared/icons";
import { FilterSheet, type FilterSection } from "../library/FilterDialog";
import { field } from "../settings/ui";
import { toggleFilter, type FilterId, type WidgetFilters } from "./widgetFilters";

interface Props {
  filters: WidgetFilters;
  onChange: (filters: WidgetFilters) => void;
  sections: readonly FilterSection<FilterId>[];
  /** How many widgets pass the current search and filters. */
  shown: number;
}

/** The search field, Filters button and active chips the two libraries use, over the widgets. */
export function WidgetFilterBar({ filters, onChange, sections, shown }: Props) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const count = filters.selected.size;
  const labelOf = (id: FilterId) =>
    sections.flatMap((section) => section.chips).find((chip) => chip.id === id)?.label ?? id;
  const toggle = (id: FilterId) =>
    onChange({ ...filters, selected: toggleFilter(filters.selected, id) });
  return (
    <div className="space-y-3">
      <div className="flex gap-2">
        <input
          type="search"
          aria-label={t("collectors.widgets.search")}
          placeholder={t("collectors.widgets.search")}
          autoComplete="off"
          autoCorrect="off"
          autoCapitalize="off"
          spellCheck={false}
          className={field}
          value={filters.query}
          onChange={(event) => onChange({ ...filters, query: event.target.value })}
        />
        <button
          type="button"
          onClick={() => setOpen(true)}
          aria-haspopup="dialog"
          className={`flex shrink-0 items-center gap-1.5 rounded-xl border px-3.5 text-sm font-medium ${
            count > 0 ? "border-accent text-accent" : "border-hair text-paper/80"
          }`}
        >
          <FilterIcon />
          {t("library.filterButton")}
          {count > 0 && (
            <span className="grid min-w-5 place-items-center rounded-full bg-accent px-1.5 text-xs font-semibold text-on-accent">
              {count}
            </span>
          )}
        </button>
      </div>
      {count > 0 && (
        <div role="group" aria-label={t("library.filters")} className="flex flex-wrap gap-2">
          {[...filters.selected].map((id) => (
            <button
              key={id}
              type="button"
              aria-label={t("library.removeFilter", { name: labelOf(id) })}
              onClick={() => toggle(id)}
              className="rounded-full border border-accent bg-accent/15 px-3 py-1 text-sm font-medium text-accent"
            >
              {labelOf(id)} <span aria-hidden="true">×</span>
            </button>
          ))}
        </div>
      )}
      {open && (
        <FilterSheet
          title={t("library.filterButton")}
          sections={sections}
          selected={filters.selected}
          shown={shown}
          onToggle={toggle}
          onClear={() => onChange({ ...filters, selected: new Set() })}
          onClose={() => setOpen(false)}
        />
      )}
    </div>
  );
}
