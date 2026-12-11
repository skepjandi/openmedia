import { useRef, useState, useSyncExternalStore, type PointerEvent } from "react";
import { selectPage, useApp } from "../../app/store";
import { canStepBack } from "../web/sessions";
import { describeError } from "../../i18n/errors";
import { useT } from "../../i18n/useT";
import { BackIcon, ChevronLeftIcon, ChevronRightIcon } from "../../shared/icons";
import { useInsets, useViewport } from "../../shared/viewport";
import { TintedGlass } from "../../shared/TintedGlass";
import {
  EDGE_MARGIN,
  FAB_SIZE,
  HOLD_SCALE,
  PEEK_HEIGHT,
  PEEK_WIDTH,
  fabCenter,
  peekCenterY,
  pushedOffEdge,
  separateVerticalPosition,
  snapToEdge,
  type Point,
} from "../fab/geometry";
import { getPosition as getFabPosition, subscribePosition } from "../fab/position";
import { loadBackPosition, saveBackPosition, type BackPosition } from "./position";
import { hasBackHandler, runBackHandler, subscribeBackHandlers } from "./backStack";
import { useLimitBlock } from "../stats/UsageGuard";

const SIZE = 48;
const DRAG_THRESHOLD = 8;

interface Drag {
  pointerId: number;
  start: Point;
  moved: boolean;
}

/**
 * Optional floating back button (Settings, off by default), always on screen while enabled, above
 * every sheet. Tap: the same as the system Back: dismiss the newest thing on screen (a sheet, the
 * fan, a list, a guide step), and with nothing on screen go back in the page. Dimmed when a tap
 * would do nothing. Drag: move, then snap to the nearer edge.
 */
export function BackButton() {
  const enabled = useApp((s) => s.state?.backButton ?? false);
  const canGoBack = useApp((s) => canStepBack(selectPage(s)));
  const onboardingOpen = useApp((s) => s.onboardingOpen);
  const reportError = useApp((s) => s.reportError);
  const hasHandler = useSyncExternalStore(subscribeBackHandlers, hasBackHandler);
  const { blocked } = useLimitBlock();
  const t = useT();
  const viewport = useViewport();
  const insets = useInsets();
  const fabPosition = useSyncExternalStore(subscribePosition, getFabPosition, getFabPosition);
  const [position, setPosition] = useState<BackPosition>(loadBackPosition);
  const [dragCenter, setDragCenter] = useState<Point | null>(null);
  const drag = useRef<Drag | null>(null);

  if (!enabled) return null;
  // The guide covers the page, so its first step has nothing behind it to go back to.
  const canAct = hasHandler || (canGoBack && !blocked && !onboardingOpen);

  const half = SIZE / 2;
  const restingX =
    position.edge === "left" ? EDGE_MARGIN + half : viewport.width - EDGE_MARGIN - half;
  const minY = insets.top + EDGE_MARGIN + half;
  const maxY = viewport.height - insets.bottom - EDGE_MARGIN - half;
  const restingY = Math.min(Math.max(position.yRatio * viewport.height, minY), maxY);
  const rawCenter = dragCenter ?? { x: restingX, y: restingY };
  const fab = fabCenter(fabPosition.edge, fabPosition.yRatio * viewport.height, viewport, insets);
  const tucked = position.hidden;
  const pushing = dragCenter !== null && pushedOffEdge(dragCenter, viewport) !== null;
  const PeekIcon = position.edge === "left" ? ChevronRightIcon : ChevronLeftIcon;
  const center =
    !fabPosition.hidden && Math.abs(rawCenter.x - fab.x) < (FAB_SIZE + SIZE) / 2
      ? {
          ...rawCenter,
          y: separateVerticalPosition(
            rawCenter.y,
            fab.y,
            minY,
            maxY,
            (FAB_SIZE * HOLD_SCALE) / 2 + half + 8,
          ),
        }
      : rawCenter;

  const onPointerDown = (event: PointerEvent<HTMLButtonElement>) => {
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = {
      pointerId: event.pointerId,
      start: { x: event.clientX, y: event.clientY },
      moved: false,
    };
  };

  const onPointerMove = (event: PointerEvent<HTMLButtonElement>) => {
    const active = drag.current;
    if (!active || active.pointerId !== event.pointerId) return;
    const distance = Math.hypot(event.clientX - active.start.x, event.clientY - active.start.y);
    if (!active.moved && distance < DRAG_THRESHOLD) return;
    active.moved = true;
    setDragCenter({ x: event.clientX, y: event.clientY });
  };

  const onPointerUp = (event: PointerEvent<HTMLButtonElement>) => {
    const active = drag.current;
    if (!active || active.pointerId !== event.pointerId) return;
    drag.current = null;
    if (!active.moved) {
      if (runBackHandler()) return;
      if (canAct)
        useApp
          .getState()
          .goBack()
          .catch((error: unknown) => reportError(describeError(error, t)));
      return;
    }
    const pushed = pushedOffEdge({ x: event.clientX, y: event.clientY }, viewport);
    if (pushed) {
      const hiddenAt = {
        edge: pushed,
        yRatio: peekCenterY(event.clientY, viewport, insets) / viewport.height,
        hidden: true,
      };
      setPosition(hiddenAt);
      saveBackPosition(hiddenAt);
      setDragCenter(null);
      return;
    }
    const snapped = snapToEdge({ x: event.clientX, y: event.clientY }, viewport, insets);
    const next = {
      edge: snapped.edge,
      yRatio: Math.min(Math.max(snapped.y / viewport.height, 0), 1),
      hidden: false,
    };
    setPosition(next);
    saveBackPosition(next);
    setDragCenter(null);
  };

  const onPointerCancel = () => {
    drag.current = null;
    setDragCenter(null);
  };

  if (tucked && dragCenter === null) {
    return (
      <button
        data-glass-host=""
        type="button"
        data-hit=""
        aria-label={t("fab.show")}
        onClick={() => {
          const shown = { ...position, hidden: false };
          setPosition(shown);
          saveBackPosition(shown);
        }}
        style={{
          top: peekCenterY(position.yRatio * viewport.height, viewport, insets) - PEEK_HEIGHT / 2,
          width: PEEK_WIDTH,
          height: PEEK_HEIGHT,
        }}
        className={`fab-peek fab-glass fixed z-[80] grid place-items-center text-white ${
          position.edge === "left" ? "left-0 rounded-r-full" : "right-0 rounded-l-full"
        }`}
        data-edge={position.edge}
      >
        <TintedGlass />
        <PeekIcon size={18} />
      </button>
    );
  }

  return (
    <button
      data-glass-host=""
      type="button"
      data-hit=""
      aria-label={t("common.back")}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={onPointerCancel}
      style={{
        left: center.x - half,
        top: center.y - half,
        width: SIZE,
        height: SIZE,
        touchAction: "none",
      }}
      aria-disabled={!canAct}
      className={`glass fixed z-[80] grid place-items-center rounded-full text-paper ${pushing ? "opacity-45" : canAct ? "" : "opacity-45"}`}
    >
      <TintedGlass />
      <BackIcon />
    </button>
  );
}
