import type { Tone } from "../types";

export function EventMark({
  kind,
  delta,
  tone,
}: {
  kind: string;
  delta: string | null;
  tone: Tone;
}) {
  const normalized = kind.toLowerCase();
  const value = delta?.trimStart() ?? "";
  const path =
    normalized.includes("new") || normalized.includes("add")
      ? "M12 5v14M5 12h14"
      : normalized.includes("remove") || normalized.includes("gone")
        ? "M5 12h14"
        : normalized.includes("return")
          ? "M9 14l-4-4 4-4M5 10h9a5 5 0 0 1 0 10h-2"
          : value.startsWith("+")
            ? "M12 19V5m0 0L6 11m6-6 6 6"
            : value.startsWith("-") || value.startsWith("−")
              ? "M12 5v14m0 0 6-6m-6 6-6-6"
              : "M7 8h11m0 0-3-3m3 3-3 3M17 16H6m0 0 3-3m-3 3 3 3";
  const color = tone === "good" ? "text-good" : tone === "bad" ? "text-danger" : "text-paper/70";
  return (
    <span
      className={`grid h-9 w-9 shrink-0 place-items-center rounded-full bg-paper/[.05] ${color}`}
      aria-hidden="true"
    >
      <svg viewBox="0 0 24 24" className="h-4 w-4">
        <path
          d={path}
          fill="none"
          stroke="currentColor"
          strokeWidth="1.8"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      </svg>
    </span>
  );
}
