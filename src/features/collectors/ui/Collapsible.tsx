import { useId, useState, type ReactNode } from "react";
import { Chevron } from "../../../shared/Chevron";

interface CollapsibleProps {
  title: string;
  /** A logo before the title. */
  icon?: ReactNode;
  /** Small text after the title, such as a count. */
  summary?: ReactNode;
  defaultOpen?: boolean;
  /** Opens the section when it turns true, and while it is true at the start; the reader can still fold it. */
  forceOpen?: boolean;
  level?: "h2" | "h3";
  children: ReactNode;
}

/**
 * A titled section the reader can fold away. The body stays mounted while folded, so what was
 * typed or proposed inside it is still there when it opens again.
 */
export function Collapsible({
  title,
  icon,
  summary,
  defaultOpen = true,
  forceOpen = false,
  level: Heading = "h2",
  children,
}: CollapsibleProps) {
  const [open, setOpen] = useState(defaultOpen || forceOpen);
  const [wasForced, setWasForced] = useState(forceOpen);
  if (forceOpen !== wasForced) {
    setWasForced(forceOpen);
    if (forceOpen) setOpen(true);
  }
  const bodyId = useId();
  return (
    <section className="space-y-3">
      <Heading className={Heading === "h2" ? "text-lg font-semibold" : "font-medium"}>
        <button
          type="button"
          aria-expanded={open}
          aria-controls={bodyId}
          onClick={() => setOpen(!open)}
          className="flex min-h-11 w-full items-center justify-between gap-3 text-start"
        >
          <span className="flex min-w-0 items-center gap-3">
            {icon}
            <span className="min-w-0 truncate">{title}</span>
          </span>
          <span className="flex shrink-0 items-center gap-3">
            {summary != null && (
              <span className="text-sm font-normal text-paper/60">{summary}</span>
            )}
            <Chevron open={open} />
          </span>
        </button>
      </Heading>
      <div id={bodyId} hidden={!open} className="space-y-3">
        {children}
      </div>
    </section>
  );
}
