import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { appError, selectLocale, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { useShare } from "../library/shareFlow";
import { collectors } from "./ipc";
import { CollectorTools } from "./CollectorTools";
import type { CollectorItem, DashboardPage, ItemDetail, PanelContext } from "./types";
import {
  collectorStatus,
  formatInterval,
  INTERVAL_PRESETS,
  panelSpan,
  relativeTimeLabel,
} from "./logic";
import { ItemDetailView } from "./ItemDetailView";

import { Panel } from "./panels/Panel";
import { primaryButton } from "../settings/ui";
export function DashboardLayer() {
  const id = useApp((state) => state.activeDashboardId);
  const tab = useApp((state) => state.dashboardTabs.find((entry) => entry.id === id));
  const close = useApp((state) => state.closeDashboardTab);
  const openSheet = useApp((state) => state.openSheet);
  const openCollectorAssistant = useApp((state) => state.openCollectorAssistant);
  const openDashboardTab = useApp((state) => state.openDashboardTab);
  const t = useT();
  const locale = useApp(selectLocale);
  const [page, setPage] = useState<DashboardPage | null>(null);
  const [collector, setCollector] = useState<CollectorItem | null>(null);
  const [pageId, setPageId] = useState<string | undefined>();
  const [progress, setProgress] = useState<{
    requests: number;
    maxRequests: number;
    records: number;
  } | null>(null);
  const [loadingPanels, setLoadingPanels] = useState<Set<string>>(() => new Set());
  const target = useMemo(() => (tab ? { kind: "collector" as const, id: tab.id } : null), [tab]);
  const [item, setItem] = useState<ItemDetail | null>(null);
  const [tools, setTools] = useState<"export" | "sinks" | null>(null);
  const [customAsked, setCustomAsked] = useState(false);
  const [typedMinutes, setTypedMinutes] = useState<string | null>(null);
  const tabListRef = useRef<HTMLElement | null>(null);
  const [shareJson, setShareJson] = useState<string | null>(null);
  const [removeConfirm, setRemoveConfirm] = useState(false);
  const { flow, begin, cancel } = useShare();
  const status = collector ? collectorStatus(collector) : "off";
  const statusLabel =
    status === "running"
      ? t("collectors.statusRunning", {
          requests: progress?.requests ?? 0,
          maxRequests: progress?.maxRequests ?? collector?.maxRequests ?? 0,
        })
      : status === "broken"
        ? t("collectors.statusBroken")
        : status === "partial"
          ? t("collectors.statusPartial")
          : status === "failed"
            ? t("collectors.statusFailed")
            : status === "ok"
              ? t("collectors.statusOk")
              : t("collectors.statusOff");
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
      setError(appError(reason));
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
  useEffect(() => {
    const list = tabListRef.current;
    const selected = list?.querySelector<HTMLElement>('[aria-selected="true"]');
    if (!list || !selected) return;
    const left = selected.offsetLeft - (list.clientWidth - selected.offsetWidth) / 2;
    list.scrollTo({
      left: Math.max(0, left),
      behavior: window.matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth",
    });
  }, [page?.page.id]);
  const customInterval =
    customAsked ||
    (collector !== null &&
      !INTERVAL_PRESETS.some((minutes) => minutes === collector.intervalMinutes));
  const customMinutes = typedMinutes ?? String(collector?.intervalMinutes ?? "");
  if (!tab || !target) return null;
  const availableIntervals = INTERVAL_PRESETS.filter(
    (minutes) => minutes >= (collector?.minMinutes ?? 15),
  );
  const selectedInterval = collector?.intervalMinutes ?? 15;
  const intervalValue = availableIntervals.includes(
    selectedInterval as (typeof INTERVAL_PRESETS)[number],
  )
    ? String(selectedInterval)
    : "custom";
  const currentTab = tab;
  const currentTarget = target;
  async function runNow() {
    try {
      setError("");
      await collectors.run(currentTab.id);
    } catch (reason) {
      setError(appError(reason));
    }
  }
  async function openItem(key: string) {
    try {
      setError("");
      setItem(await collectors.itemDetail(currentTarget, key));
    } catch (reason) {
      setError(appError(reason));
    }
  }
  async function changePanel(panelId: string, ctx: PanelContext) {
    setLoadingPanels((current) => new Set(current).add(panelId));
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
      setError(appError(reason));
    } finally {
      setLoadingPanels((current) => {
        const next = new Set(current);
        next.delete(panelId);
        return next;
      });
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
          .catch((reason: unknown) => setError(appError(reason))),
    },
    { label: t("collectors.editAssistant"), action: () => openCollectorAssistant(tab.id) },
    {
      label: t("collectors.fork"),
      action: () =>
        void collectors
          .fork(tab.id)
          .then((forked) => openDashboardTab(forked.id, `${tab.name} copy`))
          .catch((reason: unknown) => setError(appError(reason))),
    },
    {
      label: t("collectors.clearData"),
      action: () =>
        void collectors
          .clearData(tab.id)
          .then(refresh)
          .catch((reason: unknown) => setError(appError(reason))),
    },
    { label: t("collectors.remove"), action: () => setRemoveConfirm(true) },
  ];
  return (
    <section className="pointer-events-auto absolute inset-0 z-20 flex flex-col overflow-y-auto overflow-x-hidden bg-ink text-paper">
      <header className="sticky top-0 z-10 border-b border-hair bg-ink/95 px-4 backdrop-blur">
        <div className="mx-auto flex min-h-[52px] max-w-6xl items-center gap-2">
          <button
            aria-label={t("common.back")}
            className="grid h-11 w-11 shrink-0 place-items-center rounded-xl hover:bg-ink/[.06] focus-visible:outline-2 focus-visible:outline-accent"
            onClick={() => close(tab.id)}
          >
            <svg viewBox="0 0 24 24" className="h-5 w-5" aria-hidden="true">
              <path
                d="m15 18-6-6 6-6M9 12h11"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.8"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
            </svg>
          </button>
          <div className="min-w-0 flex-1">
            <h1 className="truncate font-semibold">{tab.name}</h1>
            <p className="truncate text-xs text-paper/65">
              <span
                role="img"
                aria-label={statusLabel}
                className={`mr-1.5 inline-block h-2 w-2 rounded-full ${status === "broken" || status === "failed" ? "bg-danger" : status === "partial" ? "bg-warn" : status === "running" ? "bg-accent" : status === "ok" ? "bg-good" : "bg-ink/40"}`}
              />
              {collector?.running
                ? statusLabel
                : collector?.lastRun
                  ? `${t("collectors.widgetUpdated", { time: relativeTimeLabel(collector.lastRun, locale) })}`
                  : statusLabel}
            </p>
          </div>
          <button
            aria-label={t("collectors.runNow")}
            title={t("collectors.runNow")}
            className="grid h-11 w-11 shrink-0 place-items-center rounded-xl hover:bg-ink/[.06] focus-visible:outline-2 focus-visible:outline-accent"
            onClick={() => void runNow()}
          >
            <svg viewBox="0 0 24 24" className="h-5 w-5" aria-hidden="true">
              {collector?.running && (
                <>
                  <circle
                    cx="12"
                    cy="12"
                    r="10"
                    fill="none"
                    stroke="currentColor"
                    strokeOpacity=".18"
                    strokeWidth="2"
                  />
                  <circle
                    cx="12"
                    cy="12"
                    r="10"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="2"
                    strokeDasharray={`${(Math.min(progress?.requests ?? 0, progress?.maxRequests ?? collector.maxRequests) / Math.max(progress?.maxRequests ?? collector.maxRequests, 1)) * 62.8} 62.8`}
                    transform="rotate(-90 12 12)"
                  />
                </>
              )}
              <path
                d="M20 7v5h-5M4.8 9a7.5 7.5 0 0 1 13-2L20 12M4 17v-5h5m10.2 3a7.5 7.5 0 0 1-13 2L4 12"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.8"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
            </svg>
          </button>
          <details className="relative shrink-0">
            <summary
              aria-label={t("collectors.more")}
              className="grid h-11 w-11 cursor-pointer list-none place-items-center rounded-xl border border-hair hover:bg-ink/[.06] focus-visible:outline-2 focus-visible:outline-accent"
            >
              <svg viewBox="0 0 24 24" className="h-5 w-5" aria-hidden="true">
                <circle cx="5" cy="12" r="1.5" fill="currentColor" />
                <circle cx="12" cy="12" r="1.5" fill="currentColor" />
                <circle cx="19" cy="12" r="1.5" fill="currentColor" />
              </svg>
            </summary>
            <div className="absolute right-0 z-30 mt-1 max-h-[min(70vh,32rem)] min-w-56 overflow-y-auto rounded-xl border border-hair bg-ink p-2 shadow-xl">
              <button
                className="min-h-11 w-full rounded-lg px-3 text-left hover:bg-ink/[.06]"
                onClick={() => void runNow()}
              >
                {t("collectors.runNow")}
              </button>
              <label className="flex min-h-11 items-center justify-between gap-2 rounded-lg px-3 py-1 text-sm">
                <span className="min-w-0">
                  {t("collectors.interval")}
                  {collector?.nextDue && (
                    <span className="block truncate text-xs text-paper/65">
                      {t("collectors.nextRun", {
                        time: relativeTimeLabel(collector.nextDue, locale),
                      })}
                    </span>
                  )}
                  <span className="block truncate text-xs text-paper/65">
                    {t("collectors.intervalFloor", {
                      interval: formatInterval(collector?.minMinutes ?? 15),
                    })}
                  </span>
                </span>
                <select
                  aria-label={t("collectors.interval")}
                  className="min-h-11 max-w-32 rounded-lg border border-hair bg-ink px-2 text-paper"
                  value={intervalValue}
                  onChange={(event) => {
                    if (event.target.value === "custom") {
                      setCustomAsked(true);
                    } else {
                      setCustomAsked(false);
                      void collectors
                        .setInterval(tab.id, Number(event.target.value))
                        .then(refresh)
                        .catch((reason: unknown) => setError(appError(reason)));
                    }
                  }}
                >
                  {availableIntervals.map((minutes) => (
                    <option key={minutes} value={minutes}>
                      {formatInterval(minutes)}
                    </option>
                  ))}
                  <option value="custom">{t("collectors.customInterval")}</option>
                </select>
              </label>
              {customInterval && (
                <form
                  className="space-y-2 px-3 pb-2"
                  onSubmit={(event) => {
                    event.preventDefault();
                    const minutes = Number(customMinutes);
                    if (!Number.isInteger(minutes) || minutes < (collector?.minMinutes ?? 15))
                      return;
                    void collectors
                      .setInterval(tab.id, minutes)
                      .then(refresh)
                      .catch((reason: unknown) => setError(appError(reason)));
                  }}
                >
                  <label className="block text-xs text-paper/70">
                    {t("collectors.customInterval")}
                    <input
                      type="number"
                      required
                      min={collector?.minMinutes ?? 15}
                      step={1}
                      value={customMinutes}
                      onChange={(event) => setTypedMinutes(event.target.value)}
                      className="mt-1 min-h-11 w-full rounded-lg border border-hair bg-ink px-3 text-sm text-paper"
                    />
                  </label>
                  <button
                    type="submit"
                    className="min-h-11 rounded-lg bg-accent px-3 text-sm text-on-accent"
                  >
                    {t("common.save")}
                  </button>
                </form>
              )}
              <button
                className="min-h-11 w-full rounded-lg px-3 text-left hover:bg-ink/[.06]"
                onClick={() =>
                  void (
                    collector?.paused
                      ? collectors.resume(tab.id)
                      : collectors.setEnabled(tab.id, !collector?.enabled)
                  )
                    .then(refresh)
                    .catch((reason: unknown) => setError(appError(reason)))
                }
              >
                {collector?.paused
                  ? t("collectors.resume")
                  : collector?.enabled
                    ? t("collectors.pause")
                    : t("collectors.enable")}
              </button>
              {overflowItems
                .filter((entry) => entry.label !== t("collectors.widgets"))
                .map((entry) => (
                  <button
                    key={entry.label}
                    className={`min-h-11 w-full rounded-lg px-3 text-left hover:bg-ink/[.06] ${entry.label === t("collectors.remove") ? "text-danger" : ""}`}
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
            ref={tabListRef}
            aria-label={t("collectors.dashboardTabs")}
            id="collector-page-tabs"
            role="tablist"
            className="collector-tabs flex h-11 snap-x snap-mandatory gap-6 overflow-x-auto whitespace-nowrap border-b border-hair"
          >
            {page.pages.map((entry) => (
              <button
                key={entry.id}
                role="tab"
                aria-selected={page.page.id === entry.id}
                onClick={() => setPageId(entry.id)}
                className={`min-h-11 shrink-0 snap-start border-b-2 px-1 text-sm font-medium ${page.page.id === entry.id ? "border-accent text-accent" : "border-transparent text-paper/65 hover:text-paper"}`}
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
                className="min-w-0 rounded-2xl border border-hair bg-surface p-4"
              >
                <Panel
                  result={result}
                  onItem={(key) => void openItem(key)}
                  onTableChange={(ctx) => void changePanel(panelId, ctx)}
                  onRetry={() => void changePanel(panelId, {})}
                  loading={loadingPanels.has(panelId)}
                />
                {hint && <p className="mt-2 text-xs text-paper/65">{hint}</p>}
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
              .catch((reason: unknown) => setError(appError(reason)))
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
          className="absolute inset-0 z-40 overflow-auto bg-ink p-4 text-paper"
        >
          <div className="mx-auto max-w-2xl space-y-3 rounded-2xl border border-hair p-4">
            <h2 className="font-semibold">{t("collectors.share")}</h2>
            <p>{t("collectors.shareDisclosure")}</p>
            <pre className="max-h-56 overflow-auto whitespace-pre-wrap rounded-xl bg-paper/[.05] p-3 text-xs">
              {shareJson}
            </pre>
            <button
              className={`${primaryButton} min-h-11`}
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
          <div className="max-w-md rounded-2xl bg-ink p-5 text-paper">
            <h2 className="font-semibold">{t("collectors.removeConfirm", { name: tab.name })}</h2>
            <div className="mt-4 flex gap-2">
              <button
                className="min-h-11 rounded-xl bg-danger px-4 text-white"
                onClick={() =>
                  void collectors
                    .remove(tab.id)
                    .then(() => close(tab.id))
                    .catch((reason: unknown) => setError(appError(reason)))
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
