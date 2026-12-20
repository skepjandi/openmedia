import { useEffect, useState } from "react";
import { TITLE_BAR_SIZE } from "./titleBar";

export type DesktopTabLayout = "off" | "top" | "side";

/** Distances, in CSS pixels, from each window edge to where the page starts. */
export interface PageInsets {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

export const TAB_BAR_SIZE = 40;
export const TAB_SIDEBAR_SIZE = 48;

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

/**
 * The site view occupies only the part of the window left after the desktop title bar and tab
 * strip. Insets rather than a width and height: the browser resolves them against the window as
 * it is now, so the page cannot keep a size taken before the window was resized.
 */
export function pageInsetsAfterChrome(
  layout: DesktopTabLayout,
  titleBar: boolean,
  bottomMargin = 0,
): PageInsets {
  return {
    left: layout === "side" ? TAB_SIDEBAR_SIZE : 0,
    top: (titleBar ? TITLE_BAR_SIZE : 0) + (layout === "top" ? TAB_BAR_SIZE : 0),
    right: 0,
    bottom: bottomMargin,
  };
}
