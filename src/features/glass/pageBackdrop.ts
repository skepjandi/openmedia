import { useEffect } from "react";
import { create } from "zustand";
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
    siteView
      .snapshotPage()
      .then((url) => {
        if (mine === generation && claims > 0) usePageBackdrop.setState({ url });
      })
      .catch(() => {});
  }
  return () => {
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
