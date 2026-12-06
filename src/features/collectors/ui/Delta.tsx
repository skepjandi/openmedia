import { signedDelta } from "../logic";
import type { Delta as DeltaValue, Tone } from "../types";

export function Delta({
  delta,
  text,
  tone = "neutral",
  className = "",
}: {
  delta?: DeltaValue | null;
  text?: string | null;
  tone?: Tone;
  className?: string;
}) {
  const value = delta?.text ?? text;
  const mood = delta?.tone ?? tone;
  if (!value) return null;
  const sign = value.trimStart().charAt(0);
  const direction = sign === "-" || sign === "−" ? "down" : sign === "+" ? "up" : "flat";
  const color = mood === "good" ? "text-good" : mood === "bad" ? "text-danger" : "text-paper/70";
  return (
    <span className={`inline-flex items-center gap-1 text-sm font-medium ${color} ${className}`}>
      <svg viewBox="0 0 16 16" className="h-3.5 w-3.5" aria-hidden="true">
        <path
          d={
            direction === "up"
              ? "M8 13V3m0 0L4 7m4-4 4 4"
              : direction === "down"
                ? "M8 3v10m0 0 4-4m-4 4L4 9"
                : "M3 8h10"
          }
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      </svg>
      {signedDelta(value, mood)}
    </span>
  );
}
