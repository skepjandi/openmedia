import { useState } from "react";
import { collectors } from "./ipc";
import type { LocalWidget, WidgetEntry } from "./types";
import { WidgetPreview } from "./ui/WidgetPreview";
import { confirmDelete } from "../confirm/confirmAction";
import { field } from "../settings/ui";
import { useT } from "../../i18n/useT";
import { Collapsible } from "./ui/Collapsible";

const id = () => crypto.randomUUID();
const itemId = (label: string) =>
  label
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "") || id();

type CounterSettings = Record<string, { step: string; goal: string }>;

function createWidget(
  kind: LocalWidget["kind"],
  name: string,
  label: string,
  value: string,
  reset: "never" | "day" | "week",
  interactive: boolean,
  counterSettings: CounterSettings,
): LocalWidget {
  const widgetId = id();
  if (kind === "countdown") {
    return {
      kind,
      schema: 1,
      id: widgetId,
      name,
      label,
      target: value,
      showDays: true,
      showTime: false,
    };
  }
  const values = label
    .split("\n")
    .map((text) => text.trim())
    .filter(Boolean)
    .slice(0, kind === "counter" ? 3 : 8);
  if (kind === "counter") {
    return {
      kind,
      schema: 1,
      id: widgetId,
      name,
      counters: values.map((text) => {
        const counterId = itemId(text);
        const settings = counterSettings[counterId] ?? { step: "1", goal: "" };
        return {
          id: counterId,
          label: text,
          step: Number(settings.step),
          goal: settings.goal === "" ? null : Number(settings.goal),
        };
      }),
      resetEvery: reset,
      interactive,
    };
  }
  return {
    kind,
    schema: 1,
    id: widgetId,
    name,
    items: values.map((text) => ({ id: itemId(text), label: text })),
    resetEvery: reset,
    interactive,
  };
}

