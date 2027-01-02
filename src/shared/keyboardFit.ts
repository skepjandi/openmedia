/** The keyboard is up when it takes at least this much of the layout viewport. */
export const KEYBOARD_MIN_PX = 100;

/**
 * How far the on-screen keyboard leaves the visible area from the top and the bottom of the
 * layout viewport, or null with no keyboard. iOS pans to a focused field, so the top is not
 * always zero.
 */
export function keyboardInsets(
  layoutHeight: number,
  visible: { height: number; offsetTop: number },
): { top: number; bottom: number } | null {
  if (layoutHeight - visible.height < KEYBOARD_MIN_PX) return null;
  return {
    top: visible.offsetTop,
    bottom: Math.max(0, layoutHeight - visible.offsetTop - visible.height),
  };
}

/**
 * iOS lays the keyboard over the web view instead of resizing it. While it is up, the root carries
 * what it covers, and every `.keyboard-fit` screen keeps to the part left above it.
 */
export function fitScreensAboveKeyboard(): () => void {
  const viewport = window.visualViewport;
  if (!viewport) return () => undefined;
  const root = document.documentElement;
  const place = () => {
    const insets = keyboardInsets(window.innerHeight, viewport);
    root.toggleAttribute("data-keyboard", insets !== null);
    root.style.setProperty("--keyboard-top", `${insets?.top ?? 0}px`);
    root.style.setProperty("--keyboard-bottom", `${insets?.bottom ?? 0}px`);
  };
  // A screen that just shrank may have the focused field below its new bottom edge.
  const reveal = () => {
    place();
    const field = document.activeElement;
    if (root.hasAttribute("data-keyboard") && field?.closest(".keyboard-fit"))
      field.scrollIntoView({ block: "nearest" });
  };
  viewport.addEventListener("resize", reveal);
  viewport.addEventListener("scroll", place);
  place();
  return () => {
    viewport.removeEventListener("resize", reveal);
    viewport.removeEventListener("scroll", place);
  };
}
