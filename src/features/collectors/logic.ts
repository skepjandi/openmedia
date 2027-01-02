import type { WidgetTemplate } from "./types";

export const INTERVAL_PRESETS = [15, 30, 60, 120, 180, 300, 360, 720, 1440, 2880, 10080] as const;
export function formatInterval(minutes: number): string {
  if (minutes < 60) return `${minutes} min`;
  if (minutes % 1440 === 0) return `${minutes / 1440} d`;
  if (minutes % 60 === 0) return `${minutes / 60} h`;
  return `${Math.floor(minutes / 60)} h ${minutes % 60} min`;
}
export function relativeTime(timestamp: number | null, now = Date.now()): string {
  if (timestamp === null) return "—";
  const delta = Math.round((timestamp * 1000 - now) / 1000);
  const magnitude = Math.abs(delta);
  const [value, unit] =
    magnitude < 60
      ? [magnitude, "s"]
      : magnitude < 3600
        ? [Math.round(magnitude / 60), "m"]
        : magnitude < 86400
          ? [Math.round(magnitude / 3600), "h"]
          : [Math.round(magnitude / 86400), "d"];
  return delta >= 0 ? `in ${value}${unit}` : `${value}${unit} ago`;
}
export function relativeTimeLabel(
  timestamp: number,
  locale: string,
  now = Date.now(),
  style: Intl.RelativeTimeFormatStyle = "long",
): string {
  const delta = Math.round((timestamp * 1000 - now) / 1000);
  const magnitude = Math.abs(delta);
  const [divisor, unit]: [number, Intl.RelativeTimeFormatUnit] =
    magnitude < 60
      ? [1, "second"]
      : magnitude < 3600
        ? [60, "minute"]
        : magnitude < 86400
          ? [3600, "hour"]
          : [86400, "day"];
  return new Intl.RelativeTimeFormat(locale, { numeric: "auto", style }).format(
    Math.round(delta / divisor),
    unit,
  );
}

/** "in 12 days", "tomorrow", "today": how far a countdown's `yyyy-mm-dd` target is from `now`. */
export function countdownLabel(target: string, locale: string, now = new Date()): string | null {
  const match = /^(\d{4})-(\d{2})-(\d{2})/.exec(target);
  if (!match) return null;
  const [year, month, day] = [Number(match[1]), Number(match[2]), Number(match[3])];
  const targetDay = Date.UTC(year, month - 1, day);
  const checked = new Date(targetDay);
  if (checked.getUTCMonth() !== month - 1 || checked.getUTCDate() !== day) return null;
  const today = Date.UTC(now.getFullYear(), now.getMonth(), now.getDate());
  const days = Math.round((targetDay - today) / 86_400_000);
  return new Intl.RelativeTimeFormat(locale, { numeric: "auto" }).format(days, "day");
}

export function groupEventsByDay<T extends { at: number }>(
  events: T[],
): { key: string; at: number; events: T[] }[] {
  const groups = new Map<string, { key: string; at: number; events: T[] }>();
  for (const event of events) {
    const date = new Date(event.at * 1000);
    const key = `${date.getFullYear()}-${date.getMonth()}-${date.getDate()}`;
    const group = groups.get(key);
    if (group) group.events.push(event);
    else groups.set(key, { key, at: event.at, events: [event] });
  }
  return [...groups.values()];
}

export function widgetTemplateKey(
  template: WidgetTemplate,
): `collectors.widget.template.${WidgetTemplate}` {
  return `collectors.widget.template.${template}`;
}
export function widgetDescriptionKey(
  template: WidgetTemplate,
): `collectors.widget.description.${WidgetTemplate}` {
  return `collectors.widget.description.${template}`;
}
export function libraryOriginKey(
  origin: "official" | "community" | "local",
): `collectors.library.origin.${"official" | "community" | "local"}` {
  return `collectors.library.origin.${origin}`;
}
export function widgetStatusKey(
  status: "ok" | "stale" | "off" | "error" | "empty",
): `collectors.widget.status.${"stale" | "off" | "error" | "empty"}` | null {
  return status === "ok" ? null : `collectors.widget.status.${status}`;
}
export function sparklinePath(values: number[], width = 100, height = 32): string {
  if (!values.length) return "";
  const min = Math.min(...values),
    max = Math.max(...values),
    range = max - min || 1;
  return values
    .map(
      (value, index) =>
        `${index ? "L" : "M"}${(index / Math.max(values.length - 1, 1)) * width},${height - ((value - min) / range) * height}`,
    )
    .join(" ");
}
export function deltaArrow(text: string): "▲" | "▼" | "" {
  const sign = text.trimStart()[0];
  return sign === "+" ? "▲" : sign === "-" || sign === "\u2212" ? "▼" : "";
}
/** A value Rust marked as a moment, in the reader's language and time zone. */
export function formatDateValue(value: string, locale: string): string {
  const moment = new Date(value);
  return Number.isNaN(moment.getTime())
    ? value
    : moment.toLocaleString(locale, { dateStyle: "medium", timeStyle: "short" });
}

/** An event's values as they are shown. */
export function eventValues(
  event: { old: string | null; new: string | null; date: boolean },
  locale: string,
): { old: string | null; new: string | null } {
  const show = (value: string | null) =>
    value !== null && event.date ? formatDateValue(value, locale) : value;
  return { old: show(event.old), new: show(event.new) };
}

export function safeHttpUrl(value: string): string | null {
  try {
    const url = new URL(value);
    return url.protocol === "http:" || url.protocol === "https:" ? url.href : null;
  } catch {
    return null;
  }
}
/** The delta as Rust formatted it. The sign is the value's own; tone only says whether it is good news. */
export function signedDelta(text: string): string {
  return text;
}
export function statValueClass(value: string): string {
  if (value.length > 12) return "text-lg";
  if (value.length > 8) return "text-xl";
  return "text-2xl";
}
export function statDeltaParts(text: string): { change: string; amount: string | null } {
  const match = text.match(/([+\-−]?\d+(?:[.,]\d+)?%)/);
  if (!match) return { change: text, amount: null };
  const amount = text.replace(match[0], "").replace(/[()]/g, "").trim();
  return { change: match[0], amount: amount || null };
}
export function chartTicks(min: number, max: number): number[] {
  const range = max - min;
  return [max, max - range / 2, min];
}

export function scaleChartPoints(
  points: [number, number][],
  width: number,
  height: number,
  minValue: number,
  maxValue: number,
  minTime: number,
  maxTime: number,
): { at: number; value: number; x: number; y: number }[] {
  if (!points.length) return [];
  return points.map(([at, value], index) => ({
    at,
    value,
    x:
      maxTime === minTime
        ? (index * width) / Math.max(points.length - 1, 1)
        : ((at - minTime) / (maxTime - minTime)) * width,
    y: height - ((value - minValue) / (maxValue - minValue || 1)) * height,
  }));
}
export function panelSpan(span: number, narrow: boolean): number {
  return narrow ? 12 : Math.max(1, Math.min(12, span));
}
export function pageOffset(offset: number, pageSize: number, direction: -1 | 1): number {
  return Math.max(0, offset + pageSize * direction);
}
export function collectorStatus(item: {
  running: boolean;
  paused: boolean;
  lastStatus: string | null;
  enabled: boolean;
}): string {
  if (item.running) return "running";
  if (item.paused) return "broken";
  if (item.lastStatus === "partial") return "partial";
  if (item.lastStatus === "failed") return "failed";
  if (item.lastStatus === "ok") return "ok";
  return item.enabled ? "running" : "off";
}
