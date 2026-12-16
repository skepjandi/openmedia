export const FOCUSABLE =
  'a[href], button, input, select, textarea, [tabindex], [contenteditable="true"]';

export function nextTabStop(current: number, count: number, backward: boolean): number {
  if (count === 0) return -1;
  if (current < 0 || current >= count) return backward ? count - 1 : 0;
  return backward ? (current - 1 + count) % count : (current + 1) % count;
}

export function focusables(root: HTMLElement): HTMLElement[] {
  return Array.from(root.querySelectorAll<HTMLElement>(FOCUSABLE)).filter(
    (el) => el.tabIndex >= 0 && !el.matches(":disabled"),
  );
}

export function inertBackground(anchor: HTMLElement): () => void {
  const saved: [HTMLElement, boolean][] = [];
  let node: HTMLElement = anchor;
  while (node.parentElement && node.parentElement !== document.documentElement) {
    const parent: HTMLElement = node.parentElement;
    for (const sibling of Array.from(parent.children)) {
      if (sibling === node || !(sibling instanceof HTMLElement)) continue;
      saved.push([sibling, sibling.inert]);
      sibling.inert = true;
    }
    node = parent;
  }
  return () => {
    for (const [element, inert] of saved) element.inert = inert;
  };
}
