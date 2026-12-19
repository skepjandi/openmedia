import { useId, type CSSProperties, type ReactNode } from "react";
import { selectLocale, useApp } from "../../../app/store";
import { useT } from "../../../i18n/useT";
import { countdownLabel, deltaArrow, relativeTimeLabel, sparklinePath } from "../logic";
import type { WidgetEntry } from "../types";
import { accentColor } from "../widgetTheme";

type Size = "small" | "medium" | "large";
type Delta = NonNullable<WidgetEntry["headline"]>["delta"];

interface Palette {
  background: string;
  glow: string;
  tile: string;
  hair: string;
  primary: string;
  secondary: string;
  good: string;
  bad: string;
  warn: string;
  accent: string;
  neutral: string;
}

const dark: Palette = {
  background: "#131d2a",
  glow: "#06aff8",
  tile: "#1c2a3b",
  hair: "#bedcff",
  primary: "#eef3fa",
  secondary: "#9fb0c6",
  good: "#4ade80",
  bad: "#f87171",
  warn: "#fbbf24",
  accent: "#06aff8",
  neutral: "#9fb0c6",
};

const light: Palette = {
  background: "#f4f7fc",
  glow: "#0a7fc2",
  tile: "#e4ebf4",
  hair: "#0b1220",
  primary: "#0b1220",
  secondary: "#4b5b73",
  good: "#047857",
  bad: "#b91c1c",
  warn: "#b45309",
  accent: "#0a7fc2",
  neutral: "#4b5b73",
};

const frameSize: Record<Size, string> = {
  small: "h-[155px] w-[155px] p-3",
  medium: "aspect-[330/155] w-[min(330px,calc(100vw-112px))] p-4",
  large: "aspect-[330/345] w-[min(330px,calc(100vw-112px))] p-4",
};

const rowLimit: Record<Size, number> = { small: 3, medium: 4, large: 5 };

function tint(color: string, alpha: number): string {
  return `${color}${Math.round(alpha * 255)
    .toString(16)
    .padStart(2, "0")}`;
}

function withUnit(value: string, unit: string | null): string {
  return unit ? `${value} ${unit}` : value;
}

function DeltaPill({ delta, palette }: { delta: NonNullable<Delta>; palette: Palette }) {
  const color = palette[delta.tone];
  const arrow = deltaArrow(delta.text);
  return (
    <span
      className="inline-flex shrink-0 items-center gap-1 rounded-full px-1.5 text-[11px] font-semibold leading-[18px] tabular-nums"
      style={{ color, backgroundColor: tint(color, 0.16) }}
    >
      {arrow && (
        <span aria-hidden="true" className="text-[7px]">
          {arrow}
        </span>
      )}
      {delta.text}
    </span>
  );
}

function Header({ widget, palette }: { widget: WidgetEntry; palette: Palette }) {
  const locale = useApp(selectLocale);
  const stale = widget.status === "stale";
  const dot = widget.status === "error" ? palette.bad : stale ? palette.warn : palette.accent;
  return (
    <div className="flex min-w-0 items-center gap-1.5 text-[11px] leading-4">
      <span
        aria-hidden="true"
        className="h-1.5 w-1.5 shrink-0 rounded-full"
        style={{ backgroundColor: dot }}
      />
      <span className="min-w-0 flex-1 truncate font-semibold" style={{ color: palette.secondary }}>
        {widget.name}
      </span>
      {widget.updatedAt !== null && (
        <span
          className="shrink-0 tabular-nums"
          style={{ color: stale ? palette.warn : palette.secondary }}
        >
          {relativeTimeLabel(widget.updatedAt, locale, undefined, "narrow")}
        </span>
      )}
    </div>
  );
}

