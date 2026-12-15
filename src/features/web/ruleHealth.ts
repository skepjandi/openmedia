/** How long a page gets to fill in after it finishes loading before its rules are counted. */
export const SETTLE_MS = 5000;

/**
 * Asks for one rule-health count per finished page load, once the page has had time to show lazy
 * content. A page that starts loading again before the wait ends is not counted: the count would
 * be of a page the user already left.
 */
export function createHealthScheduler(
  observe: (session: string) => Promise<void>,
  onSettled: () => void,
  onError: (failure: unknown) => void,
  delayMs: number = SETTLE_MS,
) {
  const timers = new Map<string, ReturnType<typeof setTimeout>>();
  const cancel = (session: string) => {
    const timer = timers.get(session);
    if (timer === undefined) return;
    clearTimeout(timer);
    timers.delete(session);
  };
  return {
    loadFinished(session: string) {
      cancel(session);
      timers.set(
        session,
        setTimeout(() => {
          timers.delete(session);
          observe(session).then(onSettled, onError);
        }, delayMs),
      );
    },
    loadStarted: cancel,
    closed: cancel,
    clear() {
      timers.forEach((timer) => clearTimeout(timer));
      timers.clear();
    },
    pending: () => timers.size,
  };
}
