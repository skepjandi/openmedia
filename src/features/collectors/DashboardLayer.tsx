import { useEffect, useState } from "react";
import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import {
  dashboards,
  collectors,
  type Collector,
  type DashboardItem,
  type DashboardRender,
  type Dashboard,
} from "./ipc";
import { DashboardEditor } from "./DashboardEditor";
import { useEntitlementStore } from "../paywall/store";

export function DashboardLayer() {
  const activeId = useApp((state) => state.activeDashboardId);
  const tab = useApp((state) => state.dashboardTabs.find((entry) => entry.id === activeId));
  const close = useApp((state) => state.closeDashboardTab);
  const [rendered, setRendered] = useState<DashboardRender | null>(null);
  const [items, setItems] = useState<Collector[]>([]);
  const [error, setError] = useState<string | null>(null);
  const t = useT();
  const isPro = useEntitlementStore((state) => state.status === "pro");
  const [templates, setTemplates] = useState<DashboardItem[]>([]);
  const [editing, setEditing] = useState<Dashboard | null>(null);
  useEffect(() => {
    void dashboards
      .list()
      .then(setTemplates)
      .catch((reason: unknown) => setError(String(reason)));
  }, []);

  useEffect(() => {
    if (!tab) return;
    let cancelled = false;
    const refresh = () => {
      void Promise.all([dashboards.render(tab.id), collectors.list()])
        .then(([next, nextItems]) => {
          if (cancelled) return;
          setRendered(next);
          setItems(nextItems);
          setError(null);
        })
        .catch((reason: unknown) => {
          if (!cancelled) setError(reason instanceof Error ? reason.message : String(reason));
        });
    };
    refresh();
    const timer = window.setInterval(refresh, 60_000);
    let unlisten: (() => void) | undefined;
    void collectors.onChanged(refresh).then((stop) => {
      if (cancelled) stop();
      else unlisten = stop;
    });
    return () => {
      cancelled = true;
      window.clearInterval(timer);
      unlisten?.();
    };
  }, [tab]);

  if (!tab) return null;
  const missing = new Set(rendered?.missing ?? []);
  return (
    <section className="pointer-events-auto absolute inset-0 z-20 flex flex-col bg-paper text-ink">
      <header className="flex min-h-12 items-center justify-between border-b border-ink/10 px-4">
        <h1 className="truncate font-semibold">{tab.name}</h1>
        {isPro && (
          <button
            type="button"
            className="rounded bg-accent px-3 py-2 text-sm text-ink"
            onClick={() =>
              void dashboards
                .duplicate(tab.id)
                .then(setEditing)
                .catch((reason: unknown) => setError(String(reason)))
            }
          >
            {t("dashboards.duplicate")}
          </button>
        )}
        <button
          type="button"
          className="rounded px-3 py-2 focus-visible:outline focus-visible:outline-2"
          onClick={() => close(tab.id)}
        >
          {t("tabs.close")}
        </button>
      </header>
      {missing.size > 0 && (
        <div
          className="flex flex-wrap items-center gap-2 border-b border-ink/10 px-4 py-3"
          role="status"
        >
          {items
            .filter((item) => missing.has(item.id))
            .map((item) => (
              <div
                key={item.id}
                className="flex items-center gap-2 rounded-md border border-ink/15 p-2"
              >
                <p className="max-w-48 text-xs text-ink/65">
                  {item.name}: {item.hosts.join(", ")}
                </p>
                <button
                  type="button"
                  disabled={!item.available}
                  className="rounded-md bg-ink px-3 py-2 text-sm text-paper focus-visible:outline focus-visible:outline-2 disabled:opacity-50"
                  onClick={() =>
                    void collectors
                      .setEnabled(item.id, true)
                      .catch((reason: unknown) => setError(String(reason)))
                  }
                >
                  {item.available
                    ? t("collectors.enabled", { name: item.name })
                    : t("collectors.proRequired")}
                </button>
              </div>
            ))}
        </div>
      )}
      {error && (
        <p className="px-4 py-3 text-sm text-red-700" role="alert">
          {error}
        </p>
      )}
      {rendered ? (
        <iframe
          title={tab.name}
          sandbox=""
          srcDoc={rendered.html}
          className="min-h-0 flex-1 border-0"
        />
      ) : (
        <div
          className="grid min-h-0 flex-1 place-items-center text-sm text-ink/60"
          aria-live="polite"
        >
          {error ?? t("collectors.title")}
        </div>
      )}
      {editing && (
        <DashboardEditor
          draft={editing}
          templates={templates}
          onClose={() => setEditing(null)}
          onSaved={() => {
            setEditing(null);
            void dashboards.render(tab.id).then(setRendered);
          }}
        />
      )}
    </section>
  );
}
