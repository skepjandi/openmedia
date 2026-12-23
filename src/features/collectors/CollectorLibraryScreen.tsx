import { memo, useEffect, useMemo, useRef, useState } from "react";
import { appError, selectSheetShown, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import type { MessageKey } from "../../i18n/messages";
import { FolderTile } from "../../shared/FolderTile";
import { CheckIcon, FilterIcon } from "../../shared/icons";
import { Screen } from "../../shared/Screen";
import { SiteTile } from "../../shared/SiteTile";
import { Spinner } from "../../shared/Spinner";
import { FeedbackLine } from "../feedback/FeedbackLine";
import { FeedbackPanel } from "../feedback/FeedbackPanel";
import { useFeedback } from "../feedback/feedbackStore";
import { rankItems } from "../feedback/ranking";
import { FilterSheet, type FilterSection } from "../library/FilterDialog";
import { useRowSites } from "../library/libraryIcons";
import { knownTags } from "../library/logic";
import { TAG_LABELS } from "../library/tagLabels";
import { collectors } from "./ipc";
import { CollectorIcon } from "./CollectorIcon";
import type { Collector, CollectorItem } from "./types";
import { formatInterval, libraryOriginKey, widgetTemplateKey } from "./logic";
import {
  DEFAULT_FILTER,
  DISCOVER,
  ORIGINS,
  STATUSES,
  categoriesOf,
  collectorSites,
  facetCounts,
  toggleFilter,
  visibleCollectors,
  type FilterId,
  type FilterKind,
  type ListedCollector,
} from "./libraryFilter";
import { RequestCard } from "../settings/IssueSections";
import { field, Group, primaryBlockButton, quietBlockButton, quietButton } from "../settings/ui";

export function CollectorLibraryScreen() {
  const open = useApp(selectSheetShown("collector-library"));
  const covered = useApp((state) => state.sheet !== "collector-library");
  const close = useApp((state) => state.closeSheet);
  const openCollectorChat = useApp((state) => state.openCollectorChat);
  const t = useT();
  const [items, setItems] = useState<CollectorItem[] | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [detailState, setDetailState] = useState<{ id: string; definition: Collector } | null>(
    null,
  );
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<ReadonlySet<FilterId>>(DEFAULT_FILTER);
  const [filtersOpen, setFiltersOpen] = useState(false);
  const [error, setError] = useState("");
  const [pending, setPending] = useState<string | null>(null);
  const openDashboardTab = useApp((state) => state.openDashboardTab);
  useEffect(() => {
    if (!open) return;
    void collectors
      .list()
      .then(setItems)
      .catch((reason: unknown) => setError(appError(reason)));
    void useFeedback.getState().load();
  }, [open]);
  useEffect(() => {
    if (selected)
      void collectors
        .get(selected)
        .then(({ definition }) => setDetailState({ id: selected, definition }))
        .catch((reason: unknown) => setError(appError(reason)));
  }, [selected]);
  const detail = detailState?.id === selected ? detailState.definition : null;
  const detailItem = items?.find((entry) => entry.id === selected);
  const totals = useFeedback((state) => state.totals);
  const listed = useMemo(() => rankItems("collector", items ?? [], totals), [items, totals]);
  const shown = useMemo(() => visibleCollectors(listed, filter, query), [listed, filter, query]);
  if (!open) return null;
  async function change(item: CollectorItem, add: boolean) {
    setError("");
    setPending(item.id);
    try {
      await (add ? collectors.add(item.id) : collectors.remove(item.id));
      if (add) void useFeedback.getState().countDownload("collector", item.id);
      setItems(await collectors.list());
    } catch (reason) {
      setError(appError(reason));
    } finally {
      setPending(null);
    }
  }
  const errorNotice = error && (
    <p role="alert" className="rounded-xl border border-danger/40 p-3 text-sm text-danger">
      {error}
    </p>
  );
  // The list stays under an open detail, so the back swipe drags the detail off a page, not off the site.
  return (
    <>
      <Screen
        title={t("collectors.library.title")}
        closeLabel={t("common.back")}
        onClose={close}
        back
        inert={covered || detail !== null}
      >
        <div className="flex flex-col gap-4">
          <p className="px-1 text-[13px] leading-snug text-paper/50">
            {t("collectors.library.summary")}
          </p>
          {errorNotice}
          {!error && items === null && <Spinner className="px-1" label={t("library.loading")} />}
          <div className="flex gap-2">
            <input
              type="search"
              aria-label={t("collectors.search")}
              placeholder={t("collectors.search")}
              autoComplete="off"
              autoCorrect="off"
              autoCapitalize="off"
              spellCheck={false}
              className={field}
              value={query}
              onChange={(event) => setQuery(event.target.value)}
            />
            <button
              type="button"
              onClick={() => setFiltersOpen(true)}
              disabled={items === null}
              aria-haspopup="dialog"
              className={`flex shrink-0 items-center gap-1.5 rounded-xl border px-3.5 text-sm font-medium disabled:opacity-40 ${
                filter.size > 0 ? "border-accent text-accent" : "border-hair text-paper/80"
              }`}
            >
              <FilterIcon />
              {t("library.filterButton")}
              {filter.size > 0 && (
                <span className="grid min-w-5 place-items-center rounded-full bg-accent px-1.5 text-xs font-semibold text-on-accent">
                  {filter.size}
                </span>
              )}
            </button>
          </div>
          {filter.size > 0 && (
            <div
              role="group"
              aria-label={t("library.filters")}
              className="chip-row -mx-4 flex gap-2 overflow-x-auto px-4"
            >
              {[...filter].map((id) => (
                <button
                  key={id}
                  type="button"
                  aria-label={t("library.removeFilter", { name: chipLabel(id, t) })}
                  onClick={() => setFilter((current) => toggleFilter(current, id))}
                  className="shrink-0 rounded-full border border-accent bg-accent/15 px-3 py-1 text-sm font-medium text-accent"
                >
                  {chipLabel(id, t)} <span aria-hidden="true">×</span>
                </button>
              ))}
            </div>
          )}
          {filtersOpen && items && (
            <FilterSheet
              title={t("library.filterButton")}
              sections={filterSections(listed, filter, query, t)}
              selected={filter}
              shown={shown.length}
              onToggle={(id) => setFilter((current) => toggleFilter(current, id))}
              onClear={() => setFilter(new Set())}
              onClose={() => setFiltersOpen(false)}
            />
          )}
          {items && shown.length === 0 && (
            <p className="px-1 text-sm text-paper/55">{t("collectors.noResults")}</p>
          )}
          {shown.length > 0 && (
            <Group>
              {shown.map((item) => (
                <CollectorRow key={item.id} item={item} onOpen={setSelected} />
              ))}
            </Group>
          )}
          <button className={`${quietButton} min-h-11`} onClick={() => openCollectorChat()}>
            {t("collectors.createAssistant")}
          </button>
          <RequestCard kind="collector" />
        </div>
      </Screen>
      {detail && (
        <Screen
          title={detail.name}
          closeLabel={t("common.back")}
          onClose={() => setSelected(null)}
          back
          inert={covered}
        >
          <div className="space-y-4">
            {errorNotice}

            <section className="space-y-4">
              <div className="flex items-center gap-3">
                <CollectorIcon
                  name={detail.name}
                  homepage={detail.meta.homepage ?? null}
                  hosts={detail.source.hosts}
                />
                <p className="min-w-0 flex-1">{detail.meta.summary}</p>
              </div>
              {detailItem?.added ? (
                <div className="space-y-2">
                  <p className="inline-flex items-center gap-1.5 text-sm text-good">
                    <CheckIcon />
                    {t("collectors.added")}
                  </p>
                  <button
                    className={primaryBlockButton}
                    onClick={() => openDashboardTab(detail.id, detail.name)}
                  >
                    {t("collectors.openDashboard")}
                  </button>
                  {detailItem.origin !== "local" && (
                    <button
                      className={quietBlockButton}
                      disabled={pending !== null}
                      onClick={() => void change(detailItem, false)}
                    >
                      {t("collectors.remove")}
                    </button>
                  )}
                </div>
              ) : (
                <button
                  className={primaryBlockButton}
                  disabled={pending !== null || !detailItem}
                  onClick={() => detailItem && void change(detailItem, true)}
                >
                  {pending === detail.id ? t("collectors.adding") : t("collectors.addToMine")}
                </button>
              )}
              {detailItem && detailItem.origin !== "local" && (
                <FeedbackPanel kind="collector" id={detail.id} />
              )}
              <details className="rounded-2xl border border-hair bg-paper/[0.04] px-4">
                <summary className="flex min-h-11 cursor-pointer items-center font-medium">
                  {t("collectors.library.hosts")}
                </summary>
                <div className="space-y-3 pb-4">
                  <p>{detail.source.hosts.join(", ")}</p>
                  <p className="text-sm text-paper/75">{t("collectors.addressNotice")}</p>
                  <dl className="grid grid-cols-2 gap-3 text-sm">
                    <div>
                      <dt className="text-paper/70">{t("collectors.requestsPerRun")}</dt>
                      <dd>{detail.source.maxRequests}</dd>
                    </div>
                    <div>
                      <dt className="text-paper/70">{t("collectors.renderedPageRequired")}</dt>
                      <dd>
                        {detail.source.steps.some((step) => !!step.render)
                          ? t("collectors.library.yes")
                          : t("collectors.library.no")}
                      </dd>
                    </div>
                    <div>
                      <dt className="text-paper/70">{t("collectors.defaultInterval")}</dt>
                      <dd>{formatInterval(detail.schedule.everyMinutes)}</dd>
                    </div>
                  </dl>
                </div>
              </details>
              <h2 className="font-semibold">{t("collectors.library.fields")}</h2>
              <ul className="divide-y divide-hair">
                {detail.record.fields.map((field) => (
                  <li key={field.name} className="flex justify-between py-2">
                    <span>
                      {field.label} <span className="text-xs text-paper/60">{field.type}</span>
                    </span>
                    <span className="text-xs">
                      {field.track ? t("collectors.tracked") : t("collectors.notTracked")}
                      {field.sensitive ? ` · ${t("collectors.library.sensitive")}` : ""}
                    </span>
                  </li>
                ))}
              </ul>
              <h2 className="font-semibold">{t("collectors.pagesAndWidgets")}</h2>
              <ul>
                {detail.dashboard.pages.map((page) => (
                  <li key={page.id}>
                    {page.title} · {t("collectors.pageCount", { count: page.panels.length })}
                  </li>
                ))}
              </ul>
              <ul>
                {detail.widgets.map((widget) => (
                  <li key={widget.id}>
                    {widget.name} · {t(widgetTemplateKey(widget.template))}
                  </li>
                ))}
              </ul>
            </section>
          </div>
        </Screen>
      )}
    </>
  );
}

type Translate = ReturnType<typeof useT>;

const STATUS_LABELS: Record<(typeof STATUSES)[number], MessageKey> = {
  notAdded: "library.tag.notAdded",
  added: "library.tag.added",
};

/** What a chip is called: every kind has fixed names, except a category that is no recipe category. */
function chipLabel(id: FilterId, t: Translate): string {
  const value = id.slice(id.indexOf(":") + 1);
  if (id.startsWith("discover:")) return t(TAG_LABELS[value as (typeof DISCOVER)[number]]);
  if (id.startsWith("origin:")) return t(libraryOriginKey(value as (typeof ORIGINS)[number]));
  if (id.startsWith("status:")) return t(STATUS_LABELS[value as (typeof STATUSES)[number]]);
  const known = knownTags([value])[0];
  return known ? t(TAG_LABELS[known]) : value;
}

const KIND_LABELS: Record<FilterKind, MessageKey> = {
  discover: "library.filterKind.discover",
  origin: "library.filterKind.origin",
  status: "library.filterKind.status",
  category: "library.filterKind.category",
};

/** The filter sheet's sections, each chip with how many collectors it would show. */
function filterSections(
  items: readonly ListedCollector[],
  filter: ReadonlySet<FilterId>,
  query: string,
  t: Translate,
): FilterSection<FilterId>[] {
  const chips: Record<FilterKind, FilterId[]> = {
    // A chip appears once enough people added or voted on a collector to fill it.
    discover: DISCOVER.filter((name) =>
      items.some((item) => (name === "popular" ? item.popularRank : item.ratedRank) != null),
    ).map((name) => `discover:${name}` as const),
    origin: ORIGINS.map((origin) => `origin:${origin}` as const),
    status: STATUSES.map((status) => `status:${status}` as const),
    category: categoriesOf(items).map((tag) => `category:${tag}` as const),
  };
  return (Object.keys(chips) as FilterKind[])
    .filter((kind) => chips[kind].length > 0)
    .map((kind) => {
      const counts = facetCounts(items, filter, query, kind);
      return {
        id: kind,
        label: t(KIND_LABELS[kind]),
        chips: chips[kind].map((id) => ({
          id,
          label: chipLabel(id, t),
          count: counts.get(id) ?? 0,
        })),
      };
    });
}

/** One collector of the library: the logo of the site it reads, or a folder of them when it reads several. */
const CollectorRow = memo(function CollectorRow({
  item,
  onOpen,
}: {
  item: CollectorItem;
  onOpen: (id: string) => void;
}) {
  const t = useT();
  const row = useRef<HTMLButtonElement>(null);
  const sites = useRowSites(collectorSites(item), row);
  const categories = knownTags(item.tags);
  return (
    <button
      ref={row}
      type="button"
      onClick={() => onOpen(item.id)}
      className="flex w-full [contain-intrinsic-size:auto_120px] [content-visibility:auto] items-center gap-3 px-4 py-3.5 text-start active:bg-paper/[0.05]"
    >
      {sites.length > 1 ? (
        <FolderTile members={sites} />
      ) : (
        <SiteTile name={item.name} icon={sites[0]?.icon} />
      )}
      <span className="min-w-0 flex-1">
        <span className="block truncate text-base font-medium">{item.name}</span>
        <span className="mt-0.5 block text-sm leading-snug text-paper/55">{item.summary}</span>
        {item.hosts.length > 0 && (
          <span className="mt-0.5 block truncate text-xs text-paper/45">
            {item.hosts.join(", ")}
          </span>
        )}
        <span className="mt-1.5 flex flex-wrap items-center gap-1.5">
          <span
            className={`rounded-full border px-2 py-0.5 text-xs ${
              item.origin === "official" ? "border-accent text-accent" : "border-hair text-paper/60"
            }`}
          >
            {t(libraryOriginKey(item.origin))}
          </span>
          {categories.map((tag) => (
            <span
              key={tag}
              className="rounded-full border border-hair px-2 py-0.5 text-xs text-paper/60"
            >
              {t(TAG_LABELS[tag])}
            </span>
          ))}
        </span>
        <FeedbackLine kind="collector" id={item.id} />
      </span>
      {item.added && <span className="shrink-0 text-sm text-accent">{t("collectors.added")}</span>}
    </button>
  );
});
