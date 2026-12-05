import type { Collector } from "./ipc";

export function formatValue(value: number | string, unit?: string | null, locale?: string): string {
  const formatted =
    typeof value === "number" && Number.isFinite(value)
      ? new Intl.NumberFormat(locale, { maximumFractionDigits: 4 }).format(value)
      : String(value);
  return unit ? `${formatted} ${unit}` : formatted;
}

export function relativeAge(at: number, now = Date.now(), locale?: string): string {
  const seconds = Math.max(0, Math.floor((now - at * 1000) / 1000));
  const formatter = new Intl.RelativeTimeFormat(locale, { numeric: "auto", style: "short" });
  if (seconds < 60) return formatter.format(-seconds, "second");
  if (seconds < 3600) return formatter.format(-Math.floor(seconds / 60), "minute");
  if (seconds < 86400) return formatter.format(-Math.floor(seconds / 3600), "hour");
  return formatter.format(-Math.floor(seconds / 86400), "day");
}

export function firstNumericField(item: Collector): string | undefined {
  return item.fields.find(
    (field) =>
      !field.sensitive &&
      item.latest.some((sample) => sample.field === field.name && typeof sample.value === "number"),
  )?.name;
}

export function sparklinePath(values: number[], width = 96, height = 28): string {
  const finite = values.filter(Number.isFinite);
  if (finite.length < 2) return "";
  const min = Math.min(...finite);
  const range = Math.max(...finite) - min || 1;
  return finite
    .map((value, index) => {
      const x = (index / (finite.length - 1)) * width;
      const y = height - ((value - min) / range) * height;
      return `${index ? "L" : "M"}${x.toFixed(2)},${y.toFixed(2)}`;
    })
    .join(" ");
}

export function sortCollectors(items: Collector[]): Collector[] {
  return [...items].sort(
    (a, b) => Number(b.enabled) - Number(a.enabled) || a.name.localeCompare(b.name),
  );
}

export function collectorError(error: string): string {
  if (error === "pro-required") return "pro-required";
  return error.startsWith("collector: ") ? error.slice("collector: ".length) : error;
}