export function LocalWidgetsSection({
  widgets,
  visibleIds,
  refresh,
}: {
  widgets: LocalWidget[];
  /** The widgets that pass the page's search and filters; null shows all and allows reordering. */
  visibleIds: ReadonlySet<string> | null;
  refresh: () => Promise<void>;
}) {
  const t = useT();
  const [kind, setKind] = useState<LocalWidget["kind"]>("countdown");
  const [name, setName] = useState("");
  const [label, setLabel] = useState("");
  const [value, setValue] = useState("");
  const [reset, setReset] = useState<"never" | "day" | "week">("never");
  const [interactive, setInteractive] = useState(true);
  const [counterSettings, setCounterSettings] = useState<CounterSettings>({});
  const [editing, setEditing] = useState<LocalWidget | null>(null);
  const [error, setError] = useState("");

  function edit(widget: LocalWidget) {
    setEditing(widget);
    setKind(widget.kind);
    setName(widget.name);
    setReset("resetEvery" in widget ? widget.resetEvery : "never");
    setInteractive("interactive" in widget ? widget.interactive !== false : true);
    if (widget.kind === "countdown") {
      setLabel(widget.label);
      setValue(widget.target);
    } else {
      setLabel(
        (widget.kind === "counter" ? widget.counters : widget.items)
          .map((item) => item.label)
          .join("\n"),
      );
      setValue("");
      if (widget.kind === "counter") {
        setCounterSettings(
          Object.fromEntries(
            widget.counters.map((counter) => [
              counter.id,
              {
                step: String(counter.step),
                goal: counter.goal == null ? "" : String(counter.goal),
              },
            ]),
          ),
        );
      } else {
        setCounterSettings({});
      }
    }
  }

  async function save() {
    try {
      setError("");
      const next = createWidget(
        kind,
        name.trim(),
        label,
        value,
        reset,
        interactive,
        counterSettings,
      );
      const widget = editing ? ({ ...next, id: editing.id } as LocalWidget) : next;
      await collectors.widgetsLocalSave(widget);
      setEditing(null);
      setName("");
      setLabel("");
      setValue("");
      setCounterSettings({});
      await refresh();
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function remove(widgetId: string, name: string) {
    if (!(await confirmDelete(name, t("common.delete"), t))) return;
    try {
      setError("");
      await collectors.widgetsLocalDelete(widgetId);
      await refresh();
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function move(index: number, offset: -1 | 1) {
    const next = [...widgets];
    const target = index + offset;
    if (target < 0 || target >= next.length) return;
    [next[index], next[target]] = [next[target], next[index]];
    try {
      setError("");
      await collectors.widgetsLocalReorder(next.map((widget) => widget.id));
      await refresh();
    } catch (reason) {
      setError(String(reason));
    }
  }

  const previews = widgets.map(
    (widget) =>
      ({
        collectorId: "local",
        collectorName: t("collectors.widgets.title"),
        widgetId: widget.id,
        name: widget.name,
        template: widget.kind,
        status: "ok",
        updatedAt: null,
        nextRunAt: null,
        headline:
          widget.kind === "countdown"
            ? { label: widget.label, value: widget.target, unit: null, delta: null }
            : null,
        spark: [],
        tiles:
          widget.kind === "counter"
            ? widget.counters.map(({ label: itemLabel }) => ({
                label: itemLabel,
                value: "0",
                unit: null,
                delta: null,
              }))
            : [],
        rows:
          widget.kind === "checklist"
            ? widget.items.map(({ label: itemLabel }) => ({
                title: itemLabel,
                subtitle: null,
                value: t("tabs.isOpen"),
                delta: null,
                checked: false,
              }))
            : [],
        target: widget.kind === "countdown" ? widget.target : null,
        showDays: widget.kind === "countdown" ? widget.showDays : null,
        showTime: widget.kind === "countdown" ? widget.showTime : null,
      }) satisfies WidgetEntry,
  );

  return (
    <div className="space-y-3">
      {error && (
        <p role="alert" className="rounded-xl border border-danger/40 p-3 text-sm">
          {error}
        </p>
      )}
      {previews.map((widget, index) =>
        visibleIds && !visibleIds.has(widget.widgetId) ? null : (
          <article
            key={widget.widgetId}
            className="flex flex-wrap items-center gap-3 rounded-2xl border border-hair p-4"
          >
            <WidgetPreview widget={widget} size="small" />
            <div className="flex flex-wrap gap-2">
              <button
                className="min-h-11 rounded-full border border-hair px-3 text-sm"
                onClick={() => {
                  const source = widgets[index];
                  if (source) edit(source);
                }}
              >
                {t("common.edit")}
              </button>
              <button
                className="min-h-11 rounded-full border border-hair px-3 text-sm"
                onClick={() => void move(index, -1)}
                disabled={visibleIds !== null || index === 0}
              >
                {t("collectors.widgets.moveUp")}
              </button>
              <button
                className="min-h-11 rounded-full border border-hair px-3 text-sm"
                onClick={() => void move(index, 1)}
                disabled={visibleIds !== null || index === widgets.length - 1}
              >
                {t("collectors.widgets.moveDown")}
              </button>
              <button
                className="min-h-11 rounded-full border border-danger/40 px-3 text-sm text-danger"
                onClick={() => void remove(widget.widgetId, widget.name)}
              >
                {t("common.delete")}
              </button>
            </div>
          </article>
        ),
      )}
      <Collapsible
        level="h3"
        defaultOpen={false}
        forceOpen={editing !== null}
        title={editing ? t("collectors.widgets.edit") : t("collectors.widgets.create")}
      >
        <form
          className="space-y-3 rounded-2xl border border-hair p-4"
          onSubmit={(event) => {
            event.preventDefault();
            void save();
          }}
        >
          <label className="block text-sm">
            {t("collectors.widgets.type")}
            <select
              className={`${field} mt-1 block min-h-11`}
              value={kind}
              onChange={(event) => setKind(event.target.value as LocalWidget["kind"])}
            >
              <option value="countdown">{t("collectors.widgets.countdown")}</option>
              <option value="counter">{t("collectors.widgets.counter")}</option>
              <option value="checklist">{t("collectors.widgets.checklist")}</option>
            </select>
          </label>
          <label className="block text-sm">
            {t("collectors.widgets.name")}
            <input
              required
              maxLength={40}
              className={`${field} mt-1 block min-h-11`}
              value={name}
              onChange={(event) => setName(event.target.value)}
            />
          </label>
          {kind === "countdown" ? (
            <>
              <label className="block text-sm">
                {t("collectors.widgets.label")}
                <input
                  required
                  maxLength={60}
                  className={`${field} mt-1 block min-h-11`}
                  value={label}
                  onChange={(event) => setLabel(event.target.value)}
                />
              </label>
              <label className="block text-sm">
                {t("collectors.widgets.targetDate")}
                <input
                  required
                  type="date"
                  className={`${field} mt-1 block min-h-11 max-w-full appearance-none`}
                  value={value.slice(0, 10)}
                  onChange={(event) => setValue(event.target.value)}
                />
              </label>
            </>
          ) : (
            <>
              <label className="block text-sm">
                {kind === "counter"
                  ? t("collectors.widgets.countersLabel")
                  : t("collectors.widgets.checklistItemsLabel")}
                <textarea
                  required
                  rows={3}
                  className={`${field} mt-1 block`}
                  value={label}
                  onChange={(event) => setLabel(event.target.value)}
                />
              </label>
              <label className="block text-sm">
                {t("collectors.widgets.reset")}
                <select
                  className={`${field} mt-1 block min-h-11`}
                  value={reset}
                  onChange={(event) => setReset(event.target.value as typeof reset)}
                >
                  <option value="never">{t("collectors.widgets.never")}</option>
                  <option value="day">{t("collectors.widgets.everyDay")}</option>
                  <option value="week">{t("collectors.widgets.everyWeek")}</option>
                </select>
              </label>
              <label className="flex min-h-11 items-center gap-3 text-sm">
                <input
                  type="checkbox"
                  checked={interactive}
                  onChange={(event) => setInteractive(event.target.checked)}
                />
                {t("collectors.widgets.homeButtons")}
              </label>
              {kind === "counter" &&
                label
                  .split("\n")
                  .map((text) => text.trim())
                  .filter(Boolean)
                  .slice(0, 3)
                  .map((text) => {
                    const counterId = itemId(text);
                    const settings = counterSettings[counterId] ?? { step: "1", goal: "" };
                    return (
                      <div key={counterId} className="grid grid-cols-2 gap-3">
                        <label className="block text-sm">
                          {t("collectors.widgets.step", { text })}
                          <input
                            required
                            type="number"
                            min={1}
                            max={1_000_000}
                            className={`${field} mt-1 block min-h-11`}
                            value={settings.step}
                            onChange={(event) =>
                              setCounterSettings((current) => ({
                                ...current,
                                [counterId]: { ...settings, step: event.target.value },
                              }))
                            }
                          />
                        </label>
                        <label className="block text-sm">
                          {t("collectors.widgets.goal", { text })}
                          <input
                            type="number"
                            min={1}
                            max={1_000_000}
                            className={`${field} mt-1 block min-h-11`}
                            value={settings.goal}
                            onChange={(event) =>
                              setCounterSettings((current) => ({
                                ...current,
                                [counterId]: { ...settings, goal: event.target.value },
                              }))
                            }
                          />
                        </label>
                      </div>
                    );
                  })}
            </>
          )}
          <div className="flex gap-2">
            <button
              type="submit"
              className="min-h-11 rounded-full bg-accent px-4 text-sm font-semibold text-ink"
            >
              {editing ? t("collectors.widgets.save") : t("collectors.widgets.add")}
            </button>
            {editing && (
              <button
                type="button"
                className="min-h-11 rounded-full border border-hair px-4 text-sm"
                onClick={() => setEditing(null)}
              >
                {t("common.cancel")}
              </button>
            )}
          </div>
        </form>
      </Collapsible>
    </div>
  );
}
