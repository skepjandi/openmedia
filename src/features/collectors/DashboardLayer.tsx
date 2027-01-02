import { createPortal } from "react-dom";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  appError,
  selectLocale,
  selectSheetShown,
  useApp,
  type DashboardTab,
} from "../../app/store";
import { useBackHandler } from "../back/useBackHandler";
import { useEdgeSwipeBack } from "../back/useEdgeSwipeBack";
import { useTrackpadSwipeBack } from "../back/useTrackpadSwipeBack";
import { useT } from "../../i18n/useT";
import { collectors } from "./ipc";
import { CollectorTools } from "./CollectorTools";
import type {
  AlertComparison,
  CollectorAlertRule,
  CollectorItem,
  DashboardPage,
  ItemDetail,
  PanelContext,
} from "./types";
import {
  collectorStatus,
  formatInterval,
  INTERVAL_PRESETS,
  panelSpan,
  relativeTimeLabel,
} from "./logic";
import { ItemDetailView } from "./ItemDetailView";
import { CollectorIcon } from "./CollectorIcon";

import { Panel } from "./panels/Panel";
import { confirmDelete } from "../confirm/confirmAction";
import { BottomSheet } from "../settings/Picker";
import { dangerButton, field, primaryButton, quietButton } from "../settings/ui";
import { BackIcon, CheckIcon, ReloadIcon } from "../../shared/icons";
import { moveRovingFocus, rovingStop } from "../../shared/roving";
export function DashboardLayer({ asPage = false }: { asPage?: boolean }) {
  const id = useApp((state) => state.activeDashboardId);
  const tab = useApp((state) => state.dashboardTabs.find((entry) => entry.id === id));
  const onPage = useApp(selectSheetShown("collector-dashboard"));
  return tab && onPage === asPage ? <Dashboard key={tab.id} tab={tab} asPage={asPage} /> : null;
}

/**
 * A collector's dashboard. Opened from a collector page it is a page above it (`asPage`), and Back
 * returns there; opened from Tabs it fills the page area like a tab, and Back closes the tab.
 */