function Frame({
  size,
  palette,
  widget,
  children,
}: {
  size: Size;
  palette: Palette;
  widget: WidgetEntry;
  children: ReactNode;
}) {
  const transparent = widget.theme?.background === "transparent";
  const style: CSSProperties = {
    color: palette.primary,
    borderColor: tint(palette.hair, 0.14),
    // Behind a transparent widget: just enough scrim to keep the text readable.
    backgroundColor: transparent ? tint(palette.background, 0.2) : palette.background,
    backgroundImage: transparent
      ? undefined
      : `radial-gradient(120% 90% at 0% 0%, ${tint(palette.glow, 0.14)}, transparent 60%)`,
  };
  return (
    <div
      className={`flex min-w-0 flex-col gap-2 overflow-hidden rounded-[22px] border ${frameSize[size]}`}
      style={style}
    >
      <Header widget={widget} palette={palette} />
      {children}
    </div>
  );
}

function StateIcon({ status, color }: { status: WidgetEntry["status"]; color: string }) {
  const path =
    status === "off"
      ? "M12 3v8M7.5 6.5a7 7 0 1 0 9 0"
      : status === "error"
        ? "M12 7v6M12 17h.01"
        : "M5 12h14";
  return (
    <span
      aria-hidden="true"
      className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full"
      style={{ backgroundColor: tint(color, 0.16), color }}
    >
      <svg
        viewBox="0 0 24 24"
        className="h-4 w-4"
        fill="none"
        stroke="currentColor"
        strokeWidth="2.4"
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        <path d={path} />
      </svg>
    </span>
  );
}

function Spark({ values, palette }: { values: number[]; palette: Palette }) {
  const t = useT();
  const gradient = useId();
  const low = Math.min(...values);
  const range = Math.max(...values) - low || 1;
  const endY = 1 - (values[values.length - 1] - low) / range;
  const line = sparklinePath(values);
  return (
    <div
      className="relative min-h-6 flex-1"
      role="img"
      aria-label={t("collectors.trend", { count: values.length })}
    >
      <svg
        viewBox="0 0 100 32"
        preserveAspectRatio="none"
        className="absolute inset-0 h-full w-full overflow-visible"
      >
        <defs>
          <linearGradient id={gradient} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor={palette.accent} stopOpacity="0.32" />
            <stop offset="1" stopColor={palette.accent} stopOpacity="0" />
          </linearGradient>
        </defs>
        <path d={`${line} L100,32 L0,32 Z`} fill={`url(#${gradient})`} />
        <path
          d={line}
          fill="none"
          stroke={palette.accent}
          strokeWidth="2"
          strokeLinecap="round"
          strokeLinejoin="round"
          vectorEffect="non-scaling-stroke"
        />
      </svg>
      <span
        aria-hidden="true"
        className="absolute h-2 w-2 -translate-x-1/2 -translate-y-1/2 rounded-full"
        style={{
          left: "100%",
          top: `${endY * 100}%`,
          backgroundColor: palette.accent,
          boxShadow: `0 0 0 3px ${tint(palette.accent, 0.25)}`,
        }}
      />
    </div>
  );
}

function Gauge({
  gauge,
  size,
  palette,
}: {
  gauge: NonNullable<WidgetEntry["gauge"]>;
  size: Size;
  palette: Palette;
}) {
  const fraction = Math.min(1, Math.max(0, Number.isFinite(gauge.fraction) ? gauge.fraction : 0));
  const percent = Math.round(fraction * 100);
  if (gauge.style === "ring") {
    const radius = 15.9155;
    return (
      <svg
        viewBox="0 0 40 40"
        role="img"
        aria-label={`${percent}%`}
        className={size === "small" ? "h-6" : size === "medium" ? "h-9" : "h-16"}
      >
        <circle
          cx="20"
          cy="20"
          r={radius}
          fill="none"
          stroke={tint(palette.accent, 0.2)}
          strokeWidth="4"
        />
        <circle
          cx="20"
          cy="20"
          r={radius}
          fill="none"
          stroke={palette.accent}
          strokeWidth="4"
          strokeLinecap="round"
          strokeDasharray={`${fraction * 100} 100`}
          pathLength={100}
          transform="rotate(-90 20 20)"
        />
      </svg>
    );
  }
  return (
    <div
      role="img"
      aria-label={`${percent}%`}
      className="mt-1 h-2.5 w-full overflow-hidden rounded-full"
      style={{ backgroundColor: tint(palette.accent, 0.2) }}
    >
      <div
        className="h-full rounded-full"
        style={{
          width: fraction > 0 ? `max(10px, ${percent}%)` : 0,
          backgroundColor: palette.accent,
        }}
      />
    </div>
  );
}

