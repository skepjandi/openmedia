import { useId, useState, type ReactNode } from "react";
import { Chevron } from "../../../shared/Chevron";

interface CollapsibleProps {
  title: string;
  /** Small text after the title, such as a count. */
  summary?: ReactNode;
  defaultOpen?: boolean;
  /** Keeps the section open, for matches a search or filter is showing. */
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
  summary,
  defaultOpen = true,
  forceOpen = false,
  level: Heading = "h2",
  children,
}: CollapsibleProps) {
  const [open, setOpen] = useState(defaultOpen);
  const bodyId = useId();
  const shown = open || forceOpen;
  return (
    <section className="space-y-3">
      <Heading className={Heading === "h2" ? "text-lg font-semibold" : "font-medium"}>
        <button
          type="button"
          aria-expanded={shown}
          aria-controls={bodyId}
          onClick={() => !forceOpen && setOpen(!open)}
          className="flex min-h-11 w-full items-center justify-between gap-3 text-start"
        >
          <span className="min-w-0 truncate">{title}</span>
          <span className="flex shrink-0 items-center gap-3">
            {summary != null && (
              <span className="text-sm font-normal text-paper/60">{summary}</span>
            )}
            <Chevron open={shown} />
          </span>
        </button>
      </Heading>
      <div id={bodyId} hidden={!shown} className="space-y-3">
        {children}
      </div>
    </section>
  );
}
