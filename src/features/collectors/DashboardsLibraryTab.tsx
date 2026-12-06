import { useEffect, useState } from "react";
import { useApp } from "../../app/store";
import { dashboards, type Dashboard, type DashboardItem, type DashboardRender } from "./ipc";
import { useT } from "../../i18n/useT";
import { DashboardEditor } from "./DashboardEditor";
import { useEntitlementStore } from "../paywall/store";
import { useShare, errorKey } from "../library/shareFlow";
import { share } from "../library/ipc";

export function DashboardsLibraryTab() {
  const t = useT();
  const isPro = useEntitlementStore((state) => state.status === "pro");
  const [editing, setEditing] = useState<Dashboard | null>(null);
  const openTab = useApp((state) => state.openDashboardTab);
  const [items, setItems] = useState<DashboardItem[]>([]);
  const [selected, setSelected] = useState<string | null>(null);
  const [preview, setPreview] = useState<DashboardRender | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [shareDefinition, setShareDefinition] = useState<string | null>(null);
  const { flow, begin, cancel, reset } = useShare();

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
  const duplicate = async (id = current?.id) => {
    if (!id) return;
    try {
      const copy = await dashboards.duplicate(id);
      setItems(await dashboards.list());
      setEditing(copy);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    }
  };

  return (
    <section className="grid min-h-0 grid-cols-1 gap-4 p-4 md:grid-cols-[17rem_minmax(0,1fr)]">
      <div className="min-h-0 overflow-y-auto">
        <button
          type="button"
          className="mb-3 rounded-md bg-accent px-3 py-2 text-sm text-ink"
          disabled={!isPro}
          onClick={() => {
            const first = items.find((item) => item.origin !== "local");
            if (first) void duplicate(first.id);
          }}
        >
          New dashboard
        </button>
        <h2 className="mb-3 text-lg font-semibold">{t("dashboards.title")}</h2>
        <div className="flex flex-col gap-2">
          {items.map((item) => (
            <button
              key={item.id}
              type="button"
              onClick={() => {
                setSelected(item.id);
                setError(null);
                setShareDefinition(null);
                reset();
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
            {current?.origin === "local" && flow.phase === "idle" && shareDefinition === null && (
              <button
                type="button"
                className="rounded-md border border-paper/20 px-3 py-2 text-sm focus-visible:outline focus-visible:outline-2"
                onClick={() =>
                  void dashboards
                    .sharePreview(current.id)
                    .then(setShareDefinition)
                    .catch((reason: unknown) =>
                      setError(reason instanceof Error ? reason.message : String(reason)),
                    )
                }
              >
                {t("dashboards.share")}
              </button>
            )}
          </div>
        </div>
        {shareDefinition !== null && (
          <div className="space-y-3 border-b border-paper/10 p-3">
            <p className="text-sm text-paper/70">{t("dashboards.shareWhatSent")}</p>
            <pre className="max-h-48 overflow-auto rounded-xl border border-paper/10 p-3 text-xs">
              {shareDefinition}
            </pre>
            {flow.phase === "idle" && (
              <div className="flex gap-2">
                <button
                  type="button"
                  className="rounded-md bg-accent px-3 py-2 text-sm text-ink"
                  onClick={() => begin(() => dashboards.shareStart(shareDefinition))}
                >
                  {t("collectors.shareStart")}
                </button>
                <button
                  type="button"
                  className="rounded-md px-3 py-2 text-sm"
                  onClick={() => {
                    setShareDefinition(null);
                    reset();
                  }}
                >
                  {t("common.cancel")}
                </button>
              </div>
            )}
            {flow.phase === "starting" && <p role="status">{t("dashboards.shareWhatSent")}</p>}
            {flow.phase === "polling" && (
              <div className="flex items-center gap-3" role="status">
                <p>
                  {flow.status?.state === "working"
                    ? t("dashboards.shareWhatSent")
                    : t("share.github.waiting")}
                </p>
                <button type="button" onClick={cancel}>
                  {t("common.cancel")}
                </button>
              </div>
            )}
            {flow.phase === "done" && (
              <div className="flex flex-wrap items-center gap-2">
                <p role="status">{t("share.github.afterReview")}</p>
                {flow.prUrl && (
                  <button type="button" onClick={() => void share.open(flow.id)}>
                    {t("share.github.see")}
                  </button>
                )}
                <button type="button" onClick={reset}>
                  {t("common.done")}
                </button>
              </div>
            )}
            {(flow.phase === "failed" || flow.phase === "timeout") && (
              <div role="alert" className="space-y-2">
                <p>
                  {flow.phase === "timeout"
                    ? t("share.github.error.timeout")
                    : flow.errorCode === "invalid" && flow.error
                      ? flow.error
                      : t(errorKey(flow.errorCode))}
                </p>
                <button type="button" onClick={reset}>
                  {t("share.github.tryAgain")}
                </button>
              </div>
            )}
            {flow.phase === "refused" && (
              <div role="alert" className="flex items-center gap-2">
                <p>{flow.message}</p>
                <button type="button" onClick={reset}>
                  {t("share.github.tryAgain")}
                </button>
              </div>
            )}
          </div>
        )}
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
      {editing && (
        <DashboardEditor
          draft={editing}
          templates={items}
          onClose={() => setEditing(null)}
          onSaved={(saved) => {
            setEditing(null);
            setItems((all) =>
              all.map((item) =>
                item.id === saved.id
                  ? { ...item, name: saved.name, summary: saved.meta.summary }
                  : item,
              ),
            );
          }}
        />
      )}
    </section>
  );
}
