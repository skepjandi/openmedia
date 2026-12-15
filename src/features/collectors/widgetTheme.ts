import palette from "../../../shared/widget-theme.json";

export type WidgetMode = "dark" | "light";
export type WidgetAccent = "auto" | keyof typeof palette.accents;
export type WidgetDensity = "comfortable" | "compact";
export type WidgetBackgroundStyle = "default" | "transparent";

/** The resolved look of a widget, as the snapshot carries it. */
export interface WidgetThemeValue {
  accent: WidgetAccent;
  density: WidgetDensity;
  background: WidgetBackgroundStyle;
}

export const WIDGET_PALETTE = palette;

/** The colour of a named accent, or `null` for `auto` (the platform's own). */
export function accentColor(accent: string, mode: WidgetMode): string | null {
  const named = (palette.accents as Record<string, { dark: string; light: string }>)[accent];
  return named ? named[mode] : null;
}

function channel(hex: string, start: number): number {
  const value = parseInt(hex.slice(start, start + 2), 16) / 255;
  return value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
}

function luminance(hex: string): number {
  return 0.2126 * channel(hex, 1) + 0.7152 * channel(hex, 3) + 0.0722 * channel(hex, 5);
}

/** WCAG contrast ratio between two `#rrggbb` colours. */
export function contrastRatio(first: string, second: string): number {
  const [high, low] = [luminance(first), luminance(second)].sort((a, b) => b - a);
  return (high + 0.05) / (low + 0.05);
}
