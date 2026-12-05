import { useEffect, useMemo, useState } from "react";
import { selectLocale, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { collectors, type Collector, type HistorySample } from "./ipc";
import { onWidgetPreferencesChanged, shownCollectorIds } from "./widgetPreferences";
import { formatValue, relativeAge, sortCollectors, sparklinePath } from "./logic";

export function CollectorsWidget() {
  const t = useT();
  const locale = useApp(selectLocale);
  const [items, setItems] = useState<Collector[]>([]);
  const [selected, setSelected] = useState<string[]>(shownCollectorIds);
  const [history, setHistory] = useState<Record<string, HistorySample[]>>({});
  useEffect(() => {
    const refresh = () =>
      void collectors
        .list()
        .then(setItems)
        .catch(() => undefined);
    refresh();
    const unlisten = collectors.onChanged(refresh);
    const unlistenPreferences = onWidgetPreferencesChanged(() => {
      setSelected(shownCollectorIds());
      refresh();
    });
    return () => {
      void unlisten.then((stop) => stop());
      unlistenPreferences();
    };
  }, []);
  const shown = useMemo(
    () =>
      sortCollectors(
        items.filter(
          (item) =>
            item.enabled &&
            selected.includes(item.id) &&
            (item.latest.length > 0 || item.paused || item.failures > 0),
        ),
      )
        .slice(0, 4)
        .sort((a, b) => a.name.localeCompare(b.name)),
    [items, selected],
  );
  useEffect(() => {
    for (const item of shown) {
      const field = item.fields.find(
        (candidate) =>
          !candidate.sensitive &&
          item.latest.some(
            (sample) => sample.field === candidate.name && typeof sample.value === "number",
          ),
      );
      if (field)
        void collectors
          .history(item.id, field.name, 20)
          .then((samples) => setHistory((current) => ({ ...current, [item.id]: samples })))
          .catch(() => undefined);
    }
  }, [shown]);
  if (!shown.length) return null;
  return (
    <section
      aria-label={t("collectors.title")}
      className="pointer-events-auto absolute bottom-24 left-4 z-10 grid w-[min(680px,calc(100%-2rem))] grid-cols-1 gap-2 sm:grid-cols-2"
    >
      {shown.map((item) => (
        <article key={item.id} className="glass rounded-2xl p-3 shadow-lg">
          <div className="text-xs text-paper/55">{item.name}</div>
          {item.paused || item.failures > 0 ? (
            <div className="mt-1 text-sm text-red-300">
              {t("collectors.broken")}: {item.lastError ?? t("collectors.failedGeneric")}
            </div>
          ) : (
            item.latest.map((sample) => {
              const field = item.fields.find((candidate) => candidate.name === sample.field);
              return (
                <div key={sample.field} className="mt-1 flex items-baseline justify-between gap-2">
                  <span className="font-semibold">
                    {field?.label}: {formatValue(sample.value, field?.unit, locale)}
                  </span>
                  <small className="text-paper/45">
                    {relativeAge(sample.at, Date.now(), locale)}
                  </small>
                </div>
              );
            })
          )}
          {!(item.paused || item.failures > 0) && (
            <svg aria-hidden="true" viewBox="0 0 96 28" className="mt-1 h-6 w-24 text-accent">
              <path
                d={sparklinePath(
                  (history[item.id] ?? [])
                    .filter((sample) => typeof sample.value === "number")
                    .map((sample) => Number(sample.value)),
                )}
                fill="none"
                stroke="currentColor"
                strokeWidth="1.5"
              />
            </svg>
          )}
        </article>
      ))}
    </section>
  );
}
