import { useSyncExternalStore } from "react";
import type { Insets, Size } from "../features/fab/geometry";

let size: Size | null = null;
let insets: Insets = { top: 0, bottom: 0 };
const listeners = new Set<() => void>();
let stop: (() => void) | null = null;

function measure(probe: HTMLElement): void {
  const style = getComputedStyle(probe);
  const width = probe.offsetWidth || window.innerWidth;
  const height = probe.offsetHeight || window.innerHeight;
  const top = Number.parseFloat(style.paddingTop) || 0;
  const bottom = Number.parseFloat(style.paddingBottom) || 0;
  const resized = width !== size?.width || height !== size.height;
  const moved = top !== insets.top || bottom !== insets.bottom;
  if (resized) size = { width, height };
  if (moved) insets = { top, bottom };
  if (resized || moved) listeners.forEach((notify) => notify());
}

/**
 * Watches a hidden element that fills the screen, with the safe areas as its padding. iOS lays the
 * web view out 96 px too short at first and corrects it a moment later: a size read once, or on a
 * `resize` that came before anyone listened, stayed wrong until the phone was turned.
 */
function watch(): () => void {
  const probe = document.createElement("div");
  probe.style.cssText =
    "position:fixed;inset:0;box-sizing:border-box;visibility:hidden;pointer-events:none;padding-top:var(--safe-top);padding-bottom:var(--safe-bottom)";
  document.body.append(probe);
  const update = () => measure(probe);
  const observer = new ResizeObserver(update);
  observer.observe(probe);
  window.addEventListener("resize", update);
  update();
  return () => {
    observer.disconnect();
    window.removeEventListener("resize", update);
    probe.remove();
  };
}

function subscribe(notify: () => void): () => void {
  listeners.add(notify);
  stop ??= watch();
  return () => {
    listeners.delete(notify);
    if (listeners.size > 0) return;
    stop?.();
    stop = null;
  };
}

const currentSize = (): Size => (size ??= { width: window.innerWidth, height: window.innerHeight });

export const useViewport = (): Size => useSyncExternalStore(subscribe, currentSize);

/** Safe-area insets in CSS pixels. */
export const useInsets = (): Insets => useSyncExternalStore(subscribe, () => insets);
