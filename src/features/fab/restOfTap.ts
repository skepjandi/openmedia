const LEFTOVERS = ["mousedown", "mouseup", "click"] as const;

/**
 * A touch acts on `pointerup`, and Android then still sends the tap's mouse events, to whatever is
 * under the finger by then: the bar that just opened. The press takes the focus from its field and
 * the click presses a control nobody touched. Both are dropped until the click, or until a new touch
 * begins. The button's `touchend` is left alone: cancelling it would also cancel the tap that gives
 * the shell's web view the focus.
 */
export function swallowRestOfTap(button: Element): void {
  const done = () => {
    for (const type of LEFTOVERS) window.removeEventListener(type, swallow, true);
    window.removeEventListener("pointerdown", done, true);
  };
  const swallow = (event: Event) => {
    if (!(event.target instanceof Node && button.contains(event.target))) {
      event.preventDefault();
      event.stopPropagation();
    }
    if (event.type === "click") done();
  };
  for (const type of LEFTOVERS) window.addEventListener(type, swallow, true);
  window.addEventListener("pointerdown", done, true);
}
