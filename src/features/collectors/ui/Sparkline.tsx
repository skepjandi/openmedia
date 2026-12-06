import { sparklinePath } from "../logic";

export function Sparkline({
  values,
  label,
  className = "",
}: {
  values: number[];
  label?: string;
  className?: string;
}) {
  if (values.length < 3 || values.every((value) => value === values[0])) return null;
  return (
    <svg
      viewBox="0 0 64 24"
      className={`h-6 w-16 shrink-0 text-accent ${className}`}
      role="img"
      aria-label={label}
    >
      <path
        d={sparklinePath(values, 62, 20)}
        transform="translate(1 2)"
        fill="none"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}
