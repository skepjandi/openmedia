import { useSyncExternalStore } from "react";

/** The keyboard is up when it takes at least this much of the layout viewport. */
const KEYBOARD_MIN_PX = 100;

export interface KeyboardArea {
  /** Where the visible area starts, from the top of the layout viewport. */
  top: number;
  height: number;
}

function subscribe(notify: () => void): () => void {
  const viewport = window.visualViewport;
  viewport?.addEventListener("resize", notify);
  viewport?.addEventListener("scroll", notify);
  return () => {
    viewport?.removeEventListener("resize", notify);
    viewport?.removeEventListener("scroll", notify);
  };
}

/** `top:height` of the area above the keyboard, or "" with no keyboard; a string compares by value. */
function snapshot(): string {
  const viewport = window.visualViewport;
  if (!viewport) return "";
  const covered = window.innerHeight - viewport.height;
  return covered >= KEYBOARD_MIN_PX ? `${viewport.offsetTop}:${viewport.height}` : "";
}

/**
 * The part of the screen left above the on-screen keyboard while `active`, or null with no
 * keyboard. iOS scrolls the page up to reveal a focused field instead of resizing it, so a sheet
 * taller than what is left would lose its top edge; the sheet places itself in this area.
 */
export function useKeyboardArea(active: boolean): KeyboardArea | null {
  const area = useSyncExternalStore(subscribe, snapshot, () => "");
  if (!active || area === "") return null;
  const [top, height] = area.split(":").map(Number);
  return { top, height };
}
