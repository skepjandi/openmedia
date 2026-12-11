import { useCallback, useState } from "react";
import { GlassRange } from "../../shared/GlassRange";
import { MAX_BOTTOM_MARGIN } from "./presets";

interface MarginSliderProps {
  label: string;
  value: number;
  onCommit: (pixels: number) => void;
}

/** Shows the value while dragging and saves once on release, so each save rewrites the library once. */
export function MarginSlider({ label, value, onCommit }: MarginSliderProps) {
  const [scrubbed, setScrubbed] = useState<number | null>(null);
  const commit = useCallback(
    (pixels: number) => {
      setScrubbed(null);
      onCommit(pixels);
    },
    [onCommit],
  );
  return (
    <div className="flex items-center gap-3">
      <GlassRange
        label={label}
        min={0}
        max={MAX_BOTTOM_MARGIN}
        step={4}
        value={value}
        valueText={(pixels) => `${pixels} px`}
        onScrub={setScrubbed}
        onCommit={commit}
      />
      <span className="w-14 text-end text-sm text-paper/70 tabular-nums">
        {scrubbed ?? value} px
      </span>
    </div>
  );
}
