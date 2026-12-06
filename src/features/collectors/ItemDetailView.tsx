import { selectLocale, useApp } from "../../app/store";
import { library } from "../../shared/ipc";
import { useT } from "../../i18n/useT";
import { safeHttpUrl } from "./logic";
import type { ItemDetail } from "./types";

export function ItemDetailView({
  item,
  onClose,
  onWatch,
}: {
  item: ItemDetail;
  onClose: () => void;
  onWatch?: () => void;
}) {
  const t = useT();
  const locale = useApp(selectLocale);
  const shopUrl = item.link ? safeHttpUrl(item.link) : null;
  const formatDateTime = (timestamp: number) =>
    new Date(timestamp * 1000).toLocaleString(locale, {
      dateStyle: "medium",
      timeStyle: "short",
    });
  return (
    <section
      role="dialog"
      aria-modal="true"
      aria-labelledby="item-title"
      className="absolute inset-0 z-30 overflow-auto bg-paper p-4 text-ink"
    >
      <div className="mx-auto w-full max-w-3xl space-y-4">
        <header className="flex flex-wrap items-center justify-between gap-2">
          <button
            type="button"
            aria-label={t("common.back")}
            className="min-h-11 rounded-xl border border-hair px-4"
            onClick={onClose}
          >
            {t("common.back")}
          </button>
          <div className="flex flex-wrap gap-2">
            {onWatch && (
              <button
                type="button"
                aria-pressed={item.watched}
                className="min-h-11 rounded-xl border border-hair px-4"
                onClick={onWatch}
              >
                {item.watched ? t("collectors.unwatch") : t("collectors.watch")}
              </button>
            )}
            {shopUrl && (
              <button
                type="button"
                className="min-h-11 rounded-xl bg-accent px-4 text-on-accent"
                onClick={() => void library.openExternal(shopUrl).catch(() => undefined)}
              >
                {t("collectors.openShopPage")}
              </button>
            )}
          </div>
        </header>
        <div className="flex min-w-0 items-start gap-4">
          {item.image && (
            <img
              src={item.image}
              alt=""
              className="h-24 w-24 shrink-0 rounded-xl object-contain sm:h-40 sm:w-40"
            />
          )}
          <div className="min-w-0 flex-1">
            <h2 id="item-title" className="text-2xl font-semibold">
              {item.title}
            </h2>
            {item.subtitle && <p className="mt-1 text-sm text-ink/75">{item.subtitle}</p>}
            {item.gone && (
              <p role="status" className="mt-1 text-sm">
                {t("collectors.itemGone")}
              </p>
            )}
            <p className="mt-2 text-xs text-ink/70">
              {t("collectors.itemFirstSeen", { time: formatDateTime(item.firstSeen) })} ·{" "}
              {t("collectors.itemLastSeen", { time: formatDateTime(item.lastSeen) })}
            </p>
          </div>
        </div>
        <dl className="grid min-w-0 grid-cols-2 gap-3">
          {item.facts.map((fact) => {
            const url = safeHttpUrl(fact.value);
            return (
              <div key={fact.label} className="min-w-0">
                <dt className="text-xs text-ink/60">{fact.label}</dt>
                <dd className="min-w-0">
                  {url ? (
                    <button
                      type="button"
                      aria-label={t("collectors.openFactUrl", { label: fact.label })}
                      title={fact.value}
                      className="block max-w-full truncate text-start underline underline-offset-2"
                      onClick={() => void library.openExternal(url).catch(() => undefined)}
                    >
                      {fact.value}
                    </button>
                  ) : (
                    <span className="block max-w-full truncate" title={fact.value}>
                      {fact.value}
                    </span>
                  )}
                </dd>
              </div>
            );
          })}
        </dl>
        {item.series.map((series) => {
          const hasChanges = series.points.length > 1 && series.changes > 0;
          const hasPoints = series.points.length > 0;
          const values = series.points.map(([, value]) => value);
          const minValue = hasPoints ? Math.min(...values) : 0;
          const maxValue = hasPoints ? Math.max(...values) : 0;
          const firstAt = series.points[0]?.[0] ?? 0;
          const lastAt = series.points.at(-1)?.[0] ?? firstAt;
          const points = hasPoints
            ? series.points.map(([at, value], index) => ({
                at,
                x:
                  86 +
                  (lastAt === firstAt
                    ? (index * 266) / Math.max(series.points.length - 1, 1)
                    : ((at - firstAt) / (lastAt - firstAt)) * 266),
                y:
                  maxValue === minValue
                    ? 47
                    : 78 - ((value - minValue) / (maxValue - minValue)) * 62,
              }))
            : [];
          const path = points
            .map((point, index) => `${index === 0 ? "M" : "L"}${point.x},${point.y}`)
            .join(" ");
          const formatValue = (value: number) =>
            `${new Intl.NumberFormat(locale, { maximumFractionDigits: 2 }).format(value)}${series.unit ? ` ${series.unit}` : ""}`;
          const stats = [
            [t("collectors.chartFirst"), series.first],
            [t("collectors.chartLatest"), series.latest],
            [t("collectors.chartLow"), series.min],
            [t("collectors.chartHigh"), series.max],
            [t("collectors.chartChanges"), String(series.changes)],
          ] as const;
          return (
            <article key={series.field} className="rounded-2xl border border-hair p-4">
              <h3 className="font-semibold">{series.label}</h3>
              {hasChanges ? (
                <svg
                  viewBox="0 0 360 110"
                  className="mt-2 h-32 w-full text-accent"
                  role="img"
                  aria-label={series.label}
                >
                  <line
                    x1="86"
                    y1="16"
                    x2="352"
                    y2="16"
                    stroke="var(--color-hair)"
                    strokeWidth="1"
                  />
                  <line
                    x1="86"
                    y1="78"
                    x2="352"
                    y2="78"
                    stroke="var(--color-hair)"
                    strokeWidth="1"
                  />
                  <text x="0" y="16" fontSize="11" fill="var(--color-ink)">
                    {formatValue(maxValue)}
                  </text>
                  <text x="0" y="78" fontSize="11" fill="var(--color-ink)">
                    {formatValue(minValue)}
                  </text>
                  <path d={path} fill="none" stroke="currentColor" strokeWidth="2.5" />
                  {points.map((point, index) => (
                    <circle
                      key={`${point.at}-${index}`}
                      cx={point.x}
                      cy={point.y}
                      r="3.5"
                      fill="currentColor"
                    />
                  ))}
                  <text x="86" y="104" fontSize="11" fill="var(--color-ink)">
                    {new Date(firstAt * 1000).toLocaleDateString(locale, {
                      month: "short",
                      day: "numeric",
                    })}
                  </text>
                  <text x="352" y="104" textAnchor="end" fontSize="11" fill="var(--color-ink)">
                    {new Date(lastAt * 1000).toLocaleDateString(locale, {
                      month: "short",
                      day: "numeric",
                    })}
                  </text>
                </svg>
              ) : (
                <p role="status" className="mt-3 text-sm text-ink/70">
                  {series.field === "price"
                    ? t("collectors.noPriceChangesYet")
                    : t("collectors.noSeriesChangesYet")}
                </p>
              )}
              <dl className="mt-3 grid grid-cols-2 gap-2 sm:grid-cols-5">
                {stats.map(([label, value]) => (
                  <div key={label} className="min-w-0 rounded-lg bg-ink/[.04] px-2 py-1.5">
                    <dt className="truncate text-xs text-ink/60">{label}</dt>
                    <dd className="truncate text-sm font-medium">{value ?? "—"}</dd>
                  </div>
                ))}
              </dl>
            </article>
          );
        })}
        <section>
          <h3 className="font-semibold">{t("collectors.events")}</h3>
          {item.events.length === 0 ? (
            <p role="status" className="py-3 text-sm text-ink/70">
              {t("collectors.empty.itemEvents")}
            </p>
          ) : (
            <ul className="divide-y divide-hair">
              {item.events.map((event, index) => {
                const field =
                  item.facts.find((fact) => fact.label.toLowerCase() === event.field?.toLowerCase())
                    ?.label ??
                  event.field ??
                  event.title;
                const description =
                  event.old !== null && event.new !== null
                    ? t("collectors.eventValueChanged", {
                        field,
                        old: event.old,
                        new: event.new,
                      })
                    : event.new !== null
                      ? t("collectors.eventValueSet", { field, value: event.new })
                      : event.old !== null
                        ? t("collectors.eventValueRemoved", { field, value: event.old })
                        : event.title;
                const toneClass =
                  event.tone === "good"
                    ? "text-green-700"
                    : event.tone === "bad"
                      ? "text-red-700"
                      : "text-ink/80";
                return (
                  <li key={`${event.at}-${index}`} className="py-3">
                    <p className={toneClass}>{description}</p>
                    <time
                      className="text-xs text-ink/65"
                      dateTime={new Date(event.at * 1000).toISOString()}
                    >
                      {formatDateTime(event.at)}
                    </time>
                  </li>
                );
              })}
            </ul>
          )}
        </section>
      </div>
    </section>
  );
}
