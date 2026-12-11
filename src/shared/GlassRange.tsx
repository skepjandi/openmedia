import { useEffect, useRef, useState } from "react";
import { RangeSlider } from "@/components/liquid-glass/controls/RangeSlider";
import { GLASS_ACCENT } from "./glass";

interface GlassRangeProps {
  /** Names the slider for assistive technology; it is not drawn. */
  label: string;
  min: number;
  max: number;
  step: number;
  value: number;
  /** What a screen reader says for the current value, when the bare number is not enough. */
  valueText?: (value: number) => string;
  /** Fires on every step of a drag, so the screen can follow the thumb. */
  onScrub?: (value: number) => void;
  /** Fires once on release (or after a keyboard step); this is the moment to save. */
  onCommit: (value: number) => void;
}

const SETTLE_MS = 250;

/**
 * The glass slider with the shell's save rule: the value follows the thumb on screen and is saved
 * once, when the finger lifts or a key press ends. A change that arrives any other way (a screen
 * reader's gesture) is saved after it has stopped for a moment. The glass is drawn left to right in
 * every language, so the slider keeps that direction.
 */
export function GlassRange({
  label,
  min,
  max,
  step,
  value,
  valueText,
  onScrub,
  onCommit,
}: GlassRangeProps) {
  const root = useRef<HTMLDivElement>(null);
  const [dragging, setDragging] = useState<number | null>(null);
  const latest = useRef({ value, onScrub, onCommit });
  const pending = useRef<number | null>(null);
  const settle = useRef(0);

  useEffect(() => {
    latest.current = { value, onScrub, onCommit };
  }, [value, onScrub, onCommit]);

  useEffect(() => () => clearTimeout(settle.current), []);

  const shown = dragging ?? value;
  useEffect(() => {
    const thumb = root.current?.querySelector("[role=slider], input[type=range]");
    if (!thumb) return;
    if (valueText) thumb.setAttribute("aria-valuetext", valueText(shown));
    thumb.setAttribute("aria-label", label);
  }, [shown, valueText, label]);

  const flush = () => {
    clearTimeout(settle.current);
    const next = pending.current;
    pending.current = null;
    setDragging(null);
    if (next !== null) latest.current.onCommit(next);
  };

  return (
    <div
      ref={root}
      dir="ltr"
      onPointerUp={flush}
      onPointerCancel={flush}
      onKeyUp={flush}
      className="min-w-0 flex-1 [&>*]:max-w-none [&>*>div:first-child]:sr-only"
    >
      <RangeSlider
        label={label}
        showValue={false}
        min={min}
        max={max}
        step={step}
        value={shown}
        color={GLASS_ACCENT}
        onChange={(next) => {
          pending.current = next;
          setDragging(next);
          latest.current.onScrub?.(next);
          clearTimeout(settle.current);
          settle.current = window.setTimeout(flush, SETTLE_MS);
        }}
      />
    </div>
  );
}
