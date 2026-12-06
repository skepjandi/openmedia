import type { ReactNode } from "react";

export type StatusTone = "good" | "running" | "partial" | "broken" | "off";
const colors: Record<StatusTone, string> = {
  good: "bg-good",
  running: "bg-accent",
  partial: "bg-warn",
  broken: "bg-danger",
  off: "border border-paper/60 bg-transparent",
};
export function StatusDot({
  tone,
  children,
  className = "",
}: {
  tone: StatusTone;
  children?: ReactNode;
  className?: string;
}) {
  return (
    <span className={`inline-flex min-w-0 items-center gap-2 ${className}`}>
      <span aria-hidden="true" className={`h-2 w-2 shrink-0 rounded-full ${colors[tone]}`} />
      {children}
    </span>
  );
}
