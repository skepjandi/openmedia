import { useEffect, useState } from "react";
import { useApp } from "../../app/store";
import { dashboards, type DashboardItem, type DashboardRender } from "./ipc";
import { useT } from "../../i18n/useT";

export function DashboardsLibraryTab() {
  const t = useT();
  const openTab = useApp((state) => state.openDashboardTab);
  const [items, setItems] = useState<DashboardItem[]>([]);
  const [selected, setSelected] = useState<string | null>(null);
  const [preview, setPreview] = useState<DashboardRender | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    void dashboards
      .list()
      .then((next) => {
        if (cancelled) return;
        setItems(next);
        setSelected(next[0]?.id ?? null);
      })
      .catch((reason: unknown) => {
        if (!cancelled) setError(reason instanceof Error ? reason.message : String(reason));
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!selected) return;
    let cancelled = false;
    void dashboards
      .render(selected)
      .then((next) => {
        if (!cancelled) setPreview(next);
      })
      .catch((reason: unknown) => {
        if (!cancelled) setError(reason instanceof Error ? reason.message : String(reason));
      });
    return () => {
      cancelled = true;
    };
  }, [selected]);

  const current = items.find((item) => item.id === selected);
  const duplicate = async () => {
    if (!current) return;
    try {
      const copy = (await dashboards.duplicate(current.id)) as { id: string; name: string };
      setItems(await dashboards.list());
      openTab(copy.id, copy.name);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    }
  };

  return (
    <section className="grid min-h-0 grid-cols-1 gap-4 p-4 md:grid-cols-[17rem_minmax(0,1fr)]">
      <div className="min-h-0 overflow-y-auto">
        <h2 className="mb-3 text-lg font-semibold">{t("dashboards.title")}</h2>
        <div className="flex flex-col gap-2">
          {items.map((item) => (
            <button
              key={item.id}
              type="button"
              onClick={() => {
                setSelected(item.id);
                setError(null);
              }}
              aria-pressed={selected === item.id}
              className="rounded-lg border border-paper/15 p-3 text-left aria-pressed:border-accent focus-visible:outline focus-visible:outline-2"
            >
              <span className="block font-medium">{item.name}</span>
              <span className="mt-1 block text-sm text-paper/55">{item.summary}</span>
              <span className="mt-2 block text-xs text-paper/40">{item.origin}</span>
            </button>
          ))}
          {items.length === 0 && <p className="text-sm text-paper/55">{t("dashboards.empty")}</p>}
        </div>
      </div>
      <div className="flex min-h-64 min-w-0 flex-col overflow-hidden rounded-xl border border-paper/15">
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-paper/10 p-3">
          <h3 className="font-semibold">{current?.name ?? t("dashboards.preview")}</h3>
          <div className="flex gap-2">
            {current && (
              <button
                type="button"
                className="rounded-md bg-paper/10 px-3 py-2 text-sm focus-visible:outline focus-visible:outline-2"
                onClick={() => openTab(current.id, current.name)}
              >
                {t("dashboards.open")}
              </button>
            )}
            {current && (
              <button
                type="button"
                className="rounded-md bg-accent px-3 py-2 text-sm text-ink focus-visible:outline focus-visible:outline-2"
                onClick={() => void duplicate()}
              >
                {t("dashboards.duplicate")}
              </button>
            )}
          </div>
        </div>
        {error && (
          <p className="p-3 text-sm text-red-300" role="alert">
            {error}
          </p>
        )}
        {selected && preview && (
          <iframe
            title={`${current?.name ?? t("dashboards.preview")} ${t("dashboards.preview")}`}
            sandbox=""
            srcDoc={preview.html}
            className="min-h-0 flex-1 border-0 bg-paper"
          />
        )}
      </div>
    </section>
  );
}
