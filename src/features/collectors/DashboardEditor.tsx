import { formatDashboardError, insertAtSelection } from "./dashboardLogic";
import { useEffect, useRef, useState } from "react";
import {
  collectors,
  dashboards,
  type Collector,
  type Dashboard,
  type DashboardPreview,
  type DashboardItem,
} from "./ipc";

export function DashboardEditor({
  draft: initial,
  templates,
  onClose,
  onSaved,
}: {
  draft: Dashboard;
  templates: DashboardItem[];
  onClose: () => void;
  onSaved: (dashboard: Dashboard) => void;
}) {
  const [draft, setDraft] = useState(initial);
  const [items, setItems] = useState<Collector[]>([]);
  const [preview, setPreview] = useState<DashboardPreview | null>(null);
  const [error, setError] = useState("");
  const html = useRef<HTMLTextAreaElement>(null);
  const css = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    void collectors
      .list()
      .then(setItems)
      .catch((e: unknown) => setError(String(e)));
  }, []);
  useEffect(() => {
    const timer = window.setTimeout(() => {
      void dashboards
        .preview(draft)
        .then(setPreview)
        .catch((e: unknown) => setError(formatDashboardError(String(e))));
    }, 300);
    return () => window.clearTimeout(timer);
  }, [draft]);
  const set = (patch: Partial<Dashboard>) => setDraft((value) => ({ ...value, ...patch }));
  const insertBinding = (binding: string) => {
    const target = html.current;
    if (!target) return;
    const insertion = insertAtSelection(
      draft.html,
      target.selectionStart,
      target.selectionEnd,
      binding,
    );
    set({ html: insertion.text });
    requestAnimationFrame(() => {
      target.focus();
      target.setSelectionRange(insertion.cursor, insertion.cursor);
    });
  };
  const save = async () => {
    try {
      await dashboards.save(draft);
      onSaved(draft);
    } catch (e) {
      setError(String(e));
    }
  };
  const remove = async () => {
    try {
      await dashboards.deleteLocal(draft.id);
      onClose();
    } catch (e) {
      setError(String(e));
    }
  };
  return (
    <div
      className="absolute inset-0 z-40 flex flex-col bg-paper text-ink"
      role="dialog"
      aria-modal="true"
      aria-label="Dashboard editor"
    >
      <header className="flex items-center justify-between border-b border-ink/10 p-3">
        <h2 className="font-semibold">Edit dashboard</h2>
        <div className="flex gap-2">
          <button className="rounded bg-ink/10 px-3 py-2" onClick={onClose}>
            Close
          </button>
          <button className="rounded bg-accent px-3 py-2" onClick={() => void save()}>
            Save
          </button>
        </div>
      </header>
      <div className="grid min-h-0 flex-1 grid-cols-1 gap-3 overflow-y-auto p-3 lg:grid-cols-2">
        <div className="flex min-h-0 flex-col gap-2">
          <label>
            Name
            <input
              className="ml-2 rounded border border-ink/20 bg-transparent px-2 py-1"
              value={draft.name}
              onChange={(e) => set({ name: e.target.value })}
            />
          </label>
          <label>
            Template
            <select
              className="ml-2 rounded border border-ink/20 bg-transparent px-2 py-1"
              value=""
              onChange={(e) => {
                const id = e.target.value;
                if (id)
                  void dashboards
                    .get(id)
                    .then((d) => set({ html: d.html, css: d.css, collectors: d.collectors }))
                    .catch((x: unknown) => setError(String(x)));
              }}
            >
              <option value="">Choose a bundled template</option>
              {templates
                .filter((t) => t.origin !== "local")
                .map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.name}
                  </option>
                ))}
            </select>
          </label>
          <fieldset className="flex flex-wrap gap-2">
            <legend>Collectors</legend>
            {items.map((item) => (
              <label key={item.id} className="text-sm">
                <input
                  type="checkbox"
                  checked={draft.collectors.includes(item.id)}
                  onChange={(e) =>
                    set({
                      collectors: e.target.checked
                        ? [...draft.collectors, item.id]
                        : draft.collectors.filter((id) => id !== item.id),
                    })
                  }
                />{" "}
                {item.name}
              </label>
            ))}
          </fieldset>
          <div className="flex flex-wrap gap-1">
            <span className="w-full text-sm font-medium">Insert binding</span>
            {items
              .filter((item) => draft.collectors.includes(item.id))
              .flatMap((item) =>
                item.fields
                  .filter((field) => !field.sensitive)
                  .map((field) => (
                    <span key={`${item.id}.${field.name}`} className="flex gap-1">
                      <button
                        className="rounded bg-ink/10 px-2 py-1 text-xs"
                        onClick={() => insertBinding(`{{${item.id}.${field.name}}}`)}
                      >
                        {item.name}.{field.name}
                      </button>
                      <button
                        title="Insert sparkline"
                        className="rounded bg-ink/10 px-2 py-1 text-xs"
                        onClick={() => insertBinding(`{{spark:${item.id}.${field.name}:30}}`)}
                      >
                        spark
                      </button>
                      <button
                        title="Insert chart"
                        className="rounded bg-ink/10 px-2 py-1 text-xs"
                        onClick={() => insertBinding(`{{chart:${item.id}.${field.name}:30}}`)}
                      >
                        chart
                      </button>
                      <button
                        title="Insert table"
                        className="rounded bg-ink/10 px-2 py-1 text-xs"
                        onClick={() => insertBinding(`{{table:${item.id}.${field.name}:30}}`)}
                      >
                        table
                      </button>
                      <button
                        title="Insert age"
                        className="rounded bg-ink/10 px-2 py-1 text-xs"
                        onClick={() => insertBinding(`{{age:${item.id}}}`)}
                      >
                        age
                      </button>
                    </span>
                  )),
              )}
          </div>
          <label className="flex min-h-40 flex-1 flex-col">
            HTML
            <textarea
              ref={html}
              className="min-h-40 flex-1 resize-y rounded border border-ink/20 bg-white/5 p-2 font-mono text-xs"
              value={draft.html}
              onChange={(e) => set({ html: e.target.value })}
            />
          </label>
          <label className="flex min-h-28 flex-col">
            CSS
            <textarea
              ref={css}
              className="min-h-28 resize-y rounded border border-ink/20 bg-white/5 p-2 font-mono text-xs"
              value={draft.css}
              onChange={(e) => set({ css: e.target.value })}
            />
          </label>
          {error && (
            <p role="alert" className="text-sm text-red-700">
              {error}
            </p>
          )}
          {preview?.errors.map((message) => (
            <p role="alert" key={message} className="text-sm text-red-700">
              {formatDashboardError(message)}
            </p>
          ))}
          <button
            className="self-start rounded bg-red-700 px-3 py-2 text-white"
            onClick={() => void remove()}
          >
            Delete
          </button>
        </div>
        <section className="flex min-h-64 flex-col overflow-hidden rounded border border-ink/15">
          <h3 className="border-b border-ink/10 p-2 font-medium">Live preview</h3>
          {preview?.html ? (
            <iframe
              title="Dashboard live preview"
              sandbox=""
              srcDoc={preview.html}
              className="min-h-64 flex-1 border-0"
            />
          ) : (
            <p className="p-3 text-sm">Preview unavailable until the draft is valid.</p>
          )}
        </section>
      </div>
    </div>
  );
}
