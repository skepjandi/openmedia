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
export function safeHttpUrl(value: string): string | null {
  try {
    const url = new URL(value);
    return url.protocol === "http:" || url.protocol === "https:" ? url.href : null;
  } catch {
    return null;
  }
}
export function signedDelta(text: string, tone: "good" | "bad" | "neutral"): string {
  if (/^[+\-−]/.test(text.trimStart()) || tone === "neutral") return text;
  return `${tone === "good" ? "+" : "−"}${text}`;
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
