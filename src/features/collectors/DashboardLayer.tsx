import { useCallback, useEffect, useMemo, useState } from "react";
import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { useShare } from "../library/shareFlow";
import { library } from "../../shared/ipc";
import { collectors } from "./ipc";
import { CollectorTools } from "./CollectorTools";
import type {
  Cell,
  CollectorItem,
  Column,
  DashboardPage,
  ItemDetail,
  PanelContext,
  PanelResult,
} from "./types";
import { formatInterval, pageOffset, panelSpan, signedDelta, sparklinePath } from "./logic";
import { ItemDetailView } from "./ItemDetailView";

export function DashboardLayer() {
  const id = useApp((state) => state.activeDashboardId);
  const tab = useApp((state) => state.dashboardTabs.find((entry) => entry.id === id));
  const close = useApp((state) => state.closeDashboardTab);
  const openSheet = useApp((state) => state.openSheet);
  const openCollectorAssistant = useApp((state) => state.openCollectorAssistant);
  const openDashboardTab = useApp((state) => state.openDashboardTab);
  const t = useT();
  const [page, setPage] = useState<DashboardPage | null>(null);
  const [collector, setCollector] = useState<CollectorItem | null>(null);
  const [pageId, setPageId] = useState<string | undefined>();
  const [progress, setProgress] = useState<{
    requests: number;
    maxRequests: number;
    records: number;
  } | null>(null);
  const target = useMemo(() => (tab ? { kind: "collector" as const, id: tab.id } : null), [tab]);
  const [item, setItem] = useState<ItemDetail | null>(null);
  const [tools, setTools] = useState<"export" | "sinks" | null>(null);
  const [shareJson, setShareJson] = useState<string | null>(null);
  const [removeConfirm, setRemoveConfirm] = useState(false);
  const { flow, begin, cancel } = useShare();
  const [error, setError] = useState("");
  const refresh = useCallback(async () => {
    if (!tab || !target) return;
    try {
      const [nextPage, nextCollector] = await Promise.all([
        collectors.dashboardPage(target, pageId),
        collectors.get(tab.id),
      ]);
      setPage(nextPage);
      setCollector(nextCollector.item);
      setError("");
    } catch (reason) {
      setError(String(reason));
    }
  }, [tab, target, pageId]);
  useEffect(() => {
    if (!tab) return;
    void Promise.resolve().then(refresh);
    const changed = collectors.onChanged((ids) => {
      if (ids.includes(tab.id)) void refresh();
    });
    const progressListener = collectors.onProgress((event) => {
      if (event.id === tab.id) setProgress(event);
    });
    return () => {
      void changed.then((stop) => stop());
      void progressListener.then((stop) => stop());
    };
  }, [tab, refresh]);
  if (!tab || !target) return null;
  const currentTab = tab;
  const currentTarget = target;
  async function runNow() {
    try {
      setError("");
      await collectors.run(currentTab.id);
    } catch (reason) {
      setError(String(reason));
    }
  }
  async function openItem(key: string) {
    try {
      setError("");
      setItem(await collectors.itemDetail(currentTarget, key));
    } catch (reason) {
      setError(String(reason));
    }
  }
  async function changePanel(panelId: string, ctx: PanelContext) {
    try {
      const result = await collectors.dashboardPanel(currentTarget, panelId, ctx);
      setPage(
        (current) =>
          current && {
            ...current,
            panels: current.panels.map((panel) =>
              panel.id === panelId ? { ...panel, result } : panel,
            ),
          },
      );
    } catch (reason) {
      setError(String(reason));
    }
  }
  const overflowItems = [
    { label: t("collectors.widgets"), action: () => openSheet("collector-widgets") },
    { label: t("collectors.export"), action: () => setTools("export") },
    { label: t("collectors.sinks"), action: () => setTools("sinks") },
    {
      label: t("collectors.share"),
      action: () =>
        void collectors
          .sharePreview(tab.id)
          .then(setShareJson)
          .catch((reason: unknown) => setError(String(reason))),
    },
    { label: t("collectors.editAssistant"), action: () => openCollectorAssistant(tab.id) },
    {
      label: t("collectors.fork"),
      action: () =>
        void collectors
          .fork(tab.id)
          .then((forked) => openDashboardTab(forked.id, `${tab.name} copy`))
          .catch((reason: unknown) => setError(String(reason))),
    },
    {
      label: t("collectors.clearData"),
      action: () =>
        void collectors
          .clearData(tab.id)
          .then(refresh)
          .catch((reason: unknown) => setError(String(reason))),
    },
    { label: t("collectors.remove"), action: () => setRemoveConfirm(true) },
  ];
  return (
    <section className="pointer-events-auto absolute inset-0 z-20 flex flex-col overflow-auto bg-paper text-ink">
      <header className="sticky top-0 z-10 space-y-2 border-b border-hair bg-paper/95 px-4 py-2 backdrop-blur">
        <div className="flex min-h-11 items-center gap-2">
          <h1 className="min-w-0 flex-1 truncate font-semibold">{tab.name}</h1>
          <span className="shrink-0 rounded-full border border-hair px-3 py-1 text-xs">
            {collector?.paused
              ? t("collectors.statusBroken")
              : collector?.running
                ? t("collectors.statusRunning", {
                    requests: progress?.requests ?? 0,
                    maxRequests: progress?.maxRequests ?? collector.maxRequests,
                  })
                : (collector?.lastStatus ?? t("collectors.statusOff"))}
          </span>
          <button
            aria-label={t("collectors.close")}
            className="min-h-11 shrink-0 rounded-xl px-3"
            onClick={() => close(tab.id)}
          >
            {t("collectors.close")}
          </button>
        </div>
        <div className="flex flex-wrap items-center gap-1">
          <button
            className="min-h-11 rounded-xl bg-accent px-3 text-on-accent"
            onClick={() => void runNow()}
          >
            {t("collectors.runNow")}
          </button>
          <label className="flex min-h-11 items-center gap-1 rounded-xl border border-hair px-2 text-sm">
            {t("collectors.interval")}
            <select
              aria-label={t("collectors.interval")}
              className="collector-select min-h-9 rounded-lg bg-paper px-2 text-ink"
              value={collector?.intervalMinutes ?? 15}
              onChange={(event) =>
                void collectors
                  .setInterval(tab.id, Number(event.target.value))
                  .then(refresh)
                  .catch((reason: unknown) => setError(String(reason)))
              }
            >
              {[15, 30, 60, 120, 180, 300, 360, 720, 1440, 2880, 10080]
                .filter((minutes) => minutes >= (collector?.minMinutes ?? 15))
                .map((minutes) => (
                  <option key={minutes} value={minutes}>
                    {formatInterval(minutes)}
                  </option>
                ))}
            </select>
          </label>
          <label className="flex min-h-11 items-center gap-1 px-1">
            <input
              type="checkbox"
              checked={collector?.enabled ?? false}
              onChange={(event) =>
                void collectors
                  .setEnabled(tab.id, event.target.checked)
                  .then(refresh)
                  .catch((reason: unknown) => setError(String(reason)))
              }
            />
            {t("collectors.enable")}
          </label>
          <details className="relative">
            <summary className="flex min-h-11 cursor-pointer items-center rounded-xl border border-hair px-2">
              {t("collectors.more")}
            </summary>
            <div className="absolute right-0 z-20 mt-1 min-w-48 rounded-xl border border-hair bg-paper p-2 shadow-xl">
              {overflowItems.map((entry) => (
                <button
                  key={entry.label}
                  className="min-h-11 w-full rounded-lg px-3 text-left"
                  onClick={entry.action}
                >
                  {entry.label}
                </button>
              ))}
            </div>
          </details>
        </div>
      </header>
      {error && (
        <p role="alert" className="p-4 text-danger">
          {error}
        </p>
      )}
      {page && (
        <main
          className="mx-auto w-full max-w-6xl space-y-4 p-4"
          style={{ containerType: "inline-size" }}
        >
          <nav
            aria-label={t("collectors.dashboardTabs")}
            className="chip-row flex flex-nowrap gap-2 overflow-x-auto pb-1"
          >
            {page.pages.map((entry) => (
              <button
                key={entry.id}
                onClick={() => setPageId(entry.id)}
                aria-current={page.page.id === entry.id ? "page" : undefined}
                className={`min-h-11 shrink-0 rounded-full px-4 ${page.page.id === entry.id ? "bg-accent text-on-accent" : "border border-hair"}`}
              >
                {entry.title}
              </button>
            ))}
          </nav>
          <div className="collector-panel-grid grid grid-cols-12 gap-3">
            {page.panels.map(({ id: panelId, span, hint, result }) => (
              <article
                key={panelId}
                data-stat-tile={result.type === "stat" && span <= 4}
                style={{ gridColumn: `span ${panelSpan(span, false)}` }}
                className="min-w-0 rounded-2xl border border-hair bg-ink/[.025] p-4"
              >
                <Panel
                  result={result}
                  onItem={(key) => void openItem(key)}
                  onTableChange={(ctx) => void changePanel(panelId, ctx)}
                />
                {hint && <p className="mt-2 text-xs text-ink/65">{hint}</p>}
              </article>
            ))}
          </div>
        </main>
      )}
      {item && (
        <ItemDetailView
          item={item}
          onClose={() => setItem(null)}
          onWatch={() =>
            void collectors
              .itemWatch(item.collectorId, item.key, !item.watched)
              .then(() => openItem(item.key))
              .catch((reason: unknown) => setError(String(reason)))
          }
        />
      )}
      {tools && (
        <CollectorTools collectorId={tab.id} initialPanel={tools} onClose={() => setTools(null)} />
      )}
      {shareJson && (
        <section
          role="dialog"
          aria-modal="true"
          aria-label={t("collectors.share")}
          className="absolute inset-0 z-40 overflow-auto bg-paper p-4 text-ink"
        >
          <div className="mx-auto max-w-2xl space-y-3 rounded-2xl border border-hair p-4">
            <h2 className="font-semibold">{t("collectors.share")}</h2>
            <p>{t("collectors.shareDisclosure")}</p>
            <pre className="max-h-56 overflow-auto whitespace-pre-wrap rounded-xl bg-ink/[.04] p-3 text-xs">
              {shareJson}
            </pre>
            <button
              className="min-h-11 rounded-xl bg-accent px-4 text-on-accent"
              onClick={() => begin(() => collectors.shareStart(shareJson))}
            >
              {t("collectors.shareStart")}
            </button>
            <p aria-live="polite">
              {flow.phase === "polling"
                ? t("collectors.sharePending")
                : flow.phase === "done"
                  ? (flow.prUrl ?? t("collectors.shareDone"))
                  : flow.phase === "failed"
                    ? (flow.error ?? flow.errorCode ?? "")
                    : flow.phase === "refused"
                      ? flow.message
                      : ""}
            </p>
            <button
              className="min-h-11 rounded-xl border border-hair px-4"
              onClick={() => {
                cancel();
                setShareJson(null);
              }}
            >
              {t("common.cancel")}
            </button>
          </div>
        </section>
      )}
      {removeConfirm && (
        <section
          role="alertdialog"
          aria-modal="true"
          className="absolute inset-0 z-40 grid place-items-center bg-ink/40 p-4"
        >
          <div className="max-w-md rounded-2xl bg-paper p-5 text-ink">
            <h2 className="font-semibold">{t("collectors.removeConfirm", { name: tab.name })}</h2>
            <div className="mt-4 flex gap-2">
              <button
                className="min-h-11 rounded-xl bg-danger px-4 text-white"
                onClick={() =>
                  void collectors
                    .remove(tab.id)
                    .then(() => close(tab.id))
                    .catch((reason: unknown) => setError(String(reason)))
                }
              >
                {t("common.remove")}
              </button>
              <button
                className="min-h-11 rounded-xl border border-hair px-4"
                onClick={() => setRemoveConfirm(false)}
              >
                {t("common.cancel")}
              </button>
            </div>
          </div>
        </section>
      )}
    </section>
  );
}

