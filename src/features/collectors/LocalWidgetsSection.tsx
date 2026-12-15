import { useState } from "react";
import { collectors } from "./ipc";
import type { LocalWidget, WidgetEntry } from "./types";
import { WidgetPreview } from "./ui/WidgetPreview";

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
  refresh,
}: {
  widgets: LocalWidget[];
  refresh: () => Promise<void>;
}) {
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

  async function remove(widgetId: string) {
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
        collectorName: "Local widgets",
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
                value: "Open",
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
    <section className="space-y-3">
      <h2 className="text-lg font-semibold">Local widgets</h2>
      {error && (
        <p role="alert" className="rounded-xl border border-danger/40 p-3 text-sm">
          {error}
        </p>
      )}
      <form
        className="space-y-3 rounded-2xl border border-hair p-4"
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <h3 className="font-medium">{editing ? "Edit widget" : "Create widget"}</h3>
        <label className="block text-sm">
          Type
          <select
            className="mt-1 block min-h-11 w-full rounded-xl border border-hair bg-paper/5 px-3"
            value={kind}
            onChange={(event) => setKind(event.target.value as LocalWidget["kind"])}
          >
            <option value="countdown">Countdown</option>
            <option value="counter">Counter / scoreboard</option>
            <option value="checklist">Checklist</option>
          </select>
        </label>
        <label className="block text-sm">
          Widget name
          <input
            required
            maxLength={40}
            className="mt-1 block min-h-11 w-full rounded-xl border border-hair bg-paper/5 px-3"
            value={name}
            onChange={(event) => setName(event.target.value)}
          />
        </label>
        {kind === "countdown" ? (
          <>
            <label className="block text-sm">
              Label
              <input
                required
                maxLength={60}
                className="mt-1 block min-h-11 w-full rounded-xl border border-hair bg-paper/5 px-3"
                value={label}
                onChange={(event) => setLabel(event.target.value)}
              />
            </label>
            <label className="block text-sm">
              Target date
              <input
                required
                type="date"
                className="mt-1 block min-h-11 w-full rounded-xl border border-hair bg-paper/5 px-3"
                value={value.slice(0, 10)}
                onChange={(event) => setValue(event.target.value)}
              />
            </label>
          </>
        ) : (
          <>
            <label className="block text-sm">
              {kind === "counter" ? "Counters" : "Checklist items"} (one per line)
              <textarea
                required
                rows={3}
                className="mt-1 block w-full rounded-xl border border-hair bg-paper/5 px-3 py-2"
                value={label}
                onChange={(event) => setLabel(event.target.value)}
              />
            </label>
            <label className="block text-sm">
              Reset
              <select
                className="mt-1 block min-h-11 w-full rounded-xl border border-hair bg-paper/5 px-3"
                value={reset}
                onChange={(event) => setReset(event.target.value as typeof reset)}
              >
                <option value="never">Never</option>
                <option value="day">Every day</option>
                <option value="week">Every week</option>
              </select>
            </label>
            <label className="flex min-h-11 items-center gap-3 text-sm">
              <input
                type="checkbox"
                checked={interactive}
                onChange={(event) => setInteractive(event.target.checked)}
              />
              Buttons on the home-screen widget (turn off to only display it)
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
                        {text} step
                        <input
                          required
                          type="number"
                          min={1}
                          max={1_000_000}
                          className="mt-1 block min-h-11 w-full rounded-xl border border-hair bg-paper/5 px-3"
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
                        {text} goal (optional)
                        <input
                          type="number"
                          min={1}
                          max={1_000_000}
                          className="mt-1 block min-h-11 w-full rounded-xl border border-hair bg-paper/5 px-3"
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
            {editing ? "Save changes" : "Add widget"}
          </button>
          {editing && (
            <button
              type="button"
              className="min-h-11 rounded-full border border-hair px-4 text-sm"
              onClick={() => setEditing(null)}
            >
              Cancel
            </button>
          )}
        </div>
      </form>
      {previews.map((widget, index) => (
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
              Edit
            </button>
            <button
              className="min-h-11 rounded-full border border-hair px-3 text-sm"
              onClick={() => void move(index, -1)}
              disabled={index === 0}
            >
              Move up
            </button>
            <button
              className="min-h-11 rounded-full border border-hair px-3 text-sm"
              onClick={() => void move(index, 1)}
              disabled={index === widgets.length - 1}
            >
              Move down
            </button>
            <button
              className="min-h-11 rounded-full border border-danger/40 px-3 text-sm text-danger"
              onClick={() => void remove(widget.widgetId)}
            >
              Delete
            </button>
          </div>
        </article>
      ))}
    </section>
  );
}
