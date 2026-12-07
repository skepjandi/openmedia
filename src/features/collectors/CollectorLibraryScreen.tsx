import { useEffect, useMemo, useState } from "react";
import { appError, selectSheetShown, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { Screen } from "../../shared/Screen";
import { CheckIcon } from "../../shared/icons";
import { collectors } from "./ipc";
import type { Collector, CollectorItem } from "./types";
import { formatInterval, libraryOriginKey, widgetTemplateKey } from "./logic";
import { field, Group, primaryBlockButton, quietBlockButton, quietButton } from "../settings/ui";

export function CollectorLibraryScreen() {
  const open = useApp(selectSheetShown("collector-library"));
  const covered = useApp((state) => state.sheet !== "collector-library");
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
  const [error, setError] = useState("");
  const [pending, setPending] = useState<string | null>(null);
  const openDashboardTab = useApp((state) => state.openDashboardTab);
  useEffect(() => {
    if (open)
      void collectors
        .list()
        .then(setItems)
        .catch((reason: unknown) => setError(appError(reason)));
  }, [open]);
  useEffect(() => {
    if (selected)
      void collectors
        .get(selected)
        .then(({ definition }) => setDetailState({ id: selected, definition }))
        .catch((reason: unknown) => setError(appError(reason)));
  }, [selected]);
  const detail = detailState?.id === selected ? detailState.definition : null;
  const detailItem = items.find((entry) => entry.id === selected);
  const filtered = useMemo(
    () =>
      items.filter(
        (item) =>
          (!tag || item.tags.includes(tag)) &&
          `${item.name} ${item.summary} ${item.tags.join(" ")}`
            .toLowerCase()
            .includes(query.toLowerCase()),
      ),
    [items, tag, query],
  );
  if (!open) return null;
  async function change(item: CollectorItem, add: boolean) {
    setError("");
    setPending(item.id);
    try {
      await (add ? collectors.add(item.id) : collectors.remove(item.id));
      setItems(await collectors.list());
    } catch (reason) {
      setError(appError(reason));
    } finally {
      setPending(null);
    }
  }
  const tags = [...new Set(items.flatMap((item) => item.tags))].sort();
  const errorNotice = error && (
    <p role="alert" className="rounded-xl border border-danger/40 p-3 text-sm text-danger">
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
        inert={covered || detail !== null}
      >
        <div className="space-y-4">
          {errorNotice}

          <div className="flex flex-wrap gap-2">
            <input
              aria-label={t("collectors.search")}
              placeholder={t("collectors.search")}
              className={field}
              value={query}
              onChange={(event) => setQuery(event.target.value)}
            />
          </div>
          <div className="flex flex-wrap gap-2">
            <button
              aria-pressed={!tag}
              onClick={() => setTag("")}
              className={`min-h-11 rounded-full border px-3 ${!tag ? "border-accent bg-accent text-on-accent" : "border-hair"}`}
            >
              {t("collectors.library.all")}
            </button>
            {tags.map((entry) => (
              <button
                key={entry}
                aria-pressed={tag === entry}
                onClick={() => setTag(tag === entry ? "" : entry)}
                className={`min-h-11 rounded-full border px-3 ${tag === entry ? "border-accent bg-accent text-on-accent" : "border-hair"}`}
              >
                {entry}
              </button>
            ))}
          </div>
          <Group>
            {filtered.map((item) => (
              <article key={item.id} className="flex items-center gap-2 pe-3">
                <button
                  onClick={() => setSelected(item.id)}
                  className="block min-h-11 min-w-0 flex-1 px-4 py-3 text-start hover:bg-paper/[.04] focus-visible:outline focus-visible:outline-2 focus-visible:outline-accent"
                >
                  <span className="flex flex-wrap items-center gap-2">
                    <span className="font-medium">{item.name}</span>
                    <span className="rounded-full border border-hair px-2 py-0.5 text-xs text-paper/70">
                      {t(libraryOriginKey(item.origin))}
                    </span>
                  </span>
                  <span className="mt-1 line-clamp-2 block text-sm text-paper/75">
                    {item.summary}
                  </span>
                  <span className="mt-2 flex flex-wrap gap-1.5">
                    {item.tags.map((entry) => (
                      <span
                        key={entry}
                        className="rounded-full bg-paper/[.07] px-2 py-0.5 text-xs text-paper/70"
                      >
                        {entry}
                      </span>
                    ))}
                  </span>
                </button>
                {item.added ? (
                  <span className="inline-flex min-h-11 shrink-0 items-center gap-1.5 px-2 text-sm text-good">
                    <CheckIcon />
                    {t("collectors.added")}
                  </span>
                ) : (
                  <button
                    className={`${quietButton} min-h-11 shrink-0`}
                    disabled={pending !== null}
                    onClick={() => void change(item, true)}
                  >
                    {pending === item.id ? t("collectors.adding") : t("collectors.add")}
                  </button>
                )}
              </article>
            ))}
          </Group>
          {filtered.length === 0 && (
            <p className="py-6 text-center text-sm text-paper/65">{t("collectors.noResults")}</p>
          )}
          <button className={`${quietButton} min-h-11`} onClick={() => openCollectorAssistant()}>
            {t("collectors.createAssistant")}
          </button>
        </div>
      </Screen>
      {detail && (
        <Screen
          title={detail.name}
          closeLabel={t("common.back")}
          onClose={() => setSelected(null)}
          back
          inert={covered}
        >
          <div className="space-y-4">
            {errorNotice}

            <section className="space-y-4">
              <p>{detail.meta.summary}</p>
              {detailItem?.added ? (
                <div className="space-y-2">
                  <p className="inline-flex items-center gap-1.5 text-sm text-good">
                    <CheckIcon />
                    {t("collectors.added")}
                  </p>
                  <button
                    className={primaryBlockButton}
                    onClick={() => openDashboardTab(detail.id, detail.name)}
                  >
                    {t("collectors.openDashboard")}
                  </button>
                  {detailItem.origin !== "local" && (
                    <button
                      className={quietBlockButton}
                      disabled={pending !== null}
                      onClick={() => void change(detailItem, false)}
                    >
                      {t("collectors.remove")}
                    </button>
                  )}
                </div>
              ) : (
                <button
                  className={primaryBlockButton}
                  disabled={pending !== null || !detailItem}
                  onClick={() => detailItem && void change(detailItem, true)}
                >
                  {pending === detail.id ? t("collectors.adding") : t("collectors.addToMine")}
                </button>
              )}
              <details className="rounded-2xl border border-hair bg-paper/[0.04] px-4">
                <summary className="flex min-h-11 cursor-pointer items-center font-medium">
                  {t("collectors.library.hosts")}
                </summary>
                <div className="space-y-3 pb-4">
                  <p>{detail.source.hosts.join(", ")}</p>
                  <p className="text-sm text-paper/75">{t("collectors.addressNotice")}</p>
                  <dl className="grid grid-cols-2 gap-3 text-sm">
                    <div>
                      <dt className="text-paper/70">{t("collectors.requestsPerRun")}</dt>
                      <dd>{detail.source.maxRequests}</dd>
                    </div>
                    <div>
                      <dt className="text-paper/70">{t("collectors.renderedPageRequired")}</dt>
                      <dd>
                        {detail.source.steps.some((step) => !!step.render)
                          ? t("collectors.library.yes")
                          : t("collectors.library.no")}
                      </dd>
                    </div>
                    <div>
                      <dt className="text-paper/70">{t("collectors.defaultInterval")}</dt>
                      <dd>{formatInterval(detail.schedule.everyMinutes)}</dd>
                    </div>
                  </dl>
                </div>
              </details>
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
                    {widget.name} · {t(widgetTemplateKey(widget.template))}
                  </li>
                ))}
              </ul>
            </section>
          </div>
        </Screen>
      )}
    </>
  );
}
