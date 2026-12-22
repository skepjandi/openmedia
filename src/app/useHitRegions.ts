import { useEffect } from "react";
import { siteView, type Rect } from "../shared/ipc";
import { isStorelessDesktop, isWindows } from "../shared/platform";
import { useMeasuredRegions } from "./measuredRegions";
import { createFollower, createRegionReporter } from "./regionReporter";

const TOUCH_PADDING = 8;
const WINDOWS_FAB_PADDING = 4;

/** Longer than any transition of a shell control, so a transition is followed to its end. */
const FOLLOW_MS = 800;

/** What `data-hit="tight"` asks for: the element's own box, with no padding round it. */
const TIGHT = "tight";

export function measureRegion(element: HTMLElement, windows: boolean): Rect | null {
  const box = element.getBoundingClientRect();
  if (box.width <= 0 || box.height <= 0) return null;
  const padding =
    element.dataset.hit === TIGHT
      ? 0
      : windows && element.dataset.hit === "fab"
        ? WINDOWS_FAB_PADDING
        : TOUCH_PADDING;
  return {
    x: box.x - padding,
    y: box.y - padding,
    width: box.width + 2 * padding,
    height: box.height + 2 * padding,
  };
}

function measureRegions(): Rect[] {
  const windows = isWindows();
  return Array.from(document.querySelectorAll<HTMLElement>("[data-hit]")).flatMap((element) => {
    const region = measureRegion(element, windows);
    return region ? [region] : [];
  });
}

/**
 * The shell is transparent and sits above the site view. Touches inside `[data-hit]` elements
 * belong to the shell; everywhere else they fall through to the page. Native code needs those
 * rectangles, so report them whenever layout changes.
 */
export function useHitRegions() {
  useEffect(() => {
    let frame = 0;
    const reporter = createRegionReporter((regions) => {
      const fab = document.querySelector<HTMLElement>('[data-hit="fab"]');
      return siteView.setInteractiveRegions(
        regions,
        fab ? (measureRegion(fab, isWindows()) ?? undefined) : undefined,
      );
    });

    const measureAndReport = () => {
      const regions = measureRegions();
      useMeasuredRegions.getState().set(regions);
      reporter.report(regions);
    };

    const sync = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(measureAndReport);
    };

    // The window may have been minimized or hidden while frames were not running: tell native
    // code again what the shell wants, whatever it last heard.
    const resync = () => {
      if (document.visibilityState !== "visible") return;
      reporter.forget();
      sync();
    };

    // Windows cuts holes in the page at these rectangles and Linux shapes the shell to them, so a
    // control that grows through a transition must have them follow it frame by frame, not jump
    // when it ends.
    const follower = createFollower(
      measureAndReport,
      {
        request: (callback) => requestAnimationFrame(callback),
        cancel: (id) => cancelAnimationFrame(id),
        now: () => performance.now(),
      },
      FOLLOW_MS,
    );
    const followTransitions = isStorelessDesktop();
    const followPeek = (event: Event) => {
      if (event.target instanceof Element && event.target.classList.contains("fab-peek")) {
        follower.start();
      }
    };
    if (followTransitions) window.addEventListener("transitionrun", follower.start, true);
    if (followTransitions) window.addEventListener("animationstart", followPeek, true);

    const observer = new MutationObserver(sync);
    observer.observe(document.body, { subtree: true, childList: true, attributes: true });
    for (const type of ["resize", "transitionend", "transitioncancel", "animationend"]) {
      window.addEventListener(type, sync, true);
    }
    document.addEventListener("visibilitychange", resync);
    window.addEventListener("focus", resync);
    sync();
    return () => {
      cancelAnimationFrame(frame);
      follower.stop();
      if (followTransitions) window.removeEventListener("transitionrun", follower.start, true);
      if (followTransitions) window.removeEventListener("animationstart", followPeek, true);
      document.removeEventListener("visibilitychange", resync);
      window.removeEventListener("focus", resync);
      observer.disconnect();
      for (const type of ["resize", "transitionend", "transitioncancel", "animationend"]) {
        window.removeEventListener(type, sync, true);
      }
    };
  }, []);
}
