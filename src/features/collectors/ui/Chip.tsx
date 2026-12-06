import type { ReactNode } from "react";

export function Chip({
  children,
  tone = "neutral",
  className = "",
}: {
  children: ReactNode;
  tone?: "good" | "bad" | "warn" | "neutral";
  className?: string;
}) {
  const toneClass =
    tone === "good"
      ? "text-good"
      : tone === "bad"
        ? "text-danger"
        : tone === "warn"
          ? "text-warn"
          : "text-paper/70";
  return (
    <span
      className={`inline-flex min-h-7 items-center gap-1 rounded-full border border-hair px-2.5 text-xs font-medium ${toneClass} ${className}`}
    >
      {children}
    </span>
  );
}
