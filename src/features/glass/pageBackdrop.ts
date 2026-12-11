import { useEffect } from "react";
import { create } from "zustand";
import { useApp } from "../../app/store";
import { siteView } from "../../shared/ipc";

interface PageBackdropState {
  /** A picture of the page in front while something modal is open over it; null otherwise. */
  url: string | null;
}

export const usePageBackdrop = create<PageBackdropState>(() => ({ url: null }));

let claims = 0;
let generation = 0;

/**
 * The glass can only bend what the shell draws, and the page is a native view under it. While a
 * modal surface is open the page is as still as the surface leaves it, so one picture of it, taken
 * when the first claim arrives, stands in for it: `PageBackdrop` draws it where the page is and the
 * glass over it bends it. The last claim let go drops the picture.
 */
function claimPageBackdrop(): () => void {
  claims += 1;
  if (claims === 1) {
    const mine = ++generation;
    const asked = useApp.getState().activeId;
    siteView
      .snapshotPage()
      .then((url) => {
        // A picture of a page that is no longer in front is dropped, not shown over the new one.
        const current = mine === generation && claims > 0 && useApp.getState().activeId === asked;
        if (current) usePageBackdrop.setState({ url });
      })
      .catch(() => {});
  }
  const unwatch = useApp.subscribe((state, previous) => {
    if (state.activeId === previous.activeId) return;
    generation += 1;
    usePageBackdrop.setState({ url: null });
  });
  return () => {
    unwatch();
    claims -= 1;
    if (claims === 0) {
      generation += 1;
      usePageBackdrop.setState({ url: null });
    }
  };
}

/** Holds a picture of the page for as long as `active`; the surface draws clear glass over it. */
export function useModalBackdrop(active: boolean): void {
  useEffect(() => {
    if (!active) return;
    return claimPageBackdrop();
  }, [active]);
}
