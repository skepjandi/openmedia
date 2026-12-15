import { formatUnit, type FormatUnit } from "../../shared/units";

const SIZE_UNITS: readonly FormatUnit[] = ["byte", "kilobyte", "megabyte", "gigabyte", "terabyte"];

/** A byte count for people in the app language: `1.4 MB`, `812 kB`. */
export function formatBytes(bytes: number, locale: string): string {
  let value = Math.max(0, bytes);
  let unit = 0;
  while (value >= 1000 && unit < SIZE_UNITS.length - 1) {
    value /= 1000;
    unit += 1;
  }
  const digits = unit === 0 || value >= 100 ? 0 : 1;
  return formatUnit(value, SIZE_UNITS[unit], locale, digits);
}

export const formatSpeed = (bytesPerSecond: number, locale: string): string =>
  `${formatBytes(bytesPerSecond, locale)}/s`;

/** Time left in the two largest units, in the app language; null when it cannot be told. */
export function formatEta(
  remainingBytes: number,
  bytesPerSecond: number,
  locale: string,
): string | null {
  if (bytesPerSecond <= 0 || remainingBytes <= 0) return null;
  const seconds = Math.ceil(remainingBytes / bytesPerSecond);
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  if (hours > 0)
    return `${formatUnit(hours, "hour", locale)} ${formatUnit(minutes, "minute", locale)}`;
  if (minutes > 0)
    return `${formatUnit(minutes, "minute", locale)} ${formatUnit(seconds % 60, "second", locale)}`;
  return formatUnit(seconds, "second", locale);
}
