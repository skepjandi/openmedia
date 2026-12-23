import { useCallback, useEffect, useState } from "react";
import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { Screen } from "../../shared/Screen";
import { CheckIcon } from "../../shared/icons";
import { Switch } from "../settings/Switch";
import { Group, quietButton } from "../settings/ui";
import { collectors } from "./ipc";
import { CollectorIconById } from "./CollectorIcon";
import { widgetDescriptionKey, widgetStatusKey, widgetTemplateKey } from "./logic";
import { StatusDot } from "./ui/StatusDot";
import { BackgroundRefreshSection } from "./BackgroundRefreshSection";
import { WidgetAssistant } from "./WidgetAssistant";
import { LocalWidgetsSection } from "./LocalWidgetsSection";
import { WidgetPreview } from "./ui/WidgetPreview";
import { Collapsible } from "./ui/Collapsible";
import { WidgetFilterBar } from "./WidgetFilterBar";
import { type FilterSection } from "../library/FilterDialog";
import {
  NO_FILTERS,
  STATUS_IDS,
  facetCount,
  filtersActive,
  groupWidgets,
  visibleLocalIds,
  widgetTypeKey,
  type Candidate,
  type FilterId,
  type WidgetFilters,
} from "./widgetFilters";
import type { LocalWidget, WidgetDefinition, WidgetEntry, WidgetSnapshot } from "./types";

export function WidgetsScreen() {
  const open = useApp((state) => state.sheet === "collector-widgets");
  const close = useApp((state) => state.closeSheet);
  const t = useT();
  const [widgetTapTargets, setWidgetTapTargets] = useState(
    () => localStorage.getItem("openmedia.widgetTapTargets") !== "false",
  );
  const [snapshot, setSnapshot] = useState<WidgetSnapshot | null>(null);
  const [localWidgets, setLocalWidgets] = useState<LocalWidget[]>([]);
  const [error, setError] = useState("");
  const [filters, setFilters] = useState<WidgetFilters>(NO_FILTERS);
  const refresh = useCallback(async () => {
    try {
      const [next, local] = await Promise.all([
        collectors.widgetsList(),
        collectors.widgetsLocalList(),
      ]);
      setSnapshot(next);
      setLocalWidgets(local);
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
  const active = filtersActive(filters);
  const entries = snapshot?.widgets ?? [];
  const typeName = (template: string) => t(widgetTypeKey(template));
  const searchText = (widget: WidgetEntry) =>
    `${widget.name} ${widget.collectorName} ${typeName(widget.template)}`;
  const groups = groupWidgets(entries, filters, searchText, snapshot?.default ?? null);
  const visibleLocal = visibleLocalIds(localWidgets, filters, typeName);
  const candidates: Candidate[] = [
    ...localWidgets.map((widget) => ({
      status: "ok" as const,
      template: widget.kind as string,
      text: `${widget.name} ${typeName(widget.kind)}`,
    })),
    ...entries
      .filter((widget) => widget.collectorId !== "local")
      .map((widget) => ({
        status: widget.status,
        template: widget.template as string,
        text: searchText(widget),
      })),
  ];
  const chip = (id: FilterId, label: string) => ({
    id,
    label,
    count: facetCount(candidates, filters, id),
  });
  const sections: FilterSection<FilterId>[] = [
    {
      id: "status",
      label: t("library.filterKind.status"),
      chips: STATUS_IDS.map((status) =>
        chip(`status:${status}`, t(`collectors.widgets.filter.${status}`)),
      ),
    },
    {
      id: "type",
      label: t("library.filterKind.type"),
      chips: [...new Set(candidates.map((candidate) => candidate.template))]
        .map((template) => chip(`type:${template}`, typeName(template)))
        .sort((x, y) => x.label.localeCompare(y.label)),
    },
  ];
  const shown = visibleLocal.size + groups.reduce((sum, group) => sum + group.widgets.length, 0);
  const showLocal = !active || visibleLocal.size > 0;
  const nothingMatches = active && snapshot !== null && shown === 0;
  const onlyOneOn = groups.filter((group) => group.on > 0).length === 1;
  return (
    <Screen title={t("collectors.widgets")} closeLabel={t("common.back")} onClose={close} back>
      <div className="space-y-6">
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
            <button className={`${quietButton} min-h-11`} onClick={() => void refresh()}>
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
        <WidgetAssistant refresh={refresh} />
        <WidgetFilterBar
          filters={filters}
          onChange={setFilters}
          sections={sections}
          shown={shown}
        />
        {nothingMatches && (
          <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-hair p-4">
            <p className="min-w-0 flex-1 text-sm text-paper/75">
              {t("collectors.widgets.noMatches")}
            </p>
            <button className={`${quietButton} min-h-11`} onClick={() => setFilters(NO_FILTERS)}>
              {t("library.filterClear")}
            </button>
          </div>
        )}
        {showLocal && (
          <Collapsible
            title={t("collectors.widgets.title")}
            summary={localWidgets.length}
            forceOpen={active}
          >
            <LocalWidgetsSection
              widgets={localWidgets}
              visibleIds={active ? visibleLocal : null}
              refresh={refresh}
            />
          </Collapsible>
        )}
        {groups.map(({ collectorId, collectorName, widgets, on }) => (
          <Collapsible
            key={collectorId}
            title={collectorName}
            icon={<CollectorIconById id={collectorId} name={collectorName} />}
            summary={t("collectors.widgets.onCount", { on, total: widgets.length })}
            defaultOpen={on > 0 && onlyOneOn}
            forceOpen={active}
          >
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
                          {t(widgetTemplateKey(widget.template as WidgetDefinition["template"]))}
                        </span>
                      </div>
                    </div>
                    <p className="text-sm leading-snug text-paper/70">
                      {t(widgetDescriptionKey(widget.template as WidgetDefinition["template"]))}
                    </p>
                    <div className="flex max-w-full flex-wrap items-start gap-4">
                      <div className="contents">
                        {(["small", "medium"] as const).map((size) => (
                          <div
                            key={size}
                            className={`w-fit max-w-full shrink-0 ${size === "small" ? "hidden sm:block" : ""}`}
                          >
                            <div className="w-fit max-w-full rounded-[28px] bg-paper/[.06] p-3">
                              <WidgetPreview widget={widget} size={size} />
                            </div>
                            <p className="mt-1 hidden px-1 text-xs text-paper/65 sm:block">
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
                          className={`${quietButton} min-h-11`}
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
          </Collapsible>
        ))}
        <Group>
          <Switch
            label={t("collectors.widgets.tapOpens")}
            checked={widgetTapTargets}
            onChange={(enabled) => {
              setWidgetTapTargets(enabled);
              localStorage.setItem("openmedia.widgetTapTargets", String(enabled));
            }}
          />
        </Group>
        <BackgroundRefreshSection />
      </div>
    </Screen>
  );
}