export function Panel({
  result,
  onItem,
  onTableChange,
}: {
  result: PanelResult;
  onItem: (key: string) => void;
  onTableChange: (context: PanelContext) => void;
}) {
  const t = useT();
  const [search, setSearch] = useState("");
  const [offset, setOffset] = useState(0);
  const sort = result.type === "table" ? (result.sort ?? undefined) : undefined;
  const [facets, setFacets] = useState<Record<string, string>>({});
  if (result.type === "error")
    return (
      <div role="alert">
        <h2 className="font-medium">{result.title}</h2>
        <p>{result.message}</p>
      </div>
    );
  if (result.type === "text")
    return (
      <div>
        <h2 className="font-medium">{result.title}</h2>
        <p className="whitespace-pre-wrap">{result.body}</p>
      </div>
    );
  if (result.type === "info")
    return (
      <div>
        <h2 className="font-medium">{result.title}</h2>
        <dl className="mt-3 grid grid-cols-2 gap-2">
          {result.rows.map((row) => (
            <div key={row.label}>
              <dt className="text-xs text-ink/60">{row.label}</dt>
              <dd>{row.value}</dd>
            </div>
          ))}
        </dl>
      </div>
    );
  if (result.type === "stat")
    return (
      <div>
        <h2 className="font-medium">{result.title}</h2>
        <p className="mt-2 text-2xl font-semibold sm:text-3xl">{result.value ?? "—"}</p>
        {result.delta ? (
          <p
            className={`text-sm ${result.delta.tone === "good" ? "text-green-700" : result.delta.tone === "bad" ? "text-red-700" : "text-ink/75"}`}
          >
            {signedDelta(result.delta.text, result.delta.tone)} {t("collectors.vsPreviousRun")}
          </p>
        ) : result.label && result.label !== result.title ? (
          <p className="text-sm">{result.label}</p>
        ) : null}
        <Spark values={result.spark} />
      </div>
    );
  if (result.type === "chart") return <ChartPanel result={result} />;
  if (result.type === "bars") {
    const maxValue = Math.max(...result.rows.map((row) => row.value), 1);
    return (
      <div>
        <h2 className="font-medium">{result.title}</h2>
        <ul className="mt-3 space-y-3">
          {result.rows.map((row) => (
            <li key={row.label} className="min-w-0">
              <div className="flex min-w-0 items-center justify-between gap-3 text-sm">
                <span className="min-w-0 truncate" title={row.label}>
                  {row.label}
                </span>
                <span className="shrink-0 tabular-nums">
                  {row.text}
                  {row.text !== String(row.count) && (
                    <span className="text-ink/70"> · {row.count}</span>
                  )}
                </span>
              </div>
              <div className="mt-1 h-2 rounded bg-accent/30">
                <div
                  className="h-2 rounded bg-accent"
                  style={{ width: `${Math.max(0, (row.value / maxValue) * 100)}%` }}
                />
              </div>
            </li>
          ))}
        </ul>
      </div>
    );
  }
  if (result.type === "histogram") {
    const maxCount = Math.max(...result.bins.map((bin) => bin.count), 1);
    const edge = (value: number) =>
      `${new Intl.NumberFormat(undefined, { maximumFractionDigits: 0 }).format(value)}${result.unit ? ` ${result.unit}` : ""}`;
    return (
      <div>
        <h2 className="font-medium">{result.title}</h2>
        <div
          className="mt-4 flex h-36 items-end gap-1 border-b border-hair"
          role="img"
          aria-label={result.title}
        >
          {result.bins.map((bin, index) => (
            <div
              key={index}
              title={`${edge(bin.from)}–${edge(bin.to)}: ${bin.count}`}
              className="flex h-full min-w-0 flex-1 flex-col justify-end"
            >
              <span className="mb-1 text-center text-xs tabular-nums">{bin.count}</span>
              <div
                className="min-h-1 w-full rounded-t bg-accent/80"
                style={{ height: `${(bin.count / maxCount) * 76}%` }}
              />
            </div>
          ))}
        </div>
        {result.bins.length > 0 && (
          <div className="mt-2 flex justify-between gap-3 text-xs font-medium tabular-nums">
            <span className="min-w-0 truncate" title={edge(result.bins[0].from)}>
              {edge(result.bins[0].from)}
            </span>
            <span
              className="min-w-0 truncate text-right"
              title={edge(result.bins[result.bins.length - 1].to)}
            >
              {edge(result.bins[result.bins.length - 1].to)}
            </span>
          </div>
        )}
      </div>
    );
  }
  if (result.type === "table") {
    const imageIndex = result.columns.findIndex((column) => column.kind === "image");
    const nameIndex = result.columns.findIndex((column) => column.kind === "text");
    const priceIndex = result.columns.findIndex(
      (column) => column.kind === "money" || column.kind === "number",
    );
    const trendIndex = result.columns.findIndex((column) => column.kind === "trend");
    const changeIndex = result.columns.findIndex((column) => column.kind === "change");
    const changeSort = (field: string) => {
      const next = {
        field,
        dir: sort?.field === field && sort.dir === "asc" ? ("desc" as const) : ("asc" as const),
      };
      onTableChange({ search, facets, offset, sort: next });
    };
    return (
      <div className="min-w-0">
        <h2 className="font-medium">{result.title}</h2>
        {result.searchable && (
          <input
            aria-label={t("collectors.tableSearch")}
            placeholder={t("collectors.tableSearch")}
            className="my-2 min-h-11 w-full rounded-lg border border-hair bg-transparent px-3"
            value={search}
            onChange={(event) => {
              const value = event.target.value;
              setSearch(value);
              setOffset(0);
              onTableChange({ search: value, offset: 0, sort, facets });
            }}
          />
        )}
        <div className="flex flex-wrap gap-2">
          {result.facets.map((facet) => (
            <label key={facet.field} className="flex min-h-11 items-center gap-2 text-sm">
              {facet.label}
              <select
                aria-label={facet.label}
                className="collector-select min-h-11 max-w-full rounded-xl border border-hair bg-paper px-3 py-2.5 text-ink"
                value={facets[facet.field] ?? ""}
                onChange={(event) => {
                  const next = { ...facets, [facet.field]: event.target.value };
                  setFacets(next);
                  setOffset(0);
                  onTableChange({ search, sort, offset: 0, facets: next });
                }}
              >
                <option value="">{t("collectors.all")}</option>
                {facet.options.map((option) => (
                  <option key={option.value} value={option.value}>
                    {option.value} ({option.count})
                  </option>
                ))}
              </select>
            </label>
          ))}
        </div>
        <div className="mt-2 flex gap-2 sm:hidden">
          <select
            aria-label={t("collectors.sortBy")}
            className="collector-select min-h-11 min-w-0 flex-1 rounded-xl border border-hair bg-paper px-3 py-2.5 text-ink"
            value={sort?.field ?? ""}
            onChange={(event) => event.target.value && changeSort(event.target.value)}
          >
            <option value="">{t("collectors.sortBy")}</option>
            {result.columns
              .filter((column) => column.sortable && column.field)
              .map((column) => (
                <option key={column.field ?? column.label} value={column.field ?? ""}>
                  {column.label}
                </option>
              ))}
          </select>
          {sort && (
            <button
              className="min-h-11 rounded-lg border border-hair px-3"
              aria-label={
                sort.dir === "asc" ? t("collectors.sortDescending") : t("collectors.sortAscending")
              }
              onClick={() =>
                onTableChange({
                  search,
                  facets,
                  offset,
                  sort: { ...sort, dir: sort.dir === "asc" ? "desc" : "asc" },
                })
              }
            >
              {sort.dir === "asc" ? "↑" : "↓"}
            </button>
          )}
        </div>
        <table className="mt-3 hidden min-w-full text-left text-sm sm:table">
          <thead>
            <tr>
              {result.columns.map((column, index) => (
                <th className="p-2" key={index}>
                  {column.sortable ? (
                    <button
                      className="min-h-11 underline"
                      onClick={() => column.field && changeSort(column.field)}
                    >
                      {column.label}
                      {sort?.field === column.field ? (sort.dir === "asc" ? " ↑" : " ↓") : ""}
                    </button>
                  ) : (
                    column.label
                  )}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {result.rows.map((row) => (
              <tr
                key={row.key}
                tabIndex={0}
                role="button"
                aria-label={`${t("collectors.openItemPage")}: ${row.key}`}
                onClick={() => onItem(row.key)}
                onKeyDown={(event) => {
                  if (event.key === "Enter" || event.key === " ") {
                    event.preventDefault();
                    onItem(row.key);
                  }
                }}
                className="border-t border-hair focus-visible:outline focus-visible:outline-accent"
              >
                {row.cells.map((cell, index) => (
                  <td
                    className={`max-w-64 p-2 ${result.columns[index]?.align === "end" ? "text-right" : "text-left"}`}
                    key={index}
                  >
                    {renderCell(cell, result.columns[index])}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
        <ul className="mt-3 divide-y divide-hair sm:hidden">
          {result.rows.map((row) => (
            <li key={row.key}>
              <button
                className="flex min-h-16 w-full min-w-0 items-center gap-3 py-2 text-left"
                aria-label={`${t("collectors.openItemPage")}: ${row.key}`}
                onClick={() => onItem(row.key)}
              >
                {imageIndex >= 0 && typeof row.cells[imageIndex] === "string" && (
                  <img
                    src={row.cells[imageIndex]}
                    alt=""
                    className="h-12 w-12 shrink-0 rounded-lg object-cover"
                  />
                )}
                <span className="min-w-0 flex-1">
                  <strong className="block truncate">
                    {String(row.cells[nameIndex >= 0 ? nameIndex : 0] ?? row.key)}
                  </strong>
                  <span className="flex min-w-0 flex-wrap items-center gap-2 text-sm">
                    {priceIndex >= 0 && (
                      <span className="font-medium">
                        {renderCell(row.cells[priceIndex], result.columns[priceIndex])}
                      </span>
                    )}
                    {trendIndex >= 0 && (
                      <span>
                        {renderCell(row.cells[trendIndex], result.columns[trendIndex], true)}
                      </span>
                    )}
                    {changeIndex >= 0 && row.cells[changeIndex] != null && (
                      <span className="rounded-full border border-hair px-2 py-0.5 text-xs">
                        {renderCell(row.cells[changeIndex], result.columns[changeIndex])}
                      </span>
                    )}
                  </span>
                </span>
              </button>
            </li>
          ))}
        </ul>
        <div className="mt-2 flex flex-wrap items-center justify-between gap-2">
          <span className="text-sm">{t("collectors.totalItems", { count: result.total })}</span>
          <div className="flex gap-2">
            <button
              className="min-h-11 rounded-lg border border-hair px-3 disabled:opacity-50"
              disabled={offset <= 0}
              onClick={() => {
                const next = pageOffset(offset, result.pageSize, -1);
                setOffset(next);
                onTableChange({ search, facets, sort, offset: next });
              }}
            >
              {t("collectors.pagePrevious")}
            </button>
            <button
              className="min-h-11 rounded-lg border border-hair px-3 disabled:opacity-50"
              disabled={offset + result.pageSize >= result.total}
              onClick={() => {
                const next = pageOffset(offset, result.pageSize, 1);
                setOffset(next);
                onTableChange({ search, facets, sort, offset: next });
              }}
            >
              {t("collectors.pageNext")}
            </button>
          </div>
        </div>
      </div>
    );
  }
  if (result.type === "events")
    return (
      <div>
        <h2 className="font-medium">{result.title}</h2>
        <ul className="mt-2 divide-y divide-hair">
          {result.rows.map((row) => (
            <li key={row.key} className="py-2">
              <button
                className="flex min-h-11 items-center gap-3 text-left"
                onClick={() => onItem(row.key)}
              >
                {row.image && (
                  <img src={row.image} alt="" className="h-10 w-10 rounded object-cover" />
                )}
                <span>
                  <strong>{row.title}</strong>
                  <span
                    className={`ml-2 text-sm ${row.tone === "good" ? "text-green-700" : row.tone === "bad" ? "text-red-700" : "text-ink/75"}`}
                  >
                    {signedDelta(row.deltaText ?? "", row.tone)}
                  </span>
                  <span className="block text-xs">
                    {row.kind} {row.field} · {row.old ?? "—"} → {row.new ?? "—"} ·{" "}
                    {new Date(row.at * 1000).toLocaleString()}
                  </span>
                </span>
              </button>
            </li>
          ))}
          {result.rows.length === 0 && (
            <li className="list-none py-4 text-sm text-ink/75">{t("collectors.empty.events")}</li>
          )}
        </ul>
      </div>
    );
  if (result.type === "ranking")
    return (
      <div>
        <h2 className="font-medium">{result.title}</h2>
        <ol className="mt-2 divide-y divide-hair">
          {result.rows.map((row, index) => (
            <li key={row.key} className="py-2">
              <button
                className="flex min-h-14 w-full min-w-0 items-start gap-2 text-left"
                onClick={() => onItem(row.key)}
              >
                <span className="mt-1 shrink-0" aria-hidden="true">
                  {index + 1}.
                </span>
                {row.image ? (
                  <img src={row.image} alt="" className="h-10 w-10 shrink-0 rounded object-cover" />
                ) : (
                  <span aria-hidden="true" className="h-10 w-10 shrink-0" />
                )}
                <span className="min-w-0 flex-1">
                  <strong className="line-clamp-2 block text-sm leading-5">{row.title}</strong>
                  <span className="mt-1 block text-xs">
                    {row.value} · {t("collectors.rankingWas", { value: row.from })}
                  </span>
                </span>
                <span
                  className={`mt-0.5 shrink-0 rounded-full border border-hair px-2 py-1 text-xs ${row.tone === "good" ? "text-green-700" : row.tone === "bad" ? "text-red-700" : "text-ink/75"}`}
                >
                  {signedDelta(row.deltaText, row.tone)}
                </span>
              </button>
            </li>
          ))}
          {result.rows.length === 0 && (
            <li className="list-none py-4 text-sm text-ink/75">{t("collectors.empty.ranking")}</li>
          )}
        </ol>
      </div>
    );
  if (result.type === "runs")
    return (
      <div>
        <h2 className="font-medium">{result.title}</h2>
        <ul>
          {result.rows.map((row, index) => (
            <li key={`${row.at}-${index}`} className="border-b border-hair py-2">
              <strong>
                {new Date(row.at * 1000).toLocaleString()} · {row.status}
              </strong>
              <p className="text-sm">
                {row.requests} requests · {row.records} records · {row.new} new · {row.changed}{" "}
                changed · {row.gone} gone · {Math.round(row.durationMs / 1000)} s
              </p>
              {row.error && <p className="text-sm text-danger">{row.error}</p>}
            </li>
          ))}
        </ul>
      </div>
    );
  return null;
}
function ChartPanel({ result }: { result: Extract<PanelResult, { type: "chart" }> }) {
  const [selected, setSelected] = useState<{ label: string; at: number; value: number } | null>(
    null,
  );
  const colors = ["text-accent", "text-green-700", "text-indigo-700", "text-amber-700"];
  const values = result.series.flatMap((series) => series.points.map((point) => point[1]));
  const minValue = Math.min(...values);
  const maxValue = Math.max(...values);
  const min = Number.isFinite(minValue) ? minValue : 0;
  const max = Number.isFinite(maxValue) ? maxValue : 0;
  const allDates = result.series.flatMap((series) => series.points.map((point) => point[0]));
  const firstAt = Math.min(...allDates);
  const lastAt = Math.max(...allDates);
  const formatValue = (value: number) =>
    `${new Intl.NumberFormat(undefined, { maximumFractionDigits: 2 }).format(value)}${result.unit ? ` ${result.unit}` : ""}`;
  const choose = (label: string, at: number, value: number) => setSelected({ label, at, value });
  return (
    <div className="min-w-0">
      <h2 className="font-medium">{result.title}</h2>
      {result.series.length > 1 && (
        <ul className="mt-2 flex flex-wrap gap-x-4 gap-y-1 text-xs">
          {result.series.map((series, index) => (
            <li
              key={series.label}
              className={`flex items-center gap-1.5 ${colors[index % colors.length]}`}
            >
              <span aria-hidden="true" className="h-2 w-2 rounded-full bg-current" />
              <span className="text-ink">{series.label}</span>
            </li>
          ))}
        </ul>
      )}
      <svg
        viewBox="0 0 320 116"
        className="mt-2 h-36 w-full"
        role="img"
        aria-label={`${result.title}, ${result.series.length} series from ${Number.isFinite(firstAt) ? new Date(firstAt * 1000).toLocaleDateString() : "—"} to ${Number.isFinite(lastAt) ? new Date(lastAt * 1000).toLocaleDateString() : "—"}`}
      >
        <text x="0" y="12" fontSize="11" fill="currentColor">
          {formatValue(max)}
        </text>
        <text x="0" y="80" fontSize="11" fill="currentColor">
          {formatValue(min)}
        </text>
        {result.series.map((series, seriesIndex) => {
          const points = scaleSeries(series.points, 278, 66, min, max, firstAt, lastAt).map(
            (point) => ({
              ...point,
              x: point.x + 40,
              y: point.y + 8,
            }),
          );
          const path = points
            .map((point, index) => `${index ? "L" : "M"}${point.x},${point.y}`)
            .join(" ");
          const barWidth = Math.max(2, 278 / Math.max(points.length, 1) - 2);
          return (
            <g key={series.label} className={colors[seriesIndex % colors.length]}>
              {result.kind === "bar" ? (
                points.map((point, index) => (
                  <rect
                    key={index}
                    x={point.x - barWidth / 2}
                    y={point.y}
                    width={barWidth}
                    height={74 - point.y}
                    fill="currentColor"
                    opacity=".8"
                    tabIndex={0}
                    role="button"
                    aria-label={`${new Date(point.at * 1000).toLocaleString()}: ${formatValue(point.value)}`}
                    onFocus={() => choose(series.label, point.at, point.value)}
                    onPointerEnter={() => choose(series.label, point.at, point.value)}
                    onClick={() => choose(series.label, point.at, point.value)}
                  >
                    <title>{`${new Date(point.at * 1000).toLocaleString()}: ${formatValue(point.value)}`}</title>
                  </rect>
                ))
              ) : (
                <>
                  {points.length > 1 && (
                    <path
                      d={
                        result.kind === "area"
                          ? `${path} L ${points.at(-1)?.x ?? 318},74 L ${points[0]?.x ?? 40},74 Z`
                          : path
                      }
                      fill={result.kind === "area" ? "currentColor" : "none"}
                      fillOpacity=".16"
                      stroke={result.kind === "line" ? "currentColor" : "none"}
                      strokeWidth="2.5"
                    />
                  )}
                  {points.map((point, index) => (
                    <circle
                      key={index}
                      cx={point.x}
                      cy={point.y}
                      r={points.length === 1 ? 4 : 3}
                      fill="currentColor"
                      tabIndex={0}
                      role="button"
                      aria-label={`${new Date(point.at * 1000).toLocaleString()}: ${formatValue(point.value)}`}
                      onFocus={() => choose(series.label, point.at, point.value)}
                      onPointerEnter={() => choose(series.label, point.at, point.value)}
                      onClick={() => choose(series.label, point.at, point.value)}
                    >
                      <title>{`${new Date(point.at * 1000).toLocaleString()}: ${formatValue(point.value)}`}</title>
                    </circle>
                  ))}
                </>
              )}
            </g>
          );
        })}
        <text x="40" y="105" fontSize="11" fill="currentColor">
          {Number.isFinite(firstAt) ? new Date(firstAt * 1000).toLocaleDateString() : ""}
        </text>
        <text x="318" y="105" textAnchor="end" fontSize="11" fill="currentColor">
          {Number.isFinite(lastAt) ? new Date(lastAt * 1000).toLocaleDateString() : ""}
        </text>
      </svg>
      {selected && (
        <p aria-live="polite" className="text-sm">
          {selected.label} · {new Date(selected.at * 1000).toLocaleString()} ·{" "}
          {formatValue(selected.value)}
        </p>
      )}
    </div>
  );
}
function scaleSeries(
  points: [number, number][],
  width: number,
  height: number,
  minValue: number,
  maxValue: number,
  minTime: number,
  maxTime: number,
) {
  if (!points.length) return [];
  return points.map(([at, value], index) => ({
    at,
    value,
    x:
      maxTime === minTime
        ? (index * width) / Math.max(points.length - 1, 1)
        : ((at - minTime) / (maxTime - minTime)) * width,
    y: height - ((value - minValue) / (maxValue - minValue || 1)) * height,
  }));
}
function Spark({ values, compact = false }: { values: number[]; compact?: boolean }) {
  const t = useT();
  return (
    <svg
      viewBox="0 0 100 32"
      className={`${compact ? "h-4 w-14" : "h-8 w-24"} shrink-0 text-accent`}
      role="img"
      aria-label={t("collectors.trend", { count: values.length })}
    >
      <path d={sparklinePath(values)} fill="none" stroke="currentColor" strokeWidth="2" />
      {values.length === 1 && <circle cx="50" cy="16" r="2.5" fill="currentColor" />}
    </svg>
  );
}
function renderCell(cell: Cell, column: Column | undefined, compact = false) {
  if (cell == null) return "—";
  if (Array.isArray(cell)) return <Spark values={cell} compact={compact} />;
  if (typeof cell === "object")
    return (
      <span
        className={
          cell.tone === "good"
            ? "text-green-700"
            : cell.tone === "bad"
              ? "text-red-700"
              : "text-ink/70"
        }
      >
        {signedDelta(cell.abs, cell.tone)} {cell.pct}
      </span>
    );
  if (typeof cell === "string" && column?.kind === "image")
    return <img src={cell} alt="" className="h-12 w-12 rounded object-cover" />;
  if (typeof cell === "string" && column?.kind === "link")
    return (
      <button
        className="min-h-11 underline"
        onClick={(event) => {
          event.stopPropagation();
          void library.openExternal(cell).catch(() => undefined);
        }}
      >
        {cell}
      </button>
    );
  if (typeof cell === "number" && column?.kind === "date")
    return new Date(cell * 1000).toLocaleString();
  return String(cell);
}
