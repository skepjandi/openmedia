import { useMemo, useRef } from "react";
import { useModalFocus } from "../../shared/useModalFocus";
import { useT } from "../../i18n/useT";
import type { MessageKey } from "../../i18n/messages";
import type { LibraryTag } from "./ipc";
import {
  FILTER_KINDS,
  facetCounts,
  type Filterable,
  type IndexedItem,
  visibleIndexed,
} from "./logic";
import { TAG_LABELS } from "./tagLabels";

type KindId = (typeof FILTER_KINDS)[number]["id"];

const KIND_LABELS: Record<KindId, MessageKey> = {
  discover: "library.filterKind.discover",
  origin: "library.filterKind.origin",
  platform: "library.filterKind.platform",
  type: "library.filterKind.type",
  status: "library.filterKind.status",
  category: "library.filterKind.category",
};

/** One group of chips in the filter sheet: what a chip is called and how many rows it would show. */
export interface FilterSection<Id extends string> {
  id: string;
  label: string;
  chips: readonly { id: Id; label: string; count: number }[];
}

interface FilterSheetProps<Id extends string> {
  title: string;
  sections: readonly FilterSection<Id>[];
  selected: ReadonlySet<Id>;
  /** How many rows the current filter shows. */
  shown: number;
  onToggle: (id: Id) => void;
  onClear: () => void;
  onClose: () => void;
}

/** The filter sheet both libraries share: a section per kind, each chip with its row count. */
export function FilterSheet<Id extends string>({
  title,
  sections,
  selected,
  shown,
  onToggle,
  onClear,
  onClose,
}: FilterSheetProps<Id>) {
  const t = useT();
  const overlay = useRef<HTMLDivElement>(null);
  useModalFocus(overlay);
  return (
    <div
      ref={overlay}
      data-hit=""
      role="dialog"
      aria-modal="true"
      aria-label={title}
      className="px-safe fixed inset-0 z-[70] flex flex-col justify-end bg-black/50"
      onClick={onClose}
    >
      <div
        className="flex max-h-[85%] flex-col rounded-t-2xl bg-ink px-5 pt-4 pb-[calc(var(--safe-bottom)+16px)]"
        onClick={(event) => event.stopPropagation()}
      >
        <div className="flex items-center justify-between pb-3">
          <h2 className="text-base font-semibold">{title}</h2>
          <button
            type="button"
            onClick={onClear}
            disabled={selected.size === 0}
            className="px-2 py-1 text-sm text-accent disabled:opacity-40"
          >
            {t("library.filterClear")}
          </button>
        </div>
        <div className="flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto pb-4">
          {sections.map((section) => (
            <section key={section.id} aria-label={section.label}>
              <h3 className="pb-2 text-xs tracking-[0.15em] text-paper/50 uppercase">
                {section.label}
              </h3>
              <div className="flex flex-wrap gap-2">
                {section.chips.map((chip) => {
                  const on = selected.has(chip.id);
                  return (
                    <button
                      key={chip.id}
                      type="button"
                      aria-pressed={on}
                      disabled={chip.count === 0 && !on}
                      onClick={() => onToggle(chip.id)}
                      className={`rounded-full border px-3.5 py-1.5 text-sm font-medium disabled:opacity-35 ${
                        on ? "border-accent bg-accent text-on-accent" : "border-hair text-paper/75"
                      }`}
                    >
                      {chip.label} <span className="opacity-60">{chip.count}</span>
                    </button>
                  );
                })}
              </div>
            </section>
          ))}
        </div>
        {shown === 0 && <p className="pb-2 text-sm text-paper/55">{t("library.filterNoMatch")}</p>}
        <button
          type="button"
          onClick={onClose}
          className="rounded-xl bg-accent px-4 py-3 text-base font-medium text-on-accent"
        >
          {t("library.filterShow")} ({shown})
        </button>
      </div>
    </div>
  );
}

interface FilterDialogProps {
  index: readonly IndexedItem<Filterable>[];
  filter: ReadonlySet<LibraryTag>;
  query: string;
  onToggleTag: (tag: LibraryTag) => void;
  /** The sections to show; all of them by default. */
  kinds?: readonly KindId[];
  onClear: () => void;
  onClose: () => void;
}

/** Every recipe filter in one place: a section per kind, each chip with how many recipes it would show. */
export function FilterDialog({
  index,
  filter,
  query,
  onToggleTag,
  kinds,
  onClear,
  onClose,
}: FilterDialogProps) {
  const t = useT();
  const counts = useMemo(() => facetCounts(index, filter, query), [index, filter, query]);
  const shown = useMemo(() => visibleIndexed(index, filter, query).length, [index, filter, query]);
  const sections = FILTER_KINDS.filter((kind) => !kinds || kinds.includes(kind.id)).map((kind) => ({
    id: kind.id,
    label: t(KIND_LABELS[kind.id]),
    chips: kind.tags
      // Nothing is rated until enough people voted, and never in the first-run guide.
      .filter((tag) => tag !== "topRated" || filter.has(tag) || (counts.get(tag) ?? 0) > 0)
      .map((tag) => ({ id: tag, label: t(TAG_LABELS[tag]), count: counts.get(tag) ?? 0 })),
  }));

  return (
    <FilterSheet
      title={t("library.filterTitle")}
      sections={sections}
      selected={filter}
      shown={shown}
      onToggle={onToggleTag}
      onClear={onClear}
      onClose={onClose}
    />
  );
}