function Dashboard({ tab, asPage }: { tab: DashboardTab; asPage: boolean }) {
  const close = useApp((state) => state.closeDashboardTab);
  const uncovered = useApp((state) => state.sheet === (asPage ? "collector-dashboard" : "none"));
  const openSheet = useApp((state) => state.openSheet);
  const openCollectorChat = useApp((state) => state.openCollectorChat);
  const openShareCollector = useApp((state) => state.openShareCollector);
  const openDashboardTab = useApp((state) => state.openDashboardTab);
  const root = useRef<HTMLElement>(null);
  const goBack = () => close(tab.id);
  useBackHandler(uncovered && !asPage, goBack);
  useEdgeSwipeBack(root, goBack);
  useTrackpadSwipeBack(root, goBack);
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
  const target = useMemo(() => ({ kind: "collector" as const, id: tab.id }), [tab.id]);
  const [item, setItem] = useState<ItemDetail | null>(null);
  const [tools, setTools] = useState<"export" | "sinks" | null>(null);
  const [menuOpen, setMenuOpen] = useState(false);
  const [intervalOpen, setIntervalOpen] = useState(false);
  const [alertOpen, setAlertOpen] = useState(false);
  const [alertRule, setAlertRule] = useState<CollectorAlertRule | null>(null);
  const menuList = useRef<HTMLDivElement>(null);
  const tabListRef = useRef<HTMLElement | null>(null);
  const [removeConfirm, setRemoveConfirm] = useState(false);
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
  }, [tab.id, target, pageId]);
  useEffect(() => {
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
    let active = true;
    collectors
      .alertRule(tab.id)
      .then((rule) => {
        if (active) setAlertRule(rule);
      })
      .catch((reason: unknown) => {
        if (active) setError(appError(reason));
      });
    return () => {
      active = false;
    };
  }, [tab.id]);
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
  async function runNow() {
    try {
      setError("");
      await collectors.run(tab.id);
    } catch (reason) {
      setError(appError(reason));
    }
  }
  const openItem = useCallback(
    async (key: string) => {
      try {
        setError("");
        setItem(await collectors.itemDetail(target, key));
      } catch (reason) {
        setError(appError(reason));
      }
    },
    [target],
  );
  const widgetTarget = useApp((state) => state.widgetTarget);
  const clearWidgetTarget = useApp((state) => state.clearWidgetTarget);
  useEffect(() => {
    if (!widgetTarget || widgetTarget.kind === "local" || widgetTarget.collectorId !== tab.id)
      return;
    queueMicrotask(() => {
      if (widgetTarget.kind === "page") setPageId(widgetTarget.pageId);
      else if (widgetTarget.kind === "item") void openItem(widgetTarget.itemId);
      clearWidgetTarget();
    });
  }, [widgetTarget, tab.id, clearWidgetTarget, openItem]);
  async function changePanel(panelId: string, ctx: PanelContext) {
    setLoadingPanels((current) => new Set(current).add(panelId));
    try {
      const result = await collectors.dashboardPanel(target, panelId, ctx);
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
  const running = collector?.running === true;
  const ring = Math.min(
    progress?.requests ?? 0,
    progress?.maxRequests ?? collector?.maxRequests ?? 1,
  );
  const ringTotal = Math.max(progress?.maxRequests ?? collector?.maxRequests ?? 1, 1);
  const act = (task: Promise<unknown>) => {
    setMenuOpen(false);
    task.then(refresh).catch((reason: unknown) => setError(appError(reason)));
  };
  const toggleLabel = collector?.paused
    ? t("collectors.resume")
    : collector?.enabled
      ? t("collectors.pause")
      : t("collectors.turnOn");
  const menuRows: { label: string; value?: string; danger?: boolean; onSelect: () => void }[] = [
    { label: t("collectors.runNow"), onSelect: () => void runNow().then(() => setMenuOpen(false)) },
    {
      label: toggleLabel,
      onSelect: () =>
        act(
          collector?.paused
            ? collectors.resume(tab.id)
            : collectors.setEnabled(tab.id, !collector?.enabled),
        ),
    },
    {
      label: t("collectors.interval"),
      value: formatInterval(collector?.intervalMinutes ?? 15),
      onSelect: () => {
        setMenuOpen(false);
        setIntervalOpen(true);
      },
    },
    {
      label: t("collectors.alert.title"),
      value: alertRule?.enabled ? t("collectors.alert.on") : t("collectors.alert.off"),
      onSelect: () => {
        setMenuOpen(false);
        void collectors
          .alertRule(tab.id)
          .then((saved) => {
            const field =
              collector?.fields.find(
                (candidate) => candidate.type === "number" && !candidate.sensitive,
              )?.name ?? "";
            setAlertRule(
              saved ?? {
                field,
                comparison: "below",
                threshold: 0,
                frequencyMinutes: 60,
                enabled: false,
              },
            );
            setAlertOpen(true);
          })
          .catch((reason: unknown) => setError(appError(reason)));
      },
    },
    {
      label: t("collectors.widgets"),
      onSelect: () => {
        setMenuOpen(false);
        openSheet("collector-widgets");
      },
    },
    {
      label: t("collectors.export"),
      onSelect: () => {
        setMenuOpen(false);
        setTools("export");
      },
    },
    {
      label: t("collectors.sinks"),
      onSelect: () => {
        setMenuOpen(false);
        setTools("sinks");
      },
    },
    {
      label: t("collectors.editAssistant"),
      onSelect: () => {
        setMenuOpen(false);
        openCollectorChat(tab.id);
      },
    },
    {
      label: t("collectors.fork"),
      onSelect: () => {
        setMenuOpen(false);
        void collectors
          .fork(tab.id)
          .then((forked) =>
            openDashboardTab(forked.id, t("collectors.copyName", { name: tab.name })),
          )
          .catch((reason: unknown) => setError(appError(reason)));
      },
    },
    ...(collector?.origin === "local"
      ? [
          {
            label: t("collectors.share"),
            onSelect: () => {
              setMenuOpen(false);
              openShareCollector(tab.id);
            },
          },
        ]
      : []),
    {
      label: t("collectors.clearData"),
      danger: true,
      onSelect: () => {
        setMenuOpen(false);
        void confirmDelete(tab.name, t("collectors.clearData"), t).then((accepted) => {
          if (accepted) act(collectors.clearData(tab.id));
        });
      },
    },
    {
      label: t("collectors.remove"),
      danger: true,
      onSelect: () => {
        setMenuOpen(false);
        setRemoveConfirm(true);
      },
    },
  ];
  const roundButton =
    "grid size-10 shrink-0 place-items-center rounded-full bg-paper/[0.08] text-paper/80 hover:bg-paper/[0.14] active:bg-paper/[0.16] desktop:size-9 desktop:rounded-lg";
  return (
    <section
      ref={asPage ? root : undefined}
      data-hit={asPage ? "" : undefined}
      inert={!uncovered}
      // As a tab it fills the page's place, which starts below the status bar already.
      className={`px-safe flex flex-col overflow-y-auto overflow-x-hidden bg-ink text-paper ${asPage ? "screen keyboard-fit fixed inset-0 z-50 overscroll-contain" : "pointer-events-auto absolute inset-0 z-20 [--safe-top:0px]"}`}
    >
      <header className="sticky top-0 z-10 border-b border-hair bg-ink/60 px-4 pt-[calc(var(--safe-top)+12px)] pb-3 backdrop-blur-xl backdrop-saturate-150">
        <div className="mx-auto flex max-w-6xl items-center gap-3">
          <button
            type="button"
            aria-label={t("common.back")}
            className={roundButton}
            onClick={goBack}
          >
            <span className="rtl:-scale-x-100">
              <BackIcon />
            </span>
          </button>
          <CollectorIcon
            name={tab.name}
            homepage={collector?.homepage ?? null}
            hosts={collector?.hosts ?? []}
          />
          <div className="min-w-0 flex-1">
            <h1 className="truncate text-[1.375rem] leading-snug font-semibold tracking-tight">
              {tab.name}
            </h1>
            <p className="mt-2 flex items-center gap-1.5 truncate text-sm text-paper/60">
              <span
                role="img"
                aria-label={statusLabel}
                className={`inline-block size-2 shrink-0 rounded-full ${status === "broken" || status === "failed" ? "bg-danger" : status === "partial" ? "bg-warn" : status === "running" ? "bg-accent" : status === "ok" ? "bg-good" : "bg-paper/40"}`}
              />
              <span className="truncate">
                {running
                  ? statusLabel
                  : collector?.lastRun
                    ? t("collectors.widgetUpdated", {
                        time: relativeTimeLabel(collector.lastRun, locale),
                      })
                    : statusLabel}
              </span>
            </p>
          </div>
          <button
            type="button"
            aria-label={t("collectors.runNow")}
            title={t("collectors.runNow")}
            className={`${roundButton} relative`}
            onClick={() => void runNow()}
          >
            <ReloadIcon />
            {running && (
              <svg
                viewBox="0 0 24 24"
                className="absolute inset-0 m-auto size-9"
                aria-hidden="true"
              >
                <circle
                  cx="12"
                  cy="12"
                  r="10"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="1.6"
                  className="text-accent"
                  strokeDasharray={`${(ring / ringTotal) * 62.8} 62.8`}
                  transform="rotate(-90 12 12)"
                />
              </svg>
            )}
          </button>
          <button
            type="button"
            aria-label={t("collectors.more")}
            aria-haspopup="dialog"
            aria-expanded={menuOpen}
            className={roundButton}
            onClick={() => setMenuOpen(true)}
          >
            <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
              <circle cx="5" cy="12" r="1.6" fill="currentColor" />
              <circle cx="12" cy="12" r="1.6" fill="currentColor" />
              <circle cx="19" cy="12" r="1.6" fill="currentColor" />
            </svg>
          </button>
        </div>
      </header>
      {menuOpen && (
        <BottomSheet label={tab.name} onClose={() => setMenuOpen(false)} list={menuList}>
          <div
            ref={menuList}
            className="divide-y divide-hair overflow-y-auto overscroll-contain pb-[calc(var(--safe-bottom)+12px)]"
          >
            {menuRows.map((row) => (
              <button
                key={row.label}
                type="button"
                onClick={row.onSelect}
                className={`flex w-full items-center justify-between gap-3 px-5 py-3.5 text-start text-base hover:bg-paper/[0.06] active:bg-paper/[0.08] desktop:py-2.5 desktop:text-[15px] ${row.danger ? "text-danger" : "text-paper"}`}
              >
                <span className="truncate">{row.label}</span>
                {row.value && <span className="shrink-0 text-sm text-paper/60">{row.value}</span>}
              </button>
            ))}
          </div>
        </BottomSheet>
      )}
      {intervalOpen && (
        <IntervalSheet
          minMinutes={collector?.minMinutes ?? 15}
          current={collector?.intervalMinutes ?? 15}
          onClose={() => setIntervalOpen(false)}
          onPick={(minutes) => {
            setIntervalOpen(false);
            act(collectors.setInterval(tab.id, minutes));
          }}
        />
      )}
      {alertOpen && alertRule && (
        <BottomSheet
          label={t("collectors.alert.title")}
          onClose={() => setAlertOpen(false)}
          list={menuList}
        >
          <div ref={menuList} className="space-y-4 p-4">
            <p className="text-sm text-paper/65">{t("collectors.alert.description")}</p>
            <label className="block space-y-1.5 text-sm">
              <span>{t("collectors.alert.numericField")}</span>
              <select
                className={field}
                value={alertRule.field}
                onChange={(event) =>
                  setAlertRule({ ...alertRule, field: event.currentTarget.value })
                }
              >
                {collector?.fields
                  .filter((candidate) => candidate.type === "number" && !candidate.sensitive)
                  .map((candidate) => (
                    <option key={candidate.name} value={candidate.name}>
                      {candidate.label}
                    </option>
                  ))}
              </select>
            </label>
            <label className="block space-y-1.5 text-sm">
              <span>{t("collectors.alert.condition")}</span>
              <select
                className={field}
                value={alertRule.comparison}
                onChange={(event) =>
                  setAlertRule({
                    ...alertRule,
                    comparison: event.currentTarget.value as AlertComparison,
                  })
                }
              >
                <option value="below">{t("collectors.alert.below")}</option>
                <option value="atOrBelow">{t("collectors.alert.atOrBelow")}</option>
                <option value="above">{t("collectors.alert.above")}</option>
                <option value="atOrAbove">{t("collectors.alert.atOrAbove")}</option>
              </select>
            </label>
            <label className="block space-y-1.5 text-sm">
              <span>{t("collectors.alert.threshold")}</span>
              <input
                className={field}
                type="number"
                step="any"
                value={alertRule.threshold}
                onChange={(event) =>
                  setAlertRule({ ...alertRule, threshold: Number(event.currentTarget.value) })
                }
              />
            </label>
            <label className="block space-y-1.5 text-sm">
              <span>{t("collectors.alert.repeatInterval")}</span>
              <input
                className={field}
                type="number"
                min={15}
                max={43200}
                value={alertRule.frequencyMinutes}
                onChange={(event) =>
                  setAlertRule({
                    ...alertRule,
                    frequencyMinutes: Number(event.currentTarget.value),
                  })
                }
              />
            </label>
            <label className="flex items-center gap-3 text-sm">
              <input
                type="checkbox"
                checked={alertRule.enabled}
                onChange={(event) =>
                  setAlertRule({ ...alertRule, enabled: event.currentTarget.checked })
                }
              />
              {t("collectors.alert.notify")}
            </label>
            <button
              className={primaryButton}
              disabled={!alertRule.field || !Number.isFinite(alertRule.threshold)}
              onClick={() => {
                void collectors
                  .setAlertRule(tab.id, alertRule)
                  .then(() => setAlertOpen(false))
                  .catch((reason: unknown) => setError(appError(reason)));
              }}
            >
              {t("collectors.alert.save")}
            </button>
          </div>
        </BottomSheet>
      )}
      {error && (
        <p
          role="alert"
          className="mx-4 mt-4 rounded-xl border border-danger/40 p-3 text-sm text-danger"
        >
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
            onKeyDown={(event) => moveRovingFocus(event, "tab")}
            className="collector-tabs -mx-4 flex h-11 snap-x snap-mandatory scroll-px-4 gap-6 overflow-x-auto whitespace-nowrap border-b border-hair px-4"
          >
            {page.pages.map((entry, index) => (
              <button
                key={entry.id}
                id={`collector-page-tab-${entry.id}`}
                role="tab"
                aria-selected={page.page.id === entry.id}
                aria-controls="collector-page-panel"
                tabIndex={rovingStop(
                  index,
                  page.pages.findIndex((tab) => tab.id === page.page.id),
                )}
                onClick={() => setPageId(entry.id)}
                className={`min-h-11 shrink-0 snap-start border-b-2 px-1 text-sm font-medium ${page.page.id === entry.id ? "border-accent text-accent" : "border-transparent text-paper/65 hover:text-paper"}`}
              >
                {entry.title}
              </button>
            ))}
          </nav>
          <div
            role="tabpanel"
            id="collector-page-panel"
            aria-labelledby={`collector-page-tab-${page.page.id}`}
            className="collector-panel-grid grid grid-cols-12 gap-3"
          >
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
      {item &&
        createPortal(
          <ItemDetailView
            item={item}
            onClose={() => setItem(null)}
            onWatch={() =>
              void collectors
                .itemWatch(item.collectorId, item.key, !item.watched)
                .then(() => openItem(item.key))
                .catch((reason: unknown) => setError(appError(reason)))
            }
          />,
          document.body,
        )}
      {tools &&
        createPortal(
          <CollectorTools
            collectorId={tab.id}
            initialPanel={tools}
            onClose={() => setTools(null)}
          />,
          document.body,
        )}
      {removeConfirm && (
        <BottomSheet
          label={t(
            collector?.origin === "local"
              ? "collectors.removeConfirm"
              : "collectors.removeFromPage",
            {
              name: tab.name,
            },
          )}
          onClose={() => setRemoveConfirm(false)}
          list={menuList}
        >
          <div className="flex flex-col gap-2 px-5 pt-2 pb-[calc(var(--safe-bottom)+20px)]">
            <button
              type="button"
              className={`${dangerButton} min-h-11`}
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
              type="button"
              className={`${quietButton} min-h-11`}
              onClick={() => setRemoveConfirm(false)}
            >
              {t("common.cancel")}
            </button>
          </div>
        </BottomSheet>
      )}
    </section>
  );
}

/** The choice of how often a collector reads: the presets it may use, or a number of minutes. */
function IntervalSheet({
  minMinutes,
  current,
  onClose,
  onPick,
}: {
  minMinutes: number;
  current: number;
  onClose: () => void;
  onPick: (minutes: number) => void;
}) {
  const t = useT();
  const list = useRef<HTMLDivElement>(null);
  const presets = INTERVAL_PRESETS.filter((minutes) => minutes >= minMinutes);
  const custom = !presets.some((minutes) => minutes === current);
  const [typed, setTyped] = useState(custom ? String(current) : "");
  const minutes = Number(typed);
  const valid = Number.isInteger(minutes) && minutes >= minMinutes;
  return (
    <BottomSheet label={t("collectors.interval")} onClose={onClose} list={list}>
      <div
        ref={list}
        className="divide-y divide-hair overflow-y-auto overscroll-contain pb-[calc(var(--safe-bottom)+12px)]"
      >
        <p className="px-5 py-3 text-sm text-paper/60">
          {t("collectors.intervalFloor", { interval: formatInterval(minMinutes) })}
        </p>
        {presets.map((preset) => (
          <button
            key={preset}
            type="button"
            onClick={() => onPick(preset)}
            className={`flex w-full items-center justify-between gap-3 px-5 py-3.5 text-start text-base hover:bg-paper/[0.06] active:bg-paper/[0.08] desktop:py-2.5 desktop:text-[15px] ${preset === current ? "font-semibold text-accent" : "text-paper"}`}
          >
            {formatInterval(preset)}
            {preset === current && <CheckIcon />}
          </button>
        ))}
        <form
          className="flex items-center gap-2 px-5 py-3"
          onSubmit={(event) => {
            event.preventDefault();
            if (valid) onPick(minutes);
          }}
        >
          <input
            type="number"
            inputMode="numeric"
            aria-label={t("collectors.customInterval")}
            placeholder={t("collectors.customInterval")}
            min={minMinutes}
            step={1}
            value={typed}
            onChange={(event) => setTyped(event.target.value)}
            className={field}
          />
          <button type="submit" disabled={!valid} className={`${primaryButton} min-h-11 shrink-0`}>
            {t("common.save")}
          </button>
        </form>
      </div>
    </BottomSheet>
  );
}
