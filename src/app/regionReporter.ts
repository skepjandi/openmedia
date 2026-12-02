import type { Rect } from "../shared/ipc";

/**
 * Sends the shell's interactive regions to native code, and only when they changed. Native code
 * answers every click outside them with "not the shell", so a set it never received leaves the
 * shell unclickable: a failed send is forgotten and the next one goes out even if nothing moved,
 * and `forget` makes the next one go out whatever was last sent.
 */
export function createRegionReporter(send: (regions: Rect[]) => Promise<unknown>) {
  let delivered = "";

  const report = (regions: Rect[]) => {
    const key = JSON.stringify(regions);
    if (key === delivered) return;
    delivered = key;
    send(regions).catch(() => {
      if (delivered === key) delivered = "";
    });
  };

  const forget = () => {
    delivered = "";
  };

  return { report, forget };
}

/** The frame clock `createFollower` runs on; the browser's own in the shell. */
export interface FrameClock {
  request: (callback: () => void) => number;
  cancel: (id: number) => void;
  now: () => number;
}

/**
 * Runs `step` once a frame for `duration` milliseconds after each `start`, a later `start`
 * extending the time. A change in layout reports only when it starts or ends, and a control that
 * grows through a transition (the held floating button) is bigger than the region last reported
 * for most of it; where the page is cut around that region, the page then covers its edge.
 */
export function createFollower(step: () => void, clock: FrameClock, duration: number) {
  let until = 0;
  let pending: number | null = null;

  const tick = () => {
    step();
    pending = clock.now() < until ? clock.request(tick) : null;
  };

  const start = () => {
    until = clock.now() + duration;
    if (pending === null) pending = clock.request(tick);
  };

  const stop = () => {
    if (pending !== null) clock.cancel(pending);
    pending = null;
  };

  return { start, stop };
}
