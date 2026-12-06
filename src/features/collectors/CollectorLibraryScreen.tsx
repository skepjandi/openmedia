import { useCallback, useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { Screen } from "../../shared/Screen";
import { collectors, type Collector } from "./ipc";
import { collectorError } from "./logic";
import {
  collectorLibraryStatus,
  filterCollectors,
  type CollectorLibraryFilters,
} from "./libraryLogic";
import { DashboardsLibraryTab } from "./DashboardsLibraryTab";

const DEFAULT_FILTERS: CollectorLibraryFilters = {
  origin: "all",
  source: "all",
  status: "all",
  query: "",
};

export function CollectorLibraryScreen() {
  const open = useApp((state) => state.sheet === "collector-library");
  return open ? <CollectorLibraryBody /> : null;
}

function CollectorLibraryBody() {
  const closeSheet = useApp((state) => state.closeSheet);
  const openSheet = useApp((state) => state.openSheet);
  const t = useT();
  const [items, setItems] = useState<Collector[]>([]);
  const [filters, setFilters] = useState(DEFAULT_FILTERS);
  const [selected, setSelected] = useState<string | null>(null);
  const [tab, setTab] = useState<"collectors" | "dashboards">("collectors");
  const [error, setError] = useState("");
  const refresh = useCallback(
    () =>
      collectors
        .list()
        .then((next) => {
          setItems(next);
          setError("");
        })
        .catch((reason: unknown) => setError(String(reason))),
    [],
  );

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const detail = items.find((item) => item.id === selected);
  const visible = useMemo(() => filterCollectors(items, filters), [items, filters]);

  async function toggle(item: Collector) {
    if (!item.enabled) {
      const disclosure =
        `${t("collectors.contacts")} ${item.hosts.join(", ")}; ${t("collectors.addressNotice")}` +
        (item.hasScript ? ` ${t("collectors.scriptNotice")}` : "");
      if (!window.confirm(disclosure)) return;
    }
    try {
      await collectors.setEnabled(item.id, !item.enabled);
      setError("");
      await refresh();
    } catch (reason) {
      setError(collectorError(String(reason)));
    }
  }

  const notice = error && (
    <p role="alert" className="mb-3 rounded-xl border border-red-400/40 p-3 text-sm text-red-300">
      {error === "pro-required" ? t("collectors.proRequired") : error}
    </p>
  );

  // The list stays under an open detail, so the back swipe drags the detail off a page, not off the site.
  return (
    <>
      <Screen
        title={t("collectors.library.title")}
        closeLabel={t("common.back")}
        onClose={closeSheet}
        back
        pageKey={tab}
        inert={detail !== undefined}
      >
        <div
          className="mb-5 inline-flex rounded-xl border border-hair p-1"
          role="tablist"
          aria-label={t("collectors.library.title")}
        >
          <button
            type="button"
            role="tab"
            aria-selected={tab === "collectors"}
            onClick={() => setTab("collectors")}
            className={`rounded-lg px-3 py-2 text-sm ${
              tab === "collectors" ? "bg-paper/10 text-paper" : "text-paper/60"
            }`}
          >
            {t("collectors.title")}
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === "dashboards"}
            onClick={() => setTab("dashboards")}
            className={`rounded-lg px-3 py-2 text-sm ${
              tab === "dashboards" ? "bg-paper/10 text-paper" : "text-paper/60"
            }`}
          >
            {t("collectors.library.dashboards")}
          </button>
        </div>
        {notice}
        {tab === "collectors" && (
          <>
            <button
              type="button"
              className="mb-4 text-sm text-accent"
              onClick={() => openSheet("collectors")}
            >
              {t("collectors.library.manage")}
            </button>
            <input
              type="search"
              value={filters.query}
              onChange={(event) =>
                setFilters((current) => ({ ...current, query: event.currentTarget.value }))
              }
              placeholder={t("collectors.search")}
              aria-label={t("collectors.search")}
              className="mb-3 w-full rounded-xl border border-hair bg-paper/[0.04] px-3 py-2 text-sm"
            />
            <div className="mb-4 grid grid-cols-1 gap-2 sm:grid-cols-3">
              <FilterSelect
                label={t("library.filterKind.origin")}
                value={filters.origin}
                onChange={(value) =>
                  setFilters((current) => ({
                    ...current,
                    origin: value as CollectorLibraryFilters["origin"],
                  }))
                }
              >
                <option value="all">{t("collectors.library.all")}</option>
                <option value="official">{t("collectors.origin.official")}</option>
                <option value="community">{t("collectors.origin.community")}</option>
                <option value="local">{t("collectors.origin.local")}</option>
              </FilterSelect>
              <FilterSelect
                label={t("library.filterKind.type")}
                value={filters.source}
                onChange={(value) =>
                  setFilters((current) => ({
                    ...current,
                    source: value as CollectorLibraryFilters["source"],
                  }))
                }
              >
                <option value="all">{t("collectors.library.all")}</option>
                <option value="http">{t("collectors.library.http")}</option>
                <option value="page">{t("collectors.library.page")}</option>
              </FilterSelect>
              <FilterSelect
                label={t("library.filterKind.status")}
                value={filters.status}
                onChange={(value) =>
                  setFilters((current) => ({
                    ...current,
                    status: value as CollectorLibraryFilters["status"],
                  }))
                }
              >
                <option value="all">{t("collectors.library.all")}</option>
                <option value="not-on">{t("collectors.library.notOn")}</option>
                <option value="on">{t("collectors.library.on")}</option>
                <option value="broken">{t("collectors.broken")}</option>
              </FilterSelect>
            </div>
            {visible.length === 0 ? (
              <p className="px-1 text-sm text-paper/60">
                {items.length ? t("library.noMatch") : t("collectors.noCollectors")}
              </p>
            ) : (
              <div className="divide-y divide-hair">
                {visible.map((item) => (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => setSelected(item.id)}
                    className="flex w-full items-start gap-3 py-4 text-start"
                  >
                    <span className="min-w-0 flex-1">
                      <span className="block font-medium">{item.name}</span>
                      <span className="mt-1 block text-sm text-paper/60">{item.summary}</span>
                      <span className="mt-2 block text-xs text-paper/45">
                        {item.hosts.join(", ")}
                      </span>
                    </span>
                    <span className="shrink-0 rounded-full border border-hair px-2 py-1 text-[10px] uppercase text-paper/55">
                      {t(`collectors.origin.${item.origin}`)}
                    </span>
                    <span className="shrink-0 rounded-full border border-hair px-2 py-1 text-[10px] uppercase text-paper/55">
                      {item.source === "http"
                        ? t("collectors.library.http")
                        : t("collectors.library.page")}
                    </span>
                    <span
                      className={`shrink-0 text-xs ${
                        collectorLibraryStatus(item) === "broken" ? "text-red-300" : "text-paper/55"
                      }`}
                    >
                      {collectorLibraryStatus(item) === "broken"
                        ? t("collectors.broken")
                        : t(
                            collectorLibraryStatus(item) === "on"
                              ? "collectors.library.on"
                              : "collectors.library.notOn",
                          )}
                    </span>
                  </button>
                ))}
              </div>
            )}
          </>
        )}
        {tab === "dashboards" && <DashboardsLibraryTab />}
      </Screen>
      {detail && (
        <Screen
          title={detail.name}
          closeLabel={t("common.back")}
          onClose={() => setSelected(null)}
          back
        >
          {notice}
          <CollectorDetail item={detail} onToggle={() => void toggle(detail)} />
        </Screen>
      )}
    </>
  );
}

