/** A tap iOS did not recognise as one (a slow press) sends no click; the button must still act. */
const CLICK_WAIT_MS = 350;

/**
 * Runs `act` on the click that ends the current tap. iOS gives a field that is focused from script
 * the keyboard only while a click is handled in a web view that has the window's focus, and the
 * shell's web view takes that focus as the tap is recognised: after `pointerup`, before `click`.
 */
export function onTapClick(button: Element, act: () => void): void {
  const run = () => {
    clearTimeout(timer);
    button.removeEventListener("click", run);
    act();
  };
  const timer = setTimeout(run, CLICK_WAIT_MS);
  button.addEventListener("click", run);
}
