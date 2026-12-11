import { useCallback, useState } from "react";
import { GlassRange } from "../../shared/GlassRange";

interface StepSliderProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  /** The value as shown beside the slider, unit included. */
  format: (value: number) => string;
  onCommit: (value: number) => void;
}

/** A slider that shows the value while dragging and saves once on release, like `MarginSlider`. */
export function StepSlider({ label, value, min, max, step, format, onCommit }: StepSliderProps) {
  const [scrubbed, setScrubbed] = useState<number | null>(null);
  const commit = useCallback(
    (next: number) => {
      setScrubbed(null);
      onCommit(next);
    },
    [onCommit],
  );
  return (
    <div className="flex items-center gap-3">
      <GlassRange
        label={label}
        min={min}
        max={max}
        step={step}
        value={value}
        valueText={format}
        onScrub={setScrubbed}
        onCommit={commit}
      />
      <span className="w-16 text-end text-sm text-paper/70 tabular-nums">
        {format(scrubbed ?? value)}
      </span>
    </div>
  );
}