function Headline({
  widget,
  size,
  palette,
}: {
  widget: WidgetEntry;
  size: Size;
  palette: Palette;
}) {
  const t = useT();
  const locale = useApp(selectLocale);
  const headline = widget.headline;
  const countdown =
    widget.target && widget.showDays !== false && !widget.showTime
      ? countdownLabel(widget.target, locale)
      : null;
  const values = widget.template === "spark" ? (widget.spark ?? []) : [];
  const compact = widget.theme?.density === "compact";
  if (!headline) return null;
  return (
    <div className="flex min-h-0 flex-1 flex-col justify-end gap-1">
      <p className="truncate text-[11px]" style={{ color: palette.secondary }}>
        {headline.label}
      </p>
      <strong
        className={`block ${countdown ? "line-clamp-2" : "truncate"} font-bold leading-tight tracking-tight tabular-nums ${
          compact
            ? size === "small"
              ? "text-[22px]"
              : size === "medium"
                ? "text-[32px]"
                : "text-[44px]"
            : size === "small"
              ? "text-[28px]"
              : size === "medium"
                ? "text-[40px]"
                : "text-[56px]"
        }`}
        style={widget.tone ? { color: palette[widget.tone] } : undefined}
      >
        {countdown ?? withUnit(headline.value, headline.unit)}
      </strong>
      {widget.gauge && <Gauge gauge={widget.gauge} size={size} palette={palette} />}
      {headline.delta && (
        <div className="flex min-w-0 items-center gap-2 pt-1">
          <DeltaPill delta={headline.delta} palette={palette} />
          {size !== "small" && (
            <span className="truncate text-[11px]" style={{ color: palette.secondary }}>
              {t("collectors.proposal.previousRun")}
            </span>
          )}
        </div>
      )}
      {values.length > 1 && (
        <div
          className={`flex ${size === "large" ? "h-24" : size === "medium" ? "h-14" : "h-8"} pt-2`}
        >
          <Spark values={values} palette={palette} />
        </div>
      )}
    </div>
  );
}

function Metrics({ widget, size, palette }: { widget: WidgetEntry; size: Size; palette: Palette }) {
  const tiles = (widget.tiles ?? []).slice(0, size === "small" ? 2 : 4);
  return (
    <div
      className={`grid min-h-0 flex-1 gap-2 ${size === "small" ? "grid-cols-1" : "grid-cols-2"}`}
      style={{ gridAutoRows: "1fr" }}
    >
      {tiles.map((tile) => (
        <div
          key={tile.label}
          className="flex min-w-0 flex-col justify-center rounded-xl px-2.5 py-1.5"
          style={{ backgroundColor: palette.tile }}
        >
          <p className="truncate text-[10px] leading-3" style={{ color: palette.secondary }}>
            {tile.label}
          </p>
          <div className="flex min-w-0 items-baseline justify-between gap-1.5">
            <strong
              className={`truncate font-bold tabular-nums ${size === "large" ? "text-2xl" : "text-base"}`}
            >
              {withUnit(tile.value, tile.unit)}
            </strong>
            {tile.delta && (
              <span
                className="shrink-0 text-[11px] font-semibold tabular-nums"
                style={{ color: palette[tile.delta.tone] }}
              >
                {deltaArrow(tile.delta.text)} {tile.delta.text}
              </span>
            )}
          </div>
        </div>
      ))}
    </div>
  );
}

