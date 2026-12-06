import { useCallback, useEffect, useState } from "react";
import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { Screen } from "../../shared/Screen";
import { useShare } from "../library/shareFlow";
import { collectors } from "./ipc";
import type { CollectorItem } from "./types";
import {
  collectorStatus,
  formatInterval,
  INTERVAL_PRESETS,
  relativeTime,
  sparklinePath,
} from "./logic";

export function CollectorsScreen() {
  const open = useApp((state) => state.sheet === "collectors");
  const closeSheet = useApp((state) => state.closeSheet);
  const openSheet = useApp((state) => state.openSheet);
  const openDashboardTab = useApp((state) => state.openDashboardTab);
  const openCollectorAssistant = useApp((state) => state.openCollectorAssistant);
  const t = useT();
  const { flow, begin, cancel } = useShare();
  const [shareJson, setShareJson] = useState<string | null>(null);
  const [customIntervals, setCustomIntervals] = useState<Record<string, string>>({});
  const [items, setItems] = useState<CollectorItem[]>([]);
  const [error, setError] = useState("");
  const [progress, setProgress] = useState<
    Record<string, { requests: number; maxRequests: number; records: number }>
  >({});
  async function previewShare(id: string) {
    try {
      setError("");
      setShareJson(await collectors.sharePreview(id));
    } catch (reason) {
      setError(String(reason));
    }
  }
  const refresh = useCallback(
    () =>
      collectors
        .list()
        .then(setItems)
        .catch((reason: unknown) => setError(String(reason))),
    [],
  );
  useEffect(() => {
    if (!open) return;
    void refresh();
    const changed = collectors.onChanged(() => void refresh());
    const running = collectors.onProgress((event) =>
      setProgress((current) => ({ ...current, [event.id]: event })),
    );
    return () => {
      void changed.then((stop) => stop());
      void running.then((stop) => stop());
    };
  }, [open, refresh]);
  if (!open) return null;
  async function act(action: () => Promise<unknown>) {
    try {
      setError("");
      await action();
      await refresh();
    } catch (reason) {
      setError(String(reason));
    }
  }
  return (
    <Screen title={t("collectors.title")} closeLabel={t("common.back")} onClose={closeSheet} back>
      <div className="mx-auto w-full max-w-3xl space-y-4 p-4">
        {error && (
          <p role="alert" className="rounded-xl border border-danger/40 p-3 text-sm">
            {error}
          </p>
        )}
        {!items.length ? (
          <section className="rounded-2xl border border-hair p-6">
            <h2 className="text-lg font-semibold">{t("collectors.noCollectors")}</h2>
            <p className="mt-2 text-paper/65">{t("collectors.emptyCopy")}</p>
            <div className="mt-4 flex flex-wrap gap-2">
              <button
                className="min-h-11 rounded-xl bg-accent px-4 text-on-accent"
                onClick={() => openSheet("collector-library")}
              >
                {t("collectors.library.title")}
              </button>
              <button
                className="min-h-11 rounded-xl border border-hair px-4"
                onClick={() => openCollectorAssistant()}
              >
                {t("collectors.createAssistant")}
              </button>
            </div>
          </section>
        ) : (
          items.map((item) => {
            const status = collectorStatus(item);
            const statusLabel =
              status === "running" && item.running
                ? t("collectors.statusRunning", {
                    requests: progress[item.id]?.requests ?? 0,
                    maxRequests: progress[item.id]?.maxRequests ?? item.maxRequests,
                  })
                : status === "running"
                  ? t("collectors.statusOk")
                  : status === "partial"
                    ? t("collectors.statusPartial")
                    : status === "failed"
                      ? t("collectors.statusFailed")
                      : status === "broken"
                        ? t("collectors.statusBroken")
                        : status === "off"
                          ? t("collectors.statusOff")
                          : t("collectors.statusOk");
            const custom =
              customIntervals[item.id] !== undefined ||
              !INTERVAL_PRESETS.some((minutes) => minutes === item.intervalMinutes);
            return (
              <article key={item.id} className="rounded-2xl border border-hair p-4">
                <div className="flex flex-wrap items-start justify-between gap-3">
                  <div>
                    <h2 className="text-lg font-semibold">{item.name}</h2>
                    <p className="mt-1 text-sm text-paper/65">{item.summary}</p>
                  </div>
                  <span className="rounded-full border border-hair px-3 py-1 text-xs">
                    {statusLabel}
                  </span>
                </div>
                <div className="mt-4 flex items-center justify-between gap-4">
                  <div>
                    <p className="text-xs text-paper/60">
                      {item.headline?.label ?? t("collectors.items")}
                    </p>
                    <p className="text-2xl font-semibold">
                      {item.headline?.value ?? item.itemCount}
                      <span className="ml-2 text-sm">{item.headline?.delta?.text}</span>
                    </p>
                  </div>
                  <svg
                    viewBox="0 0 100 32"
                    className="h-9 w-28 text-accent"
                    role="img"
                    aria-label={t("collectors.trend", { count: item.sparkline.length })}
                  >
                    <path
                      d={sparklinePath(item.sparkline)}
                      fill="none"
                      stroke="currentColor"
                      strokeWidth="2"
                    />
                  </svg>
                </div>
                <p className="mt-3 text-xs text-paper/60">
                  {t("collectors.itemCount", { count: item.itemCount })} ·{" "}
                  {t("collectors.lastRun", { time: relativeTime(item.lastRun) })} ·{" "}
                  {t("collectors.nextRun", { time: relativeTime(item.nextDue) })} ·{" "}
                  {t("collectors.interval")}: {formatInterval(item.intervalMinutes)} (
                  {t("collectors.intervalFloor", { interval: formatInterval(item.minMinutes) })})
                </p>
                <div className="mt-4 flex flex-wrap gap-2">
                  <button
                    className="min-h-11 rounded-xl bg-accent px-4 text-on-accent"
                    onClick={() => openDashboardTab(item.id, item.name)}
                  >
                    {t("collectors.openDashboard")}
                  </button>
                  <button
                    className="min-h-11 rounded-xl border border-hair px-4"
                    onClick={() => void act(() => collectors.run(item.id))}
                  >
                    {t("collectors.runNow")}
                  </button>
                  <button
                    className="min-h-11 rounded-xl border border-hair px-4"
                    onClick={() => void act(() => collectors.setEnabled(item.id, !item.enabled))}
                  >
                    {item.enabled
                      ? t("collectors.pause")
                      : t("collectors.enabled", { name: item.name })}
                  </button>
                  {item.paused && (
                    <button
                      className="min-h-11 rounded-xl border border-hair px-4"
                      onClick={() => void act(() => collectors.resume(item.id))}
                    >
                      {t("collectors.resume")}
                    </button>
                  )}
                  <label className="flex min-h-11 items-center gap-2 rounded-xl border border-hair px-3 text-sm">
                    {t("collectors.interval")}
                    <select
                      aria-label={`${t("collectors.interval")} ${item.name}`}
                      className="bg-transparent"
                      value={custom ? "custom" : item.intervalMinutes}
                      onChange={(event) => {
                        const value = event.target.value;
                        if (value === "custom")
                          setCustomIntervals((current) => ({
                            ...current,
                            [item.id]: String(item.intervalMinutes),
                          }));
                        else {
                          setCustomIntervals((current) =>
                            Object.fromEntries(
                              Object.entries(current).filter(([id]) => id !== item.id),
                            ),
                          );
                          void act(() => collectors.setInterval(item.id, Number(value)));
                        }
                      }}
                    >
                      {INTERVAL_PRESETS.filter((minutes) => minutes >= item.minMinutes).map(
                        (minutes) => (
                          <option key={minutes} value={minutes}>
                            {formatInterval(minutes)}
                          </option>
                        ),
                      )}
                      <option value="custom">{t("collectors.customMinutes")}</option>
                    </select>
                    {custom && (
                      <input
                        aria-label={`${t("collectors.customMinutes")} ${item.name}`}
                        className="w-20 bg-transparent"
                        type="number"
                        min={item.minMinutes}
                        value={customIntervals[item.id] ?? String(item.intervalMinutes)}
                        onChange={(event) =>
                          setCustomIntervals((current) => ({
                            ...current,
                            [item.id]: event.target.value,
                          }))
                        }
                        onBlur={(event) => {
                          const minutes = Number(event.target.value);
                          if (Number.isInteger(minutes) && minutes >= item.minMinutes)
                            void act(() => collectors.setInterval(item.id, minutes));
                        }}
                      />
                    )}
                  </label>
                  <button
                    className="min-h-11 rounded-xl border border-hair px-4"
                    onClick={() => void act(() => collectors.clearData(item.id))}
                  >
                    {t("collectors.clearData")}
                  </button>
                  <button
                    className="min-h-11 rounded-xl border border-hair px-4"
                    onClick={() =>
                      void act(() =>
                        collectors
                          .fork(item.id)
                          .then((forked) => openDashboardTab(forked.id, `${item.name} copy`)),
                      )
                    }
                  >
                    {t("collectors.fork")}
                  </button>
                  {item.origin === "local" && (
                    <>
                      <button
                        className="min-h-11 rounded-xl border border-hair px-4"
                        onClick={() => openCollectorAssistant(item.id)}
                      >
                        {t("collectors.editAssistant")}
                      </button>
                      <button
                        className="min-h-11 rounded-xl border border-hair px-4"
                        onClick={() => void previewShare(item.id)}
                      >
                        {t("collectors.share")}
                      </button>
                      <button
                        className="min-h-11 rounded-xl border border-danger/40 px-4"
                        onClick={() => {
                          if (window.confirm(t("collectors.removeConfirm", { name: item.name })))
                            void act(() => collectors.remove(item.id));
                        }}
                      >
                        {t("common.remove")}
                      </button>
                    </>
                  )}
                </div>
              </article>
            );
          })
        )}
        {shareJson && (
          <section
            role="dialog"
            aria-modal="true"
            aria-label={t("collectors.share")}
            className="rounded-2xl border border-accent/50 p-4"
          >
            <h2 className="font-semibold">{t("collectors.share")}</h2>
            <p className="my-2 text-sm text-paper/65">{t("collectors.shareDisclosure")}</p>
            <pre className="max-h-56 overflow-auto whitespace-pre-wrap rounded-xl bg-ink/[.04] p-3 text-xs">
              {shareJson}
            </pre>
            <div className="mt-3 flex flex-wrap gap-2">
              <button
                className="min-h-11 rounded-xl bg-accent px-4 text-on-accent"
                onClick={() => begin(() => collectors.shareStart(shareJson))}
              >
                {t("collectors.shareStart")}
              </button>
              <button
                className="min-h-11 rounded-xl border border-hair px-4"
                onClick={() => {
                  cancel();
                  setShareJson(null);
                }}
              >
                {t("common.cancel")}
              </button>
              <span aria-live="polite" className="self-center text-sm">
                {flow.phase === "done" ? flow.prUrl : flow.phase}
              </span>
            </div>
          </section>
        )}
      </div>
    </Screen>
  );
}