function FilterSelect({
  label,
  value,
  onChange,
  children,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  children: ReactNode;
}) {
  return (
    <label className="flex min-w-0 flex-col gap-1 text-xs text-paper/55">
      {label}
      <select
        value={value}
        onChange={(event) => onChange(event.currentTarget.value)}
        className="w-full rounded-xl border border-hair bg-paper/[0.04] px-3 py-2 text-sm text-paper"
      >
        {children}
      </select>
    </label>
  );
}

function CollectorDetail({ item, onToggle }: { item: Collector; onToggle: () => void }) {
  const t = useT();
  return (
    <div className="space-y-5">
      <div>
        <p className="text-sm leading-relaxed text-paper/70">{item.summary}</p>
        <div className="mt-2 flex flex-wrap gap-2 text-xs text-paper/55">
          <span>{t(`collectors.origin.${item.origin}`)}</span>
          <span>·</span>
          <span>
            {item.source === "http" ? t("collectors.library.http") : t("collectors.library.page")}
          </span>
        </div>
      </div>
      <dl className="space-y-4">
        <div>
          <dt className="text-sm font-medium">{t("collectors.library.hosts")}</dt>
          <dd className="mt-1 break-words text-sm text-paper/65">{item.hosts.join(", ")}</dd>
        </div>
        <div>
          <dt className="text-sm font-medium">{t("collectors.library.fields")}</dt>
          <dd className="mt-1 space-y-1 text-sm text-paper/65">
            {item.fields.map((field) => (
              <div key={field.name}>
                {field.label}
                {field.name !== field.label ? ` (${field.name})` : ""}
                {field.unit ? ` (${field.unit})` : ""}
                {field.sensitive ? ` · ${t("collectors.library.sensitive")}` : ""}
              </div>
            ))}
          </dd>
        </div>
        <div>
          <dt className="text-sm font-medium">{t("collectors.library.schedule")}</dt>
          <dd className="mt-1 text-sm text-paper/65">
            {item.everyMinutes} {t("collectors.library.minutes")}
          </dd>
        </div>
        <div>
          <dt className="text-sm font-medium">{t("collectors.library.script")}</dt>
          <dd className="mt-1 text-sm text-paper/65">
            {t(item.hasScript ? "collectors.library.yes" : "collectors.library.no")}
          </dd>
        </div>
      </dl>
      {!item.available && item.origin === "local" && (
        <p className="text-sm text-paper/60">{t("collectors.proRequired")}</p>
      )}
      <label className="flex items-center gap-3 border-t border-hair pt-4 text-sm">
        <input
          type="checkbox"
          checked={item.enabled}
          disabled={!item.enabled && !item.available && item.origin === "local"}
          aria-label={t(item.enabled ? "collectors.disable" : "collectors.enabled", {
            name: item.name,
          })}
          onChange={onToggle}
        />
        {t(item.enabled ? "collectors.library.on" : "collectors.library.notOn")}
      </label>
    </div>
  );
}
