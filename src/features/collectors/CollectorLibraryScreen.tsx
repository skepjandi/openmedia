import { useEffect, useMemo, useState } from "react";
import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { Screen } from "../../shared/Screen";
import { collectors } from "./ipc";
import type { Collector, CollectorItem } from "./types";
import { formatInterval } from "./logic";

export function CollectorLibraryScreen() {
  const open = useApp((state) => state.sheet === "collector-library");
  const close = useApp((state) => state.closeSheet);
  const openCollectorAssistant = useApp((state) => state.openCollectorAssistant);
  const t = useT();
  const [items, setItems] = useState<CollectorItem[]>([]);
  const [selected, setSelected] = useState<string | null>(null);
  const [detailState, setDetailState] = useState<{ id: string; definition: Collector } | null>(
    null,
  );
  const [query, setQuery] = useState("");
  const [tag, setTag] = useState("");
  const [origin, setOrigin] = useState("all");
  const [error, setError] = useState("");
  useEffect(() => {
    if (open)
      void collectors
        .list()
        .then(setItems)
        .catch((reason: unknown) => setError(String(reason)));
  }, [open]);
  useEffect(() => {
    if (selected)
      void collectors
        .get(selected)
        .then(({ definition }) => setDetailState({ id: selected, definition }))
        .catch((reason: unknown) => setError(String(reason)));
  }, [selected]);
  const detail = detailState?.id === selected ? detailState.definition : null;
  const filtered = useMemo(
    () =>
      items.filter(
        (item) =>
          (origin === "all" || item.origin === origin) &&
          (!tag || item.tags.includes(tag)) &&
          `${item.name} ${item.summary} ${item.tags.join(" ")}`
            .toLowerCase()
            .includes(query.toLowerCase()),
      ),
    [items, origin, tag, query],
  );
  if (!open) return null;
  async function enable(item: CollectorItem) {
    try {
      setError("");
      await collectors.setEnabled(item.id, true);
      setItems(await collectors.list());
    } catch (reason) {
      setError(String(reason));
    }
  }
  const tags = [...new Set(items.flatMap((item) => item.tags))].sort();
  const errorNotice = error && (
    <p role="alert" className="rounded-xl border border-danger/40 p-3">
      {error}
    </p>
  );
  // The list stays under an open detail, so the back swipe drags the detail off a page, not off the site.
  return (
    <>
      <Screen
        title={t("collectors.library.title")}
        closeLabel={t("common.back")}
        onClose={close}
        back
        inert={detail !== null}
      >
        <main className="mx-auto w-full max-w-3xl space-y-4 p-4">
          {errorNotice}

          <div className="flex flex-wrap gap-2">
            <input
              aria-label={t("collectors.search")}
              placeholder={t("collectors.search")}
              className="min-h-11 flex-1 rounded-xl border border-hair bg-transparent px-3"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
            />
            <label className="flex min-h-11 items-center gap-2">
              Origin
              <select
                className="min-h-11 rounded-xl border border-hair bg-paper px-2"
                value={origin}
                onChange={(event) => setOrigin(event.target.value)}
              >
                <option value="all">All</option>
                {["official", "community", "local"].map((entry) => (
                  <option key={entry}>{entry}</option>
                ))}
              </select>
            </label>
          </div>
          <div className="flex flex-wrap gap-2">
            {tags.map((entry) => (
              <button
                key={entry}
                onClick={() => setTag(tag === entry ? "" : entry)}
                className={`min-h-11 rounded-full border px-3 ${tag === entry ? "border-accent bg-accent text-on-accent" : "border-hair"}`}
              >
                {entry}
              </button>
            ))}
          </div>
          {filtered.map((item) => (
            <button
              key={item.id}
              onClick={() => setSelected(item.id)}
              className="block w-full rounded-2xl border border-hair p-4 text-left"
            >
              <span className="font-semibold">{item.name}</span>
              <span className="ml-2 text-xs text-paper/60">{item.origin}</span>
              <p className="mt-1 text-sm text-paper/65">{item.summary}</p>
              <p className="mt-2 text-xs">{item.tags.join(" · ")}</p>
            </button>
          ))}
          <button
            className="min-h-11 rounded-xl bg-accent px-4 text-on-accent"
            onClick={() => openCollectorAssistant()}
          >
            {t("collectors.createAssistant")}
          </button>
        </main>
      </Screen>
      {detail && (
        <Screen
          title={detail.name}
          closeLabel={t("common.back")}
          onClose={() => setSelected(null)}
          back
        >
          <main className="mx-auto w-full max-w-3xl space-y-4 p-4">
            {errorNotice}

            <section className="space-y-4 rounded-2xl border border-hair p-5">
              <p>{detail.meta.summary}</p>
              <h2 className="font-semibold">{t("collectors.library.hosts")}</h2>
              <p>{detail.source.hosts.join(", ")}</p>
              <p className="text-sm text-paper/65">{t("collectors.addressNotice")}</p>
              <dl className="grid grid-cols-2 gap-3 text-sm">
                <div>
                  <dt className="text-paper/60">{t("collectors.requestsPerRun")}</dt>
                  <dd>{detail.source.maxRequests}</dd>
                </div>
                <div>
                  <dt className="text-paper/60">{t("collectors.renderedPageRequired")}</dt>
                  <dd>
                    {detail.source.steps.some((step) => !!step.render)
                      ? t("collectors.library.yes")
                      : t("collectors.library.no")}
                  </dd>
                </div>
                <div>
                  <dt className="text-paper/60">{t("collectors.defaultInterval")}</dt>
                  <dd>{formatInterval(detail.schedule.everyMinutes)}</dd>
                </div>
              </dl>
              <h2 className="font-semibold">{t("collectors.library.fields")}</h2>
              <ul className="divide-y divide-hair">
                {detail.record.fields.map((field) => (
                  <li key={field.name} className="flex justify-between py-2">
                    <span>
                      {field.label} <span className="text-xs text-paper/60">{field.type}</span>
                    </span>
                    <span className="text-xs">
                      {field.track ? t("collectors.tracked") : t("collectors.notTracked")}
                      {field.sensitive ? ` · ${t("collectors.library.sensitive")}` : ""}
                    </span>
                  </li>
                ))}
              </ul>
              <h2 className="font-semibold">{t("collectors.pagesAndWidgets")}</h2>
              <ul>
                {detail.dashboard.pages.map((page) => (
                  <li key={page.id}>
                    {page.title} · {t("collectors.pageCount", { count: page.panels.length })}
                  </li>
                ))}
              </ul>
              <ul>
                {detail.widgets.map((widget) => (
                  <li key={widget.id}>
                    {widget.name} · {widget.template}
                  </li>
                ))}
              </ul>
              <button
                className="min-h-11 rounded-xl bg-accent px-4 text-on-accent"
                onClick={() => {
                  const item = items.find((entry) => entry.id === detail.id);
                  if (item) void enable(item);
                }}
              >
                {t("collectors.enableCollector")}
              </button>
            </section>
          </main>
        </Screen>
      )}
    </>
  );
}
