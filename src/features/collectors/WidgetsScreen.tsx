import { useEffect, useState } from "react";
import { selectLocale, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { Screen } from "../../shared/Screen";
import { collectors } from "./ipc";
import { sparklinePath } from "./logic";
import type { WidgetEntry, WidgetSnapshot } from "./types";

export function WidgetsScreen() {
  const open = useApp((state) => state.sheet === "collector-widgets");
  const close = useApp((state) => state.closeSheet);
  const t = useT();
  const locale = useApp(selectLocale);
  const [snapshot, setSnapshot] = useState<WidgetSnapshot | null>(null);
  const [error, setError] = useState("");
  const refresh = () =>
    collectors
      .widgetsList()
      .then(setSnapshot)
      .catch((reason: unknown) => setError(String(reason)));
  useEffect(() => {
    if (open) void refresh();
  }, [open]);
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
      <main className="mx-auto w-full max-w-3xl space-y-5 p-4">
        <p className="text-sm text-paper/65">{t("collectors.widgetsSavedData")}</p>
        {error && (
          <p role="alert" className="rounded-xl border border-danger/40 p-3">
            {error}
          </p>
        )}
        {[...groups].map(([collectorId, widgets]) => (
          <section key={collectorId} className="space-y-3">
            <h2 className="text-lg font-semibold">{widgets[0]?.collectorName}</h2>
            {widgets.map((widget) => (
              <article key={widget.widgetId} className="rounded-2xl border border-hair p-4">
                <h3 className="font-semibold">{widget.name}</h3>
                <div
                  className={`mt-3 min-h-24 rounded-xl p-3 ${widget.status === "error" ? "border border-danger/40" : "bg-ink/[.04]"}`}
                >
                  <p className="text-xs">
                    {widget.status} · {widget.template}
                  </p>
                  <WidgetPreview widget={widget} />
                </div>
                {widget.updatedAt && (
                  <p className="mt-2 text-xs">
                    {t("collectors.widgetUpdated", {
                      time: new Date(widget.updatedAt * 1000).toLocaleString(locale),
                    })}
                  </p>
                )}
                <div className="mt-3 flex flex-wrap gap-2">
                  <button
                    disabled={
                      snapshot?.default?.collectorId === widget.collectorId &&
                      snapshot.default.widgetId === widget.widgetId
                    }
                    className="min-h-11 rounded-xl bg-accent px-4 text-on-accent disabled:opacity-50"
                    onClick={() =>
                      void perform(() =>
                        collectors.widgetsSetDefault(widget.collectorId, widget.widgetId),
                      )
                    }
                  >
                    {t("collectors.useWidgetDefault")}
                  </button>
                  {canPin && (
                    <button
                      className="min-h-11 rounded-xl border border-hair px-4"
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
            ))}
          </section>
        ))}
      </main>
    </Screen>
  );
}
export function WidgetPreview({ widget }: { widget: WidgetEntry }) {
  const t = useT();
  const frame =
    "mt-2 min-h-20 w-full max-w-[320px] rounded-lg border border-hair bg-paper p-3 text-ink shadow-sm";
  const empty = (
    <div className={`${frame} flex items-center text-sm text-ink/70`}>
      {t("collectors.noSavedData")}
    </div>
  );
  if (widget.template === "stat")
    return widget.headline ? (
      <div className={frame}>
        <p className="truncate text-xs text-ink/70">{widget.headline.label}</p>
        <p className="mt-1 truncate text-2xl font-semibold">{widget.headline.value}</p>
        {widget.headline.delta && (
          <p className="mt-1 truncate text-xs">{widget.headline.delta.text}</p>
        )}
      </div>
    ) : (
      empty
    );
  if (widget.template === "spark") {
    const values = widget.spark ?? [];
    if (!widget.headline && values.length === 0) return empty;
    return (
      <div className={frame}>
        {widget.headline && (
          <div className="flex min-w-0 items-end justify-between gap-2">
            <span className="min-w-0">
              <span className="block truncate text-xs text-ink/70">{widget.headline.label}</span>
              <strong className="mt-1 block truncate text-xl">{widget.headline.value}</strong>
            </span>
            {widget.headline.delta && (
              <span className="shrink-0 text-xs">{widget.headline.delta.text}</span>
            )}
          </div>
        )}
        <svg
          viewBox="0 0 100 32"
          className="mt-2 h-8 w-full text-accent"
          role="img"
          aria-label={t("collectors.trend", { count: values.length })}
        >
          <path d={sparklinePath(values)} fill="none" stroke="currentColor" strokeWidth="2" />
          {values.length === 1 && <circle cx="50" cy="16" r="2.5" fill="currentColor" />}
        </svg>
      </div>
    );
  }
  if (widget.template === "metrics") {
    const tiles = widget.tiles ?? [];
    if (tiles.length === 0) return empty;
    return (
      <div className={`${frame} grid grid-cols-2 gap-x-3 gap-y-2`}>
        {tiles.map((tile) => (
          <div key={tile.label} className="min-w-0 border-l-2 border-accent/50 pl-2">
            <p className="truncate text-xs text-ink/70">{tile.label}</p>
            <strong className="block truncate text-sm">{tile.value}</strong>
            {tile.delta && <span className="block truncate text-xs">{tile.delta.text}</span>}
          </div>
        ))}
      </div>
    );
  }
  const rows = widget.rows ?? [];
  if (rows.length === 0) return empty;
  return (
    <ul className={`${frame} divide-y divide-hair`}>
      {rows.map((row) => (
        <li
          key={row.title}
          className="flex min-w-0 items-center justify-between gap-2 py-2 first:pt-0 last:pb-0"
        >
          <span className="min-w-0">
            <strong className="block truncate text-sm">{row.title}</strong>
            {row.subtitle && (
              <span className="block truncate text-xs text-ink/70">{row.subtitle}</span>
            )}
          </span>
          <span className="shrink-0 text-right text-sm tabular-nums">
            {row.value}
            {row.delta && <span className="block text-xs">{row.delta.text}</span>}
          </span>
        </li>
      ))}
    </ul>
  );
}
