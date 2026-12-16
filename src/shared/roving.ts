import type { KeyboardEvent } from "react";

export function rovingIndex(
  key: string,
  current: number,
  count: number,
  rtl = false,
): number | null {
  if (count === 0) return null;
  const forward = rtl ? "ArrowLeft" : "ArrowRight";
  const backward = rtl ? "ArrowRight" : "ArrowLeft";
  if (key === "ArrowDown" || key === forward) return current < 0 ? 0 : (current + 1) % count;
  if (key === "ArrowUp" || key === backward)
    return current < 0 ? count - 1 : (current - 1 + count) % count;
  if (key === "Home") return 0;
  if (key === "End") return count - 1;
  return null;
}

export function rovingStop(index: number, selected: number): 0 | -1 {
  return index === (selected >= 0 ? selected : 0) ? 0 : -1;
}

export function moveRovingFocus(event: KeyboardEvent<HTMLElement>, role: "radio" | "tab") {
  const group = event.currentTarget;
  const items = Array.from(
    group.querySelectorAll<HTMLElement>(
      `[role="${role}"]:not(:disabled):not([aria-disabled="true"])`,
    ),
  );
  const current = items.indexOf(event.target as HTMLElement);
  const rtl = getComputedStyle(group).direction === "rtl";
  const next = rovingIndex(event.key, current, items.length, rtl);
  if (next === null) return;
  event.preventDefault();
  items[next].focus();
  items[next].click();
}
