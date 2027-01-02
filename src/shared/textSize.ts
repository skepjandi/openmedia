/** What WebKit's system body font measures at the default text size. */
const DEFAULT_BODY_PX = 17;
const MIN_SCALE = 0.85;
/**
 * The largest accessibility sizes ask for three times the default, which leaves no room for the
 * controls round the words.
 */
export const MAX_TEXT_SCALE = 1.5;

export const textScale = (bodyPx: number): number =>
  Math.min(Math.max(bodyPx / DEFAULT_BODY_PX, MIN_SCALE), MAX_TEXT_SCALE);

/**
 * Scales the shell's text with the iOS text size, as Android does through the web view's text
 * zoom. WebKit resizes `-apple-system-body` when the setting changes, so a probe set in it reports
 * the size at launch and later.
 */
export function followSystemTextSize(): () => void {
  const probe = document.createElement("div");
  probe.textContent = "M";
  probe.setAttribute("aria-hidden", "true");
  probe.style.cssText =
    "position:fixed;top:0;left:0;width:max-content;visibility:hidden;pointer-events:none;-webkit-text-size-adjust:100%;font:-apple-system-body";
  document.body.append(probe);
  const observer = new ResizeObserver(() => {
    const bodyPx = Number.parseFloat(getComputedStyle(probe).fontSize);
    if (!bodyPx) return;
    document.documentElement.style.setProperty(
      "-webkit-text-size-adjust",
      `${Math.round(textScale(bodyPx) * 100)}%`,
    );
  });
  observer.observe(probe);
  return () => {
    observer.disconnect();
    probe.remove();
  };
}
