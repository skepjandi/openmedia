export type FormatUnit =
  | "byte"
  | "kilobyte"
  | "megabyte"
  | "gigabyte"
  | "terabyte"
  | "millisecond"
  | "second"
  | "minute"
  | "hour";

const formatters = new Map<string, Intl.NumberFormat>();

/** A number with its unit in the app language, short form: `1.4 MB`, `340 ms`, `3 min`. */
export function formatUnit(value: number, unit: FormatUnit, locale: string, digits = 0): string {
  const key = `${locale} ${unit} ${digits}`;
  let formatter = formatters.get(key);
  if (!formatter) {
    formatter = new Intl.NumberFormat(locale, {
      style: "unit",
      unit,
      unitDisplay: "short",
      minimumFractionDigits: digits,
      maximumFractionDigits: digits,
    });
    formatters.set(key, formatter);
  }
  return formatter.format(value);
}