function Rows({ widget, size, palette }: { widget: WidgetEntry; size: Size; palette: Palette }) {
  const ranked = widget.template === "list";
  const rows = (widget.rows ?? []).slice(0, rowLimit[size]);
  return (
    <ul className="flex min-h-0 flex-1 flex-col justify-between">
      {rows.map((row, index) => (
        <li
          key={`${row.title}-${index}`}
          className="flex min-w-0 flex-1 items-center gap-2 border-t first:border-t-0"
          style={{ borderColor: tint(palette.hair, 0.1) }}
        >
          {ranked && size !== "small" && (
            <span
              aria-hidden="true"
              className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full text-[10px] font-bold tabular-nums"
              style={{ backgroundColor: tint(palette.accent, 0.16), color: palette.accent }}
            >
              {index + 1}
            </span>
          )}
          <div className="min-w-0 flex-1">
            <p
              className={`truncate font-semibold leading-tight ${size === "small" ? "text-xs" : "text-[13px]"}`}
            >
              {row.title}
            </p>
            {size !== "small" && row.subtitle && (
              <p
                className="truncate text-[11px] leading-tight"
                style={{ color: palette.secondary }}
              >
                {row.subtitle}
              </p>
            )}
          </div>
          <div className="flex shrink-0 flex-col items-end gap-0.5">
            {size !== "small" && row.value && (
              <span className="text-[13px] font-bold tabular-nums">{row.value}</span>
            )}
            {row.delta ? (
              <DeltaPill delta={row.delta} palette={palette} />
            ) : (
              size === "small" &&
              row.value && <span className="text-xs font-bold tabular-nums">{row.value}</span>
            )}
          </div>
        </li>
      ))}
    </ul>
  );
}

export function WidgetPreview({ widget, size = "medium" }: { widget: WidgetEntry; size?: Size }) {
  const t = useT();
  const mode = document.documentElement.dataset.theme === "light" ? "light" : "dark";
  const base = mode === "light" ? light : dark;
  const accent = widget.theme ? accentColor(widget.theme.accent, mode) : null;
  const palette = accent ? { ...base, accent, glow: accent } : base;
  const hasData =
    widget.status === "ok" || widget.status === "stale"
      ? widget.template === "metrics" || widget.template === "counter"
        ? (widget.tiles ?? []).length > 0
        : widget.template === "list" ||
            widget.template === "watchlist" ||
            widget.template === "checklist"
          ? (widget.rows ?? []).length > 0
          : widget.headline !== null
      : false;

  if (!hasData) {
    const status = widget.status === "ok" || widget.status === "stale" ? "empty" : widget.status;
    const color = status === "error" ? palette.bad : palette.secondary;
    const hint =
      status === "off"
        ? t("collectors.widget.offHint")
        : status === "error"
          ? t("collectors.widget.errorHint")
          : t("collectors.widget.emptyHint");
    return (
      <Frame size={size} palette={palette} widget={widget}>
        <div className="flex min-h-0 flex-1 items-center gap-3">
          <StateIcon status={status} color={color} />
          <div className="min-w-0">
            <p className="text-[13px] font-semibold leading-tight">
              {t(`collectors.widget.status.${status}`)}
            </p>
            {size !== "small" && (
              <p className="pt-0.5 text-[11px] leading-snug" style={{ color: palette.secondary }}>
                {hint}
              </p>
            )}
          </div>
        </div>
      </Frame>
    );
  }

  return (
    <Frame size={size} palette={palette} widget={widget}>
      {widget.template === "metrics" || widget.template === "counter" ? (
        <Metrics widget={widget} size={size} palette={palette} />
      ) : widget.template === "list" ||
        widget.template === "watchlist" ||
        widget.template === "checklist" ? (
        <Rows widget={widget} size={size} palette={palette} />
      ) : (
        <Headline widget={widget} size={size} palette={palette} />
      )}
    </Frame>
  );
}
