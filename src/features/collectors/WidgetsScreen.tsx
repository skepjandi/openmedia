import { useCallback, useEffect, useState } from "react";
import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { Screen } from "../../shared/Screen";
import { CheckIcon } from "../../shared/icons";
import { Group } from "../settings/ui";
import { collectors } from "./ipc";
import {
  relativeTime,
  sparklinePath,
  widgetDescriptionKey,
  widgetStatusKey,
  widgetTemplateKey,
} from "./logic";
import { StatusDot } from "./ui/StatusDot";
import type { WidgetEntry, WidgetSnapshot } from "./types";

export function WidgetsScreen() {
  const open = useApp((state) => state.sheet === "collector-widgets");
  const close = useApp((state) => state.closeSheet);
  const t = useT();
  const [snapshot, setSnapshot] = useState<WidgetSnapshot | null>(null);
  const [error, setError] = useState("");
  const refresh = useCallback(async () => {
    try {
      const next = await collectors.widgetsList();
      setSnapshot(next);
      setError("");
    } catch (reason) {
      setError(String(reason));
    }
  }, []);
  useEffect(() => {
    if (open) void Promise.resolve().then(refresh);
  }, [open, refresh]);
  if (!open) return null;
  const canPin = document.documentElement.dataset.platform === "android";
  async function perform(action: () => Promise<unknown>) {
    try {
      setError("");
      await action();
      await refresh();
    } catch (reason) {
      const text = String(reason);
      setError(text.includes("unsupported") ? t("collectors.widgetUnsupported") : text);
    }
  }
  const groups = new Map<string, WidgetEntry[]>();
  for (const widget of snapshot?.widgets ?? [])
    groups.set(widget.collectorId, [...(groups.get(widget.collectorId) ?? []), widget]);
  return (
    <Screen title={t("collectors.widgets")} closeLabel={t("common.back")} onClose={close} back>
      <main className="mx-auto w-full max-w-5xl space-y-6 p-4">
        <p className="max-w-2xl text-sm leading-relaxed text-paper/75">
          {t("collectors.widgets.explainer")}
        </p>
        {!canPin && document.documentElement.dataset.platform === "ios" && (
          <p className="rounded-xl border border-hair bg-paper/[.04] px-4 py-3 text-sm text-paper/75">
            {t("collectors.widgets.platformInstruction")}
          </p>
        )}
        {error && (
          <div
            role="alert"
            className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-danger/40 p-3"
          >
            <p className="min-w-0 flex-1">{error}</p>
            <button
              className="min-h-11 rounded-full border border-hair px-4"
              onClick={() => void refresh()}
            >
              {t("common.retry")}
            </button>
          </div>
        )}
        {snapshot === null && !error && (
          <div aria-busy="true" className="space-y-3">
            {[0, 1, 2].map((slot) => (
              <div
                key={slot}
                className="h-24 animate-pulse rounded-2xl border border-hair bg-paper/[.04]"
              />
            ))}
          </div>
        )}
        {snapshot?.widgets.length === 0 && (
          <p className="rounded-2xl border border-hair p-5 text-sm text-paper/75">
            {t("collectors.widgets.noWidgets")}
          </p>
        )}
        {[...groups].map(([collectorId, widgets]) => (
          <section key={collectorId} className="space-y-3">
            <h2 className="text-lg font-semibold">{widgets[0]?.collectorName}</h2>
            <Group>
              {widgets.map((widget) => {
                const isDefault =
                  snapshot?.default?.collectorId === widget.collectorId &&
                  snapshot.default.widgetId === widget.widgetId;
                const statusTone =
                  widget.status === "ok"
                    ? "good"
                    : widget.status === "stale"
                      ? "partial"
                      : widget.status === "error"
                        ? "broken"
                        : "off";
                const statusKey = widgetStatusKey(widget.status);
                return (
                  <article key={widget.widgetId} className="space-y-3 p-4">
                    <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-1">
                      <h3 className="font-medium">{widget.name}</h3>
                      <div className="flex items-center gap-2">
                        <StatusDot tone={statusTone} className="text-sm text-paper/80">
                          {t(statusKey ?? "collectors.statusOk")}
                        </StatusDot>
                        <span className="text-xs text-paper/65">
                          {t(widgetTemplateKey(widget.template))}
                        </span>
                      </div>
                    </div>
                    <p className="text-sm leading-snug text-paper/70">
                      {t(widgetDescriptionKey(widget.template))}
                    </p>
                    <div className="flex max-w-full flex-wrap items-start gap-4">
                      <div className="contents">
                        {(["small", "medium"] as const).map((size) => (
                          <div key={size} className="w-fit max-w-full shrink-0 snap-start">
                            <div className="w-fit max-w-full rounded-[28px] bg-paper/[.06] p-3">
                              <WidgetPreview widget={widget} size={size} />
                            </div>
                            <p className="mt-1 px-1 text-xs text-paper/65">
                              {t(`collectors.widget.size.${size}`)}
                            </p>
                          </div>
                        ))}
                      </div>
                      <div className="hidden w-fit max-w-full shrink-0 lg:block">
                        <div className="w-fit max-w-full rounded-[28px] bg-paper/[.06] p-3">
                          <WidgetPreview widget={widget} size="large" />
                        </div>
                        <p className="mt-1 px-1 text-xs text-paper/65">
                          {t("collectors.widget.size.large")}
                        </p>
                      </div>
                    </div>
                    <div className="flex flex-wrap items-center gap-2 pt-1">
                      <button
                        aria-pressed={isDefault}
                        className="inline-flex min-h-11 items-center gap-2 rounded-full border border-hair px-4 text-sm aria-pressed:border-accent/60 aria-pressed:text-paper"
                        onClick={() =>
                          void perform(() =>
                            collectors.widgetsSetDefault(widget.collectorId, widget.widgetId),
                          )
                        }
                      >
                        {isDefault && <CheckIcon />}
                        {t("collectors.useWidgetDefault")}
                      </button>
                      {canPin && (
                        <button
                          className="min-h-11 rounded-full border border-hair px-4 text-sm"
                          onClick={() =>
                            void perform(() =>
                              collectors.widgetsPin(widget.collectorId, widget.widgetId),
                            )
                          }
                        >
                          {t("collectors.addHomeWidget")}
                        </button>
                      )}
                    </div>
                  </article>
                );
              })}
            </Group>
          </section>
        ))}
      </main>
    </Screen>
  );
}
export function WidgetPreview({
  widget,
  size = "medium",
}: {
  widget: WidgetEntry;
  size?: "small" | "medium" | "large";
}) {
  const t = useT();
  const light = document.documentElement.dataset.theme === "light";
  const palette = light
    ? {
        background: "#F9F8F6",
        primary: "#171717",
        secondary: "#57534E",
        good: "#21633F",
        bad: "#A52A24",
        accent: "#315F95",
        neutral: "#4A5563",
      }
    : {
        background: "#1C1B19",
        primary: "#F5F3F0",
        secondary: "#B9B5AE",
        good: "#8CE0A8",
        bad: "#FF8A80",
        accent: "#9CC7F3",
        neutral: "#C1C9D2",
      };
  const dimensions =
    size === "small"
      ? "h-[155px] w-[155px]"
      : size === "large"
        ? "aspect-[330/345] w-[min(330px,calc(100vw-112px))]"
        : "aspect-[330/155] w-[min(330px,calc(100vw-112px))]";
  const frame = `flex min-w-0 ${dimensions} flex-col overflow-hidden rounded-[22px] border p-3 ${size === "small" ? "sm:p-3" : "p-4"}`;
  const style = {
    backgroundColor: palette.background,
    color: palette.primary,
    borderColor: `${palette.primary}24`,
  };
  const updated = widget.updatedAt
    ? t("collectors.itemUpdated", {
        time: relativeTime(widget.updatedAt).replace(/(\d)([smhd])\b/, "$1 $2"),
      })
    : null;
  const emptyText =
    widget.status === "off"
      ? t("collectors.widget.offHint")
      : widget.status === "error"
        ? t("collectors.widget.errorHint")
        : t("collectors.widget.emptyHint");
  const empty = (
    <div className={`${frame} justify-between`} style={style}>
      <p className="text-xs font-medium" style={{ color: palette.secondary }}>
        {widget.name}
      </p>
      <p className="text-sm leading-snug">{emptyText}</p>
      {updated && (
        <p className="text-xs" style={{ color: palette.secondary }}>
          {updated}
        </p>
      )}
    </div>
  );
  if (widget.status === "off" || widget.status === "empty" || widget.status === "error")
    return empty;
  if (widget.template === "stat" || widget.template === "spark") {
    if (!widget.headline) return empty;
    const values = widget.spark ?? [];
    return (
      <div className={`${frame} justify-between`} style={style}>
        <p className="truncate text-xs font-medium" style={{ color: palette.secondary }}>
          {widget.name}
        </p>
        <div className="min-w-0">
          <p className="truncate text-xs" style={{ color: palette.secondary }}>
            {widget.headline.label}
          </p>
          <strong className="block truncate text-2xl leading-tight">
            {widget.headline.value}
            {widget.headline.unit ? ` ${widget.headline.unit}` : ""}
          </strong>
          {widget.headline.delta && (
            <p
              className="text-xs leading-snug"
              style={{ color: palette[widget.headline.delta.tone] }}
            >
              {widget.headline.delta.text} {t("collectors.proposal.previousRun")}
            </p>
          )}
        </div>
        {widget.template === "spark" && values.length > 1 && (
          <svg
            viewBox="0 0 100 32"
            className="h-6 w-full"
            role="img"
            aria-label={t("collectors.trend", { count: values.length })}
          >
            <path d={sparklinePath(values)} fill="none" stroke={palette.accent} strokeWidth="2" />
          </svg>
        )}
        {updated && (
          <p className="text-xs" style={{ color: palette.secondary }}>
            {updated}
          </p>
        )}
      </div>
    );
  }
  if (widget.template === "metrics") {
    const tiles = widget.tiles ?? [];
    if (!tiles.length) return empty;
    return (
      <div className={`${frame} justify-between`} style={style}>
        <p className="truncate text-xs font-medium" style={{ color: palette.secondary }}>
          {widget.name}
        </p>
        <div className={`grid ${size === "small" ? "grid-cols-1" : "grid-cols-2"} gap-x-3 gap-y-2`}>
          {tiles.slice(0, size === "small" ? 2 : 4).map((tile) => (
            <div key={tile.label} className="min-w-0">
              <p className="truncate text-xs" style={{ color: palette.secondary }}>
                {tile.label}
              </p>
              <strong className="block truncate text-lg">
                {tile.value}
                {tile.unit ? ` ${tile.unit}` : ""}
              </strong>
              {tile.delta && (
                <span
                  className="block truncate text-xs"
                  style={{ color: palette[tile.delta.tone] }}
                >
                  {tile.delta.text}
                </span>
              )}
            </div>
          ))}
        </div>
        {updated && (
          <p className="text-xs" style={{ color: palette.secondary }}>
            {updated}
          </p>
        )}
      </div>
    );
  }
  const rows = widget.rows ?? [];
  if (rows.length === 0) return empty;
  return (
    <ul className={`${frame} justify-between`} style={style}>
      <li className="truncate text-xs font-medium" style={{ color: palette.secondary }}>
        {widget.name}
      </li>
      {rows.slice(0, size === "small" ? 3 : size === "medium" ? 4 : 5).map((row) => (
        <li key={row.title} className="flex min-w-0 items-center justify-between gap-2 py-1">
          <strong
            className={`min-w-0 flex-1 break-words leading-tight ${size === "small" ? "line-clamp-2 text-xs" : "text-sm"}`}
          >
            {row.title}
          </strong>
          <span
            className={`shrink-0 text-right ${size === "small" ? "max-w-[56px] whitespace-normal break-words text-xs leading-tight" : "text-sm"}`}
          >
            {row.value}
            {row.delta && (
              <span className="block text-xs" style={{ color: palette[row.delta.tone] }}>
                {row.delta.text}
              </span>
            )}
          </span>
        </li>
      ))}
      {updated && (
        <li className="text-xs" style={{ color: palette.secondary }}>
          {updated}
        </li>
      )}
    </ul>
  );
}
