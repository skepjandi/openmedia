import { useEffect, useState } from "react";

export type DesktopTabLayout = "off" | "top" | "side";

export interface PageRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export const TAB_BAR_SIZE = 48;
export const TAB_SIDEBAR_SIZE = 72;

const DESKTOP_TAB_QUERY = "(min-width: 800px) and (pointer: fine)";

export function useDesktopTabStripActive(desktop: boolean, layout: DesktopTabLayout): boolean {
  const [query] = useState(() => window.matchMedia(DESKTOP_TAB_QUERY));
  const [, refresh] = useState(0);
  useEffect(() => {
    const update = () => refresh((value) => value + 1);
    query.addEventListener("change", update);
    return () => query.removeEventListener("change", update);
  }, [query]);
  return desktop && layout !== "off" && query.matches;
}

/** The site view occupies only the part of the window left after the desktop tab strip. */
export function pageRectAfterTabStrip(
  width: number,
  height: number,
  layout: DesktopTabLayout,
  bottomMargin = 0,
): PageRect {
  if (layout === "top")
    return {
      x: 0,
      y: TAB_BAR_SIZE,
      width,
      height: Math.max(0, height - TAB_BAR_SIZE - bottomMargin),
    };
  if (layout === "side")
    return {
      x: TAB_SIDEBAR_SIZE,
      y: 0,
      width: Math.max(0, width - TAB_SIDEBAR_SIZE),
      height: Math.max(0, height - bottomMargin),
    };
  return { x: 0, y: 0, width, height: Math.max(0, height - bottomMargin) };
}
