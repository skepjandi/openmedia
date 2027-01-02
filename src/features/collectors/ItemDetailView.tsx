import { selectLocale, useApp } from "../../app/store";
import { Screen } from "../../shared/Screen";
import { library } from "../../shared/ipc";
import { useT } from "../../i18n/useT";
import {
  eventValues,
  formatDateValue,
  groupEventsByDay,
  relativeTimeLabel,
  safeHttpUrl,
} from "./logic";
import type { ItemDetail } from "./types";
import { EventMark } from "./ui/EventMark";
import { ChartPanel } from "./panels/Panel";
import { primaryButton, quietButton } from "../settings/ui";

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
  const pageUrl = item.link ? safeHttpUrl(item.link) : null;
  const formatDateTime = (timestamp: number) =>
    new Date(timestamp * 1000).toLocaleString(locale, {
      dateStyle: "medium",
      timeStyle: "short",
    });
  const eventGroups =
    item.events.length > 8
      ? groupEventsByDay(item.events)
      : [{ key: "all", at: item.events[0]?.at ?? 0, events: item.events }];
  return (
    <Screen
      title={item.title}
      subtitle={item.subtitle ?? undefined}
      closeLabel={t("common.back")}
      onClose={onClose}
      back
      pageKey={item.key}
    >
      <div className="space-y-4">
        <header className="flex min-w-0 items-start gap-3">
          {item.image && (
            <img
              src={item.image}
              alt=""
              className="h-[72px] w-[72px] shrink-0 rounded-xl object-contain"
            />
          )}
          <div className="flex min-w-0 flex-1 flex-wrap gap-2">
            {onWatch && (
              <button
                type="button"
                aria-pressed={item.watched}
                className={`${quietButton} min-h-11 focus-visible:outline-2 focus-visible:outline-accent`}
                onClick={onWatch}
              >
                {item.watched ? t("collectors.unwatch") : t("collectors.watch")}
              </button>
            )}
            {pageUrl && (
              <button
                type="button"
                className={`${primaryButton} min-h-11 focus-visible:outline-2 focus-visible:outline-accent`}
                onClick={() => void library.openExternal(pageUrl).catch(() => undefined)}
              >
                {t("collectors.openSourcePage")}
              </button>
            )}
          </div>
        </header>
        {item.gone && (
          <p role="status" className="text-sm text-warn">
            {t("collectors.itemGone")}
          </p>
        )}
        <p className="text-xs text-paper/65">
          {t("collectors.itemFirstSeen", { time: formatDateTime(item.firstSeen) })} ·{" "}
          {t("collectors.itemLastSeen", { time: formatDateTime(item.lastSeen) })}
        </p>
        <dl className="grid min-w-0 grid-cols-2 gap-3">
          {item.facts.map((fact) => {
            const url = safeHttpUrl(fact.value);
            const value = fact.date ? formatDateValue(fact.value, locale) : fact.value;
            return (
              <div key={fact.label} className="min-w-0">
                <dt className="text-xs text-paper/60">{fact.label}</dt>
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
                    <span className="block max-w-full truncate" title={value}>
                      {value}
                    </span>
                  )}
                </dd>
              </div>
            );
          })}
        </dl>
        {item.series.map((series) => {
          const hasPoints = series.points.length > 0;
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
              {hasPoints ? (
                <>
                  <ChartPanel
                    hideTitle
                    result={{
                      type: "chart",
                      title: series.label,
                      kind: "line",
                      unit: series.unit,
                      format: series.format,
                      series: [{ label: series.label, points: series.points }],
                    }}
                  />
                </>
              ) : (
                <p role="status" className="mt-3 text-sm text-paper/70">
                  {series.field === "price"
                    ? t("collectors.noPriceChangesYet")
                    : t("collectors.noSeriesChangesYet")}
                </p>
              )}
              <dl className="mt-3 grid grid-cols-2 gap-3 sm:grid-cols-5">
                {stats.map(([label, value]) => (
                  <div key={label} className="min-w-0 border-t border-hair pt-2">
                    <dt className="truncate text-xs text-paper/60">{label}</dt>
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
            <p role="status" className="py-3 text-sm text-paper/70">
              {t("collectors.empty.itemEvents")}
            </p>
          ) : (
            <div className="mt-2 divide-y divide-hair">
              {eventGroups.map((group) => (
                <div key={group.key}>
                  {item.events.length > 8 && (
                    <h4 className="py-2 text-xs font-semibold text-paper/65">
                      {new Date(group.at * 1000).toLocaleDateString(locale, {
                        weekday: "long",
                        month: "long",
                        day: "numeric",
                      })}
                    </h4>
                  )}
                  <ul className="divide-y divide-hair">
                    {group.events.map((event, index) => {
                      const field =
                        item.facts.find(
                          (fact) => fact.label.toLowerCase() === event.field?.toLowerCase(),
                        )?.label ??
                        event.field ??
                        event.title;
                      const values = eventValues(event, locale);
                      const description =
                        values.old !== null && values.new !== null
                          ? t("collectors.eventValueChanged", {
                              field,
                              old: values.old,
                              new: values.new,
                            })
                          : values.new !== null
                            ? t("collectors.eventValueSet", { field, value: values.new })
                            : values.old !== null
                              ? t("collectors.eventValueRemoved", { field, value: values.old })
                              : event.title;
                      const toneClass =
                        event.tone === "good"
                          ? "text-good"
                          : event.tone === "bad"
                            ? "text-danger"
                            : "text-paper/80";
                      return (
                        <li
                          key={`${event.at}-${index}`}
                          className="flex min-w-0 items-center gap-3 py-3"
                        >
                          <EventMark kind={event.kind} delta={event.deltaText} tone={event.tone} />
                          <p className={`min-w-0 flex-1 text-sm ${toneClass}`}>{description}</p>
                          <time
                            className="shrink-0 whitespace-nowrap text-xs text-paper/65"
                            dateTime={new Date(event.at * 1000).toISOString()}
                          >
                            {relativeTimeLabel(event.at, locale)}
                          </time>
                        </li>
                      );
                    })}
                  </ul>
                </div>
              ))}
            </div>
          )}
        </section>
      </div>
    </Screen>
  );
}
