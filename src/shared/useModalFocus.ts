import { useEffect, type RefObject } from "react";
import { focusables, inertBackground, nextTabStop } from "./dialogFocus";

/**
 * While mounted, moves focus into the overlay, keeps Tab inside it, makes the page behind it
 * inert when `modal`, and returns focus to the element that had it before the overlay opened.
 */
export function useModalFocus(root: RefObject<HTMLElement | null>, modal = true) {
  useEffect(() => {
    const element = root.current;
    if (!element) return;
    const returnTo = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const release = modal ? inertBackground(element) : () => {};
    focusables(element)[0]?.focus();

    const trapTab = (event: KeyboardEvent) => {
      if (event.key !== "Tab") return;
      const items = focusables(element);
      if (items.length === 0) return;
      const current = items.indexOf(document.activeElement as HTMLElement);
      const atEdge = event.shiftKey ? current <= 0 : current < 0 || current === items.length - 1;
      if (!atEdge) return;
      event.preventDefault();
      items[nextTabStop(current, items.length, event.shiftKey)].focus();
    };
    if (modal) element.addEventListener("keydown", trapTab);

    return () => {
      if (modal) element.removeEventListener("keydown", trapTab);
      release();
      if (returnTo?.isConnected) returnTo.focus();
    };
  }, [root, modal]);
}
