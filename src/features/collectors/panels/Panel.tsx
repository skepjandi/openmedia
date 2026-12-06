import { useState } from "react";
import { selectLocale, useApp } from "../../../app/store";
import { useT } from "../../../i18n/useT";
import { library } from "../../../shared/ipc";
import type { Cell, Column, PanelContext, PanelResult } from "../types";
import {
  chartTicks,
  groupEventsByDay,
  pageOffset,
  relativeTimeLabel,
  scaleChartPoints,
  signedDelta,
  sparklinePath,
  statDeltaParts,
  statValueClass,
} from "../logic";
import { Delta } from "../ui/Delta";
import { EventMark } from "../ui/EventMark";
import { Sparkline } from "../ui/Sparkline";
import { PanelSkeleton } from "../ui/Skeleton";

export function Panel({
  result,
  onItem,
  onTableChange,
  onRetry,
  loading = false,
}: {
  result: PanelResult;
  onItem: (key: string) => void;
  onTableChange: (context: PanelContext) => void;
  onRetry?: () => void;
  loading?: boolean;
}) {
  const t = useT();
  const locale = useApp(selectLocale);
  const [search, setSearch] = useState("");
  const [offset, setOffset] = useState(0);
  const sort = result.type === "table" ? (result.sort ?? undefined) : undefined;
  const [facets, setFacets] = useState<Record<string, string>>({});
  const rankingHasImages =
    result.type === "ranking" && result.rows.some((entry) => Boolean(entry.image));
  if (loading) return <PanelSkeleton />;
  if (result.type === "error")
    return (
      <div role="alert" className="space-y-2">
        <h2 className="font-medium">{result.title}</h2>
        <p className="text-sm text-paper/75">{result.message}</p>
        {onRetry && (
          <button
            type="button"
            className="min-h-11 rounded-xl border border-hair px-3 text-sm font-medium hover:bg-ink/[.06] focus-visible:outline-2 focus-visible:outline-accent"
            onClick={onRetry}
          >
            {t("common.retry")}
          </button>
        )}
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
              <dt className="text-xs text-paper/60">{row.label}</dt>
              <dd>{row.value}</dd>
            </div>
          ))}
        </dl>
      </div>
    );
  if (result.type === "stat") {
    const delta = result.delta ? statDeltaParts(result.delta.text) : null;
    return (
      <div className="flex h-full min-w-0 flex-col">
        <h2 className="break-words text-sm font-medium leading-5 text-paper/65">{result.title}</h2>
        <p
          className={`mt-1 min-w-0 whitespace-nowrap font-semibold leading-tight ${statValueClass(result.value ?? "—")}`}
        >
          {result.value ?? "—"}
        </p>
        {delta && result.delta && (
          <div
            className="mt-1 min-w-0"
            title={`${result.delta.text} · ${t("collectors.vsPreviousRun")}`}
          >
            <Delta
              text={delta.change}
              tone={result.delta.tone}
              className="max-w-full whitespace-nowrap rounded-full border border-hair bg-paper/[.05] px-2 py-1 text-xs"
            />
            {delta.amount && <p className="mt-1 truncate text-xs text-paper/65">{delta.amount}</p>}
          </div>
        )}
        {!result.delta && (
          <p className="mt-1 text-xs text-paper/65">
            {result.label && result.label !== result.title
              ? result.label
              : t("collectors.noChange")}
          </p>
        )}
        <Sparkline values={result.spark} label={result.title} className="mt-2 h-5 w-full" />
      </div>
    );
  }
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
                <span className="shrink-0">
                  {row.text}
                  {row.text !== String(row.count) && (
                    <span className="text-paper/65">
                      {" "}
                      · {t("collectors.totalItems", { count: row.count })}
                    </span>
                  )}
                </span>
              </div>
              <div className="mt-1 h-[6px] rounded-full bg-accent/20">
                <div
                  className="h-[6px] rounded-full bg-accent/85"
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
      `${new Intl.NumberFormat(locale, { maximumFractionDigits: 0 }).format(value)}${result.unit ? ` ${result.unit}` : ""}`;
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
              {bin.count > 0 && <span className="mb-1 text-center text-xs">{bin.count}</span>}
              <div
                className="min-h-1 w-full rounded-t bg-accent/80"
                style={{ height: `${(bin.count / maxCount) * 76}%` }}
              />
            </div>
          ))}
        </div>
        {result.bins.length > 0 && (
          <div className="mt-2 flex justify-between gap-3 text-xs font-medium">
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
    const visibleRows =
      result.rows.length > result.pageSize
        ? result.rows.slice(offset, offset + result.pageSize)
        : result.rows;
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
          <label className="sticky top-[52px] z-[1] my-2 flex min-h-11 items-center gap-2 rounded-xl border border-hair bg-ink px-3">
            <svg viewBox="0 0 24 24" className="h-4 w-4 shrink-0 text-paper/60" aria-hidden="true">
              <circle
                cx="10.8"
                cy="10.8"
                r="6.3"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.8"
              />
              <path
                d="m15.5 15.5 4.2 4.2"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.8"
                strokeLinecap="round"
              />
            </svg>
            <input
              aria-label={t("collectors.tableSearch")}
              placeholder={t("collectors.tableSearch")}
              className="min-w-0 flex-1 bg-transparent outline-none"
              value={search}
              onChange={(event) => {
                const value = event.target.value;
                setSearch(value);
                setOffset(0);
                onTableChange({ search: value, offset: 0, sort, facets });
              }}
            />
          </label>
        )}
        <div className="collector-facets chip-row flex w-full gap-3 overflow-x-auto whitespace-nowrap pb-1">
          {result.facets.map((facet) => (
            <fieldset
              key={facet.field}
              className="flex min-w-0 shrink-0 items-center gap-1.5 border-0 p-0"
            >
              <legend className="sr-only">{facet.label}</legend>
              <span className="shrink-0 text-xs text-paper/65">{facet.label}</span>
              <button
                type="button"
                aria-label={`${facet.label}: ${t("collectors.all")}`}
                aria-pressed={!facets[facet.field]}
                className={`min-h-11 shrink-0 rounded-full px-3 text-xs ${!facets[facet.field] ? "bg-accent text-on-accent" : "border border-hair"}`}
                onClick={() => {
                  const next = { ...facets, [facet.field]: "" };
                  setFacets(next);
                  setOffset(0);
                  onTableChange({ search, sort, offset: 0, facets: next });
                }}
              >
                {t("collectors.all")}
              </button>
              {facet.options.map((option) => (
                <button
                  type="button"
                  key={option.value}
                  aria-label={`${facet.label}: ${option.value} (${option.count})`}
                  aria-pressed={facets[facet.field] === option.value}
                  className={`min-h-11 shrink-0 rounded-full px-3 text-xs ${facets[facet.field] === option.value ? "bg-accent text-on-accent" : "border border-hair"}`}
                  onClick={() => {
                    const next = { ...facets, [facet.field]: option.value };
                    setFacets(next);
                    setOffset(0);
                    onTableChange({ search, sort, offset: 0, facets: next });
                  }}
                >
                  {option.value} <span className="opacity-75">{option.count}</span>
                </button>
              ))}
            </fieldset>
          ))}
        </div>
        <div className="relative mt-2 flex gap-2 sm:hidden">
          <details className="relative min-w-0 flex-1">
            <summary className="flex min-h-11 cursor-pointer list-none items-center justify-between gap-2 rounded-xl border border-hair bg-ink px-3 text-sm focus-visible:outline-2 focus-visible:outline-accent">
              <span className="truncate">
                {t("collectors.sortBy")}:{" "}
                {result.columns.find((column) => column.field === sort?.field)?.label ??
                  result.columns.find((column) => column.sortable && column.field)?.label}
              </span>
              <svg
                viewBox="0 0 24 24"
                className="h-4 w-4 shrink-0 text-paper/65"
                aria-hidden="true"
              >
                <path
                  d="M4 7h16M7 12h10m-7 5h4"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="1.8"
                  strokeLinecap="round"
                />
              </svg>
            </summary>
            <div className="absolute left-0 right-0 z-20 mt-1 max-h-64 overflow-y-auto rounded-xl border border-hair bg-ink p-1 shadow-lg">
              {result.columns
                .filter((column) => column.sortable && column.field)
                .map((column) => (
                  <button
                    type="button"
                    key={column.field}
                    aria-pressed={sort?.field === column.field}
                    className="min-h-11 w-full rounded-lg px-3 text-left text-sm hover:bg-ink/[.06] focus-visible:outline-2 focus-visible:outline-accent"
                    onClick={() => changeSort(column.field ?? "")}
                  >
                    {column.label}
                  </button>
                ))}
            </div>
          </details>
          <button
            type="button"
            className="grid min-h-11 w-11 shrink-0 place-items-center rounded-xl border border-hair bg-ink"
            aria-label={
              sort?.dir === "asc" ? t("collectors.sortDescending") : t("collectors.sortAscending")
            }
            onClick={() =>
              sort &&
              onTableChange({
                search,
                facets,
                offset,
                sort: { ...sort, dir: sort.dir === "asc" ? "desc" : "asc" },
              })
            }
          >
            <svg viewBox="0 0 24 24" className="h-4 w-4" aria-hidden="true">
              <path
                d={sort?.dir === "asc" ? "M12 19V5m0 0L6 11m6-6 6 6" : "M12 5v14m0 0 6-6m-6 6-6-6"}
                fill="none"
                stroke="currentColor"
                strokeWidth="1.8"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
            </svg>
          </button>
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
            {visibleRows.map((row) => (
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
        {visibleRows.length === 0 && (
          <p role="status" className="py-5 text-sm text-paper/70">
            {t("collectors.emptyTable")}
          </p>
        )}
        <ul className="mt-3 divide-y divide-hair sm:hidden">
          {visibleRows.map((row) => (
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
          <span className="text-sm">
            {t("collectors.showingRows", {
              start: result.total === 0 ? 0 : Math.min(offset + 1, result.total),
              end: Math.min(offset + visibleRows.length, result.total),
              count: result.total,
            })}
          </span>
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
        {result.rows.length === 0 ? (
          <p role="status" className="py-4 text-sm text-paper/70">
            {t("collectors.empty.events")}
          </p>
        ) : (
          <div className="mt-2 divide-y divide-hair">
            {(result.rows.length > 8
              ? groupEventsByDay(result.rows)
              : [{ key: "all", at: result.rows[0]?.at ?? 0, events: result.rows }]
            ).map((group) => (
              <div key={group.key}>
                {result.rows.length > 8 && (
                  <h3 className="py-2 text-xs font-semibold text-paper/65">
                    {new Date(group.at * 1000).toLocaleDateString(locale, {
                      weekday: "long",
                      month: "long",
                      day: "numeric",
                    })}
                  </h3>
                )}
                <ul className="divide-y divide-hair">
                  {group.events.map((row) => {
                    const field = row.field ?? row.kind;
                    const sentence =
                      row.old !== null && row.new !== null
                        ? t("collectors.eventValueChanged", { field, old: row.old, new: row.new })
                        : row.new !== null
                          ? t("collectors.eventValueSet", { field, value: row.new })
                          : row.old !== null
                            ? t("collectors.eventValueRemoved", { field, value: row.old })
                            : row.title;
                    const toneClass =
                      row.tone === "good"
                        ? "text-good"
                        : row.tone === "bad"
                          ? "text-danger"
                          : "text-paper/70";
                    return (
                      <li key={row.key}>
                        <button
                          className="flex min-h-14 w-full min-w-0 items-center gap-3 py-2 text-left"
                          onClick={() => onItem(row.key)}
                        >
                          <EventMark kind={row.kind} delta={row.deltaText} tone={row.tone} />
                          {row.image && (
                            <img
                              src={row.image}
                              alt=""
                              className="h-10 w-10 shrink-0 rounded-lg object-cover"
                            />
                          )}
                          <span className="min-w-0 flex-1">
                            <strong className="block truncate text-sm">{row.title}</strong>
                            <span className="block truncate text-xs text-paper/70">{sentence}</span>
                          </span>
                          <span className="flex shrink-0 flex-col items-end gap-1">
                            {row.deltaText && (
                              <span className={`text-xs font-medium ${toneClass}`}>
                                {signedDelta(row.deltaText, row.tone)}
                              </span>
                            )}
                            <time
                              className="text-xs text-paper/65"
                              dateTime={new Date(row.at * 1000).toISOString()}
                            >
                              {relativeTimeLabel(row.at, locale)}
                            </time>
                          </span>
                        </button>
                      </li>
                    );
                  })}
                </ul>
              </div>
            ))}
          </div>
        )}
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
                className="flex min-h-14 w-full min-w-0 items-center gap-2 text-left"
                onClick={() => onItem(row.key)}
              >
                <span className="mt-1 shrink-0" aria-hidden="true">
                  {index + 1}.
                </span>
                {rankingHasImages &&
                  (row.image ? (
                    <img
                      src={row.image}
                      alt=""
                      className="h-10 w-10 shrink-0 rounded-lg object-cover"
                    />
                  ) : (
                    <span aria-hidden="true" className="h-10 w-10 shrink-0" />
                  ))}
                <span className="min-w-0 flex-1">
                  <strong className="line-clamp-2 block text-sm leading-5">{row.title}</strong>
                  <span className="mt-1 block truncate text-xs">
                    {row.value} · {t("collectors.rankingWas", { value: row.from })}
                  </span>
                </span>
                <span
                  className={`mt-0.5 shrink-0 rounded-full border border-hair px-2 py-1 text-xs ${row.tone === "good" ? "text-good" : row.tone === "bad" ? "text-danger" : "text-paper/75"}`}
                >
                  {signedDelta(row.deltaText, row.tone)}
                </span>
              </button>
            </li>
          ))}
          {result.rows.length === 0 && (
            <li className="list-none py-4 text-sm text-paper/75">
              {t("collectors.empty.ranking")}
            </li>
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
                {new Date(row.at * 1000).toLocaleString(locale)} · {row.status}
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
export function ChartPanel({
  result,
  hideTitle = false,
}: {
  result: Extract<PanelResult, { type: "chart" }>;
  hideTitle?: boolean;
}) {
  const [selected, setSelected] = useState<{ label: string; at: number; value: number } | null>(
    null,
  );
  const t = useT();
  const locale = useApp(selectLocale);
  const colors = ["text-accent", "text-good", "text-warn", "text-violet", "text-rose"];
  const values = result.series.flatMap((series) => series.points.map((point) => point[1]));
  const minValue = Math.min(...values);
  const maxValue = Math.max(...values);
  const min = Number.isFinite(minValue) ? minValue : 0;
  const max = Number.isFinite(maxValue) ? maxValue : 0;
  const allDates = result.series.flatMap((series) => series.points.map((point) => point[0]));
  const firstAt = Math.min(...allDates);
  const lastAt = Math.max(...allDates);
  const formatValue = (value: number) =>
    `${new Intl.NumberFormat(locale, { maximumFractionDigits: 2 }).format(value)}${result.unit ? ` ${result.unit}` : ""}`;
  const choose = (label: string, at: number, value: number) => setSelected({ label, at, value });
  if (!values.length)
    return (
      <div>
        <h2 className="font-medium">{result.title}</h2>
        <p role="status" className="mt-3 text-sm text-paper/70">
          {t("collectors.noSeriesChangesYet")}
        </p>
      </div>
    );
  return (
    <div className="min-w-0">
      {!hideTitle && <h2 className="font-medium">{result.title}</h2>}
      {result.series.length > 0 && (
        <ul className="mt-2 flex flex-wrap gap-x-4 gap-y-1 text-xs">
          {result.series.map((series, index) => (
            <li
              key={series.label}
              className={`flex items-center gap-1.5 ${colors[index % colors.length]}`}
            >
              <span aria-hidden="true" className="h-2 w-2 rounded-full bg-current" />
              <span className="text-paper">{series.label}</span>
              {series.points.length > 0 && (
                <span className="text-paper/65">
                  {formatValue(series.points[series.points.length - 1]?.[1] ?? 0)}
                </span>
              )}
            </li>
          ))}
        </ul>
      )}
      <svg
        viewBox="0 0 320 116"
        className="mt-2 h-36 w-full"
        role="img"
        aria-label={`${result.title}, ${result.series.length} series from ${Number.isFinite(firstAt) ? new Date(firstAt * 1000).toLocaleDateString(locale) : "—"} to ${Number.isFinite(lastAt) ? new Date(lastAt * 1000).toLocaleDateString(locale) : "—"}`}
      >
        {chartTicks(min, max).map((tick, index) => (
          <g key={index}>
            <line
              x1="85"
              x2="310"
              y1={8 + (index / 2) * 66}
              y2={8 + (index / 2) * 66}
              stroke="var(--color-hair)"
              strokeWidth="1"
            />
            <text x="0" y={12 + (index / 2) * 66} fontSize="10" fill="currentColor" opacity=".8">
              {formatValue(tick)}
            </text>
          </g>
        ))}
        {result.series.map((series, seriesIndex) => {
          const points = scaleChartPoints(series.points, 225, 66, min, max, firstAt, lastAt).map(
            (point) => ({
              ...point,
              x: point.x + 85,
              y: point.y + 8,
            }),
          );
          const path = points
            .map((point, index) => `${index ? "L" : "M"}${point.x},${point.y}`)
            .join(" ");
          const barWidth = Math.max(2, 225 / Math.max(points.length, 1) - 2);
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
                    aria-label={`${new Date(point.at * 1000).toLocaleString(locale)}: ${formatValue(point.value)}`}
                    onFocus={() => choose(series.label, point.at, point.value)}
                    onPointerEnter={() => choose(series.label, point.at, point.value)}
                    onClick={() => choose(series.label, point.at, point.value)}
                  >
                    <title>{`${new Date(point.at * 1000).toLocaleString(locale)}: ${formatValue(point.value)}`}</title>
                  </rect>
                ))
              ) : (
                <>
                  {points.length > 1 && (
                    <path
                      d={
                        result.kind === "area"
                          ? `${path} L ${points.at(-1)?.x ?? 318},74 L ${points[0]?.x ?? 85},74 Z`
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
                      className={
                        points.length > 14 && index !== points.length - 1 ? "opacity-0" : ""
                      }
                      cx={point.x}
                      cy={point.y}
                      r={index === points.length - 1 ? 5 : 3}
                      fill="currentColor"
                      tabIndex={0}
                      role="button"
                      aria-label={`${new Date(point.at * 1000).toLocaleString(locale)}: ${formatValue(point.value)}`}
                      onFocus={() => choose(series.label, point.at, point.value)}
                      onPointerEnter={() => choose(series.label, point.at, point.value)}
                      onClick={() => choose(series.label, point.at, point.value)}
                    >
                      <title>{`${new Date(point.at * 1000).toLocaleString(locale)}: ${formatValue(point.value)}`}</title>
                    </circle>
                  ))}
                </>
              )}
            </g>
          );
        })}
        <text x="85" y="105" fontSize="10" fill="currentColor">
          {Number.isFinite(firstAt)
            ? new Date(firstAt * 1000).toLocaleDateString(locale, {
                month: "short",
                day: "numeric",
              })
            : ""}
        </text>
        <text x="197.5" y="105" textAnchor="middle" fontSize="10" fill="currentColor">
          {Number.isFinite(firstAt) && Number.isFinite(lastAt)
            ? new Date(((firstAt + lastAt) / 2) * 1000).toLocaleDateString(locale, {
                month: "short",
                day: "numeric",
              })
            : ""}
        </text>
        <text x="310" y="105" textAnchor="end" fontSize="10" fill="currentColor">
          {Number.isFinite(lastAt)
            ? new Date(lastAt * 1000).toLocaleDateString(locale, { month: "short", day: "numeric" })
            : ""}
        </text>
      </svg>
      {selected && (
        <p aria-live="polite" className="text-sm">
          {selected.label} · {new Date(selected.at * 1000).toLocaleString(locale)} ·{" "}
          {formatValue(selected.value)}
        </p>
      )}
    </div>
  );
}
function Spark({ values, compact = false }: { values: number[]; compact?: boolean }) {
  const t = useT();
  if (values.length < 3 || values.every((value) => value === values[0])) return null;
  return (
    <svg
      viewBox="0 0 100 32"
      className={`${compact ? "h-4 w-14" : "h-8 w-24"} shrink-0 text-accent`}
      role="img"
      aria-label={t("collectors.trend", { count: values.length })}
    >
      <path d={sparklinePath(values)} fill="none" stroke="currentColor" strokeWidth="2" />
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
          cell.tone === "good" ? "text-good" : cell.tone === "bad" ? "text-danger" : "text-paper/70"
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
