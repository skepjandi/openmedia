import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { create } from "zustand";

/** How long a press has to stay put before the row lifts and can be dragged. */
const HOLD_MS = 350;
/** How far a press may wander before the hold is given up and the page scrolls instead. */
const HOLD_SLOP_PX = 8;

/** The key of the row a lifted row is held over, which a drop would file it with. */
export const useDropHover = create<{ over: string | null; setOver: (key: string | null) => void }>(
  (set) => ({ over: null, setOver: (over) => set({ over }) }),
);

/** Whether a drop would file a site with the row `key`. */
export const useIsDropTarget = (key: string): boolean => useDropHover((s) => s.over === key);

/**
 * The row under the pointer that a drop files with, as marked by `data-drop-key`: not the lifted
 * row itself, and only while the pointer is in the middle `zone` (0 to 1) of the row's height,
 * so the rest of it stays free for other drops such as a reorder.
 */
export function dropKeyAt(x: number, y: number, ownKey: string, zone: number): string | null {
  for (const element of document.elementsFromPoint(x, y)) {
    const row = element.closest<HTMLElement>("[data-drop-key]");
    const key = row?.dataset.dropKey;
    if (!row || !key || key === ownKey) continue;
    const rect = row.getBoundingClientRect();
    const fromCentre = Math.abs(y - (rect.top + rect.height / 2));
    return fromCentre <= (rect.height * zone) / 2 ? key : null;
  }
  return null;
}

interface Point {
  x: number;
  y: number;
}

export interface HoldDragOptions {
  enabled: boolean;
  /** The lifted row moved to `point`; `start` is where the press began. */
  onDrag: (point: Point, start: Point) => void;
  /** The lifted row was let go at `point`. */
  onDrop: (point: Point, start: Point) => void;
  /** The press is over, however it ended. */
  onEnd: () => void;
}

interface Press {
  pointerId: number;
  start: Point;
  armed: boolean;
  timer: number;
}

/**
 * Press and hold a row to lift it, then drag it; a quick press or a drag before the hold is
 * ordinary tap and scroll. Spread `handlers` on the row's button and open it with `guardClick`,
 * which swallows the click that follows a drop.
 */
export function useHoldDrag(options: HoldDragOptions) {
  const latest = useRef(options);
  useEffect(() => {
    latest.current = options;
  });
  const press = useRef<Press | null>(null);
  const suppressClick = useRef(false);
  const [lifted, setLifted] = useState(false);
  const [offset, setOffset] = useState(0);

  useEffect(() => {
    if (!lifted) return;
    const keepStill = (event: TouchEvent) => event.preventDefault();
    window.addEventListener("touchmove", keepStill, { passive: false });
    return () => window.removeEventListener("touchmove", keepStill);
  }, [lifted]);

  useEffect(
    () => () => {
      if (press.current) window.clearTimeout(press.current.timer);
    },
    [],
  );

  const end = () => {
    if (press.current) window.clearTimeout(press.current.timer);
    press.current = null;
    setLifted(false);
    setOffset(0);
    latest.current.onEnd();
  };

  const onPointerDown = (event: ReactPointerEvent<HTMLElement>) => {
    suppressClick.current = false;
    if (event.button !== 0 || !latest.current.enabled) return;
    const target = event.currentTarget;
    const pointerId = event.pointerId;
    const timer = window.setTimeout(() => {
      if (!press.current) return;
      press.current.armed = true;
      target.setPointerCapture(pointerId);
      setLifted(true);
    }, HOLD_MS);
    press.current = {
      pointerId,
      start: { x: event.clientX, y: event.clientY },
      armed: false,
      timer,
    };
  };

  const onPointerMove = (event: ReactPointerEvent<HTMLElement>) => {
    const current = press.current;
    if (!current || event.pointerId !== current.pointerId) return;
    const point = { x: event.clientX, y: event.clientY };
    if (!current.armed) {
      if (Math.hypot(point.x - current.start.x, point.y - current.start.y) > HOLD_SLOP_PX) {
        window.clearTimeout(current.timer);
        press.current = null;
      }
      return;
    }
    setOffset(point.y - current.start.y);
    latest.current.onDrag(point, current.start);
  };

  const onPointerUp = (event: ReactPointerEvent<HTMLElement>) => {
    const current = press.current;
    if (!current || event.pointerId !== current.pointerId) return;
    if (current.armed) {
      suppressClick.current = true;
      latest.current.onDrop({ x: event.clientX, y: event.clientY }, current.start);
    }
    end();
  };

  const guardClick = (open: () => void) => () => {
    if (suppressClick.current) {
      suppressClick.current = false;
      return;
    }
    open();
  };

  return {
    lifted,
    offset,
    guardClick,
    handlers: {
      onPointerDown,
      onPointerMove,
      onPointerUp,
      onPointerCancel: end,
      onContextMenu: (event: { preventDefault: () => void }) => event.preventDefault(),
    },
  };
}
