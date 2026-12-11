import { GlassRange } from "../../shared/GlassRange";
import { useT } from "../../i18n/useT";
import { formatDuration } from "./format";

interface DurationSliderProps {
  label: string;
  /** Minutes the thumb snaps to, ascending. */
  stops: readonly number[];
  /** Minutes; one of `stops`. */
  value: number;
  /** Fires on every step of a drag, so the screen can follow the thumb. */
  onScrub: (minutes: number) => void;
  /** Fires once on release (or on each keyboard step); this is the moment to save. */
  onCommit: (minutes: number) => void;
}

/**
 * A slider over uneven stops: five-minute steps where they matter, then half an hour, then hours.
 * The glass slider moves over the stop numbers; the minutes are what it reports and says.
 */
export function DurationSlider({ label, stops, value, onScrub, onCommit }: DurationSliderProps) {
  const t = useT();
  const index = Math.max(0, stops.indexOf(value));
  const spoken = (stop: number) => formatDuration((stops[stop] ?? value) * 60, t);
  const atStop = (action: (minutes: number) => void) => (stop: number) => {
    const minutes = stops[stop];
    if (minutes !== undefined) action(minutes);
  };
  return (
    <div className="flex items-center gap-4">
      <GlassRange
        label={label}
        min={0}
        max={Math.max(stops.length - 1, 1)}
        step={1}
        value={index}
        valueText={spoken}
        onScrub={atStop(onScrub)}
        onCommit={atStop(onCommit)}
      />
      <span className="w-[4.5rem] shrink-0 text-end text-lg font-semibold tabular-nums">
        {formatDuration(value * 60, t)}
      </span>
    </div>
  );
}
