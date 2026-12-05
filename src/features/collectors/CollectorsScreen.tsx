import { useCallback, useEffect, useState } from "react";
import { selectLocale, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { Screen } from "../../shared/Screen";
import { collectors, type Collector, type HistorySample } from "./ipc";
import { CollectorControls } from "./CollectorControls";
import { CollectorAuthoring } from "./CollectorAuthoring";
import { DashboardsLibraryTab } from "./DashboardsLibraryTab";
import { setCollectorShown, shownCollectorIds } from "./widgetPreferences";
import {
  collectorError,
  firstNumericField,
  formatValue,
  relativeAge,
  sortCollectors,
  sparklinePath,
} from "./logic";

function Sparkline({ samples }: { samples: HistorySample[] }) {
  const path = sparklinePath(
    samples
      .filter((sample) => typeof sample.value === "number")
      .map((sample) => Number(sample.value)),
  );
  return path ? (
    <svg aria-hidden="true" viewBox="0 0 96 28" className="h-7 w-24 overflow-visible text-accent">
      <path
        d={path}
        fill="none"
        stroke="currentColor"
        strokeWidth="1.5"
        vectorEffect="non-scaling-stroke"
      />
    </svg>
  ) : null;
}

export function CollectorsScreen() {
  const open = useApp((state) => state.sheet === "collectors");
  const closeSheet = useApp((state) => state.closeSheet);
  const t = useT();
  const locale = useApp(selectLocale);
  const [query, setQuery] = useState("");
  const [items, setItems] = useState<Collector[]>([]);
  const [selected, setSelected] = useState<string | null>(null);
  const [showDashboards, setShowDashboards] = useState(false);
  const [history, setHistory] = useState<Record<string, HistorySample[]>>({});
  const [error, setError] = useState("");
  const refresh = useCallback(
    () =>
      collectors
        .list()
        .then((next) => {
          setItems(next);
          for (const item of next) {
            const field = firstNumericField(item);
            if (field) {
              void collectors
                .history(item.id, field, 20)
                .then((samples) =>
                  setHistory((current) => ({ ...current, [`${item.id}:${field}`]: samples })),
                )
                .catch((reason) => setError(String(reason)));
            }
          }
        })
        .catch((reason) => setError(String(reason))),
    [],
  );
  useEffect(() => {
    if (!open) return;
    void refresh();
    let timer: ReturnType<typeof setTimeout>;
    const tick = () => {
      clearTimeout(timer);
      timer = setTimeout(() => {
        void collectors
          .tick()
          .then(refresh)
          .catch(() => undefined);
      }, 400);
    };
    const visibility = () => {
      if (document.visibilityState === "visible") tick();
    };
    const unlisten = collectors.onChanged(() => void refresh());
    document.addEventListener("visibilitychange", visibility);
    window.addEventListener("focus", tick);
    return () => {
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", visibility);
      window.removeEventListener("focus", tick);
      void unlisten.then((stop) => stop());
    };
  }, [open, refresh]);
  const detail = items.find((item) => item.id === selected);
  const loadHistory = useCallback(async (item: Collector, field: string, limit = 20) => {
    const data = await collectors.history(item.id, field, limit);
    setHistory((current) => ({ ...current, [`${item.id}:${field}`]: data }));
  }, []);
  async function enable(item: Collector) {
    if (item.enabled) return collectors.setEnabled(item.id, false).then(refresh);
    const disclosure = `${t("collectors.contacts")} ${item.hosts.join(", ")}; ${t("collectors.addressNotice")}${item.hasScript ? ` ${t("collectors.scriptNotice")}` : ""}`;
    if (!window.confirm(disclosure)) return;
    try {
      await collectors.setEnabled(item.id, true);
      setError("");
      await refresh();
    } catch (reason) {
      setError(collectorError(String(reason)));
    }
  }
  if (!open) return null;
  return (
    <Screen title={showDashboards ? t("dashboards.title") : t("collectors.title")} closeLabel={t("common.back")} onClose={closeSheet} back>
      {error && (
        <p
          role="alert"
          className="mb-3 rounded-xl border border-red-400/40 p-3 text-sm text-red-300"
        >
          {error === "pro-required" ? t("collectors.proRequired") : error}
        </p>
      )}
      <button type="button" className="mb-4 rounded-lg border border-hair px-3 py-2 text-sm" onClick={() => setShowDashboards((value) => !value)}>
        {showDashboards ? t("common.back") : t("dashboards.library")}
      </button>
      {showDashboards ? <DashboardsLibraryTab /> : detail ? (
        <div className="space-y-4">
          <button type="button" className="text-sm text-paper/60" onClick={() => setSelected(null)}>
            ← {t("common.back")}
          </button>
          <h2 className="text-xl font-semibold">{detail.name}</h2>
          <p className="text-sm text-paper/60">{detail.summary}</p>
          {detail.hasScript && (
            <p className="text-sm text-paper/60">{t("collectors.scriptNotice")}</p>
          )}
          {detail.widget && (
            <section className="space-y-2 rounded-xl border border-hair p-3">
              <label className="flex items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  checked={detail.showOnPage}
                  onChange={(event) =>
                    void collectors
                      .setShowOnPage(detail.id, event.currentTarget.checked)
                      .then(refresh)
                      .catch((reason) => setError(String(reason)))
                  }
                />
                {t("collectors.showOnPage")}
              </label>
              <p className="text-xs text-paper/55">
                {t("collectors.pageDisclosure")} {t("collectors.sensitiveNeverShown")}
              </p>
              {detail.widget.on.map((host) => (
                <label key={host} className="flex items-center gap-2 text-xs">
                  <input
                    type="checkbox"
                    checked={detail.crossHostAck.includes(host)}
                    onChange={(event) => {
                      const ack = event.currentTarget.checked;
                      if (ack && !window.confirm(`${t("collectors.pageValueVisible")} ${host}.`))
                        return;
                      void collectors
                        .acknowledgeHost(detail.id, host, ack)
                        .then(refresh)
                        .catch((reason) => setError(String(reason)));
                    }}
                  />
                  {t("collectors.acknowledgeHost", { host })}
                </label>
              ))}
            </section>
          )}
          <CollectorControls item={detail} onChange={() => void refresh()} />
          {detail.origin === "local" && (detail.paused || detail.failures > 0) && (
            <CollectorAuthoring chatId={null} repairId={detail.id} />
          )}
          <label className="flex items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={shownCollectorIds().includes(detail.id)}
              onChange={(event) => setCollectorShown(detail.id, event.currentTarget.checked)}
            />
            {t("collectors.showOnStartPage")}
          </label>
          {detail.fields.map((field) => (
            <section key={field.name} className="rounded-xl border border-hair p-3">
              <div className="font-medium">{field.label}</div>
              <button
                type="button"
                className="mt-2 text-sm text-accent"
                onClick={() => void loadHistory(detail, field.name)}
              >
                {t("collectors.history")}
              </button>
              <Sparkline samples={history[`${detail.id}:${field.name}`] ?? []} />
              {(history[`${detail.id}:${field.name}`] ?? []).slice(-20).map((sample, i) => (
                <div
                  key={`${sample.at}-${i}`}
                  className="flex justify-between text-xs text-paper/60"
                >
                  <span>{formatValue(sample.value, field.unit, locale)}</span>
                  <span>{relativeAge(sample.at, Date.now(), locale)}</span>
                </div>
              ))}
            </section>
          ))}
          <div className="flex flex-wrap gap-2">
            <button
              className="rounded-lg border border-hair px-3 py-2"
              onClick={() =>
                void collectors
                  .run(detail.id)
                  .then(refresh)
                  .catch((reason) => setError(collectorError(String(reason))))
              }
            >
              {t("collectors.runNow")}
            </button>
            <button
              className="rounded-lg border border-hair px-3 py-2"
              onClick={() => void collectors.clearHistory(detail.id).then(refresh)}
            >
              {t("collectors.clearHistory")}
            </button>
            {detail.origin === "local" && (
              <button
                className="rounded-lg border border-red-400/40 px-3 py-2 text-red-300"
                onClick={() =>
                  void collectors.removeLocal(detail.id).then(() => {
                    setSelected(null);
                    return refresh();
                  })
                }
              >
                {t("collectors.remove")}
              </button>
            )}
          </div>
        </div>
      ) : (
        <div className="space-y-3">
          {items.length > 8 && (
            <input
              value={query}
              onChange={(event) => setQuery(event.currentTarget.value)}
              placeholder={t("collectors.search")}
              className="mb-3 w-full rounded-xl border border-hair bg-paper/[0.04] px-3 py-2 text-sm"
            />
          )}
          {sortCollectors(
            items.filter((item) =>
              `${item.name} ${item.summary}`.toLowerCase().includes(query.toLowerCase()),
            ),
          ).map((item) => (
            <article key={item.id} className="rounded-2xl border border-hair bg-paper/[0.03] p-4">
              <div className="flex items-start gap-3">
                <button
                  className="min-w-0 flex-1 text-start"
                  onClick={() => {
                    setSelected(item.id);
                    for (const field of item.fields)
                      if (!field.sensitive) void loadHistory(item, field.name);
                  }}
                >
                  <span className="font-medium">{item.name}</span>
                  <span className="mt-1 block text-sm text-paper/55">{item.summary}</span>
                </button>
                <span className="rounded-full border border-hair px-2 py-1 text-[10px] uppercase text-paper/55">
                  {t(`collectors.origin.${item.origin}`)}
                </span>
                <input
                  aria-label={t("collectors.enabled", { name: item.name })}
                  type="checkbox"
                  checked={item.enabled}
                  onChange={() => void enable(item)}
                />
              </div>
              {item.paused || item.failures > 0 ? (
                <div className="mt-2 text-xs text-red-300">
                  {t("collectors.broken")}: {item.lastError ?? item.failures}
                </div>
              ) : null}
              <div className="mt-3 flex items-center justify-between gap-3">
                {item.latest.map((sample) => {
                  const field = item.fields.find((candidate) => candidate.name === sample.field);
                  return (
                    <span key={sample.field} className="text-sm">
                      {field?.label}: {formatValue(sample.value, field?.unit, locale)}{" "}
                      <small className="text-paper/45">
                        {relativeAge(sample.at, Date.now(), locale)}
                      </small>
                    </span>
                  );
                })}
                <Sparkline samples={history[`${item.id}:${firstNumericField(item)}`] ?? []} />
              </div>
              {(item.paused || item.failures > 0) && (
                <button
                  className="mt-2 text-sm text-accent"
                  onClick={() => void collectors.resume(item.id).then(refresh)}
                >
                  {t("collectors.resume")}
                </button>
              )}
              {item.origin === "local" && !item.available && (
                <p className="mt-2 text-xs text-paper/50">{t("collectors.proRequired")}</p>
              )}
            </article>
          ))}
        </div>
      )}
    </Screen>
  );
}
