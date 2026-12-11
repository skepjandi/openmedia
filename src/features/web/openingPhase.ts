/** A page still drawing nothing after this long is slow: the reader is offered Retry and Stop. */
export const SLOW_OPENING_MS = 15_000;
/** After this long the wait ends: the spinner stops and the page is reported as timed out. */
export const OPENING_TIMEOUT_MS = 45_000;

export type OpeningPhase = "loading" | "slow" | "timedOut";

/** What the reader should see for a page that has been opening for `elapsedMs`. */
export function openingPhase(elapsedMs: number): OpeningPhase {
  if (elapsedMs >= OPENING_TIMEOUT_MS) return "timedOut";
  return elapsedMs >= SLOW_OPENING_MS ? "slow" : "loading";
}

/** Milliseconds until the phase after `phase` begins, or null when it is the last. */
export function msUntilNextPhase(phase: OpeningPhase, elapsedMs: number): number | null {
  if (phase === "loading") return SLOW_OPENING_MS - elapsedMs;
  if (phase === "slow") return OPENING_TIMEOUT_MS - elapsedMs;
  return null;
}
