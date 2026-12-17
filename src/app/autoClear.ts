import { useEffect } from "react";
import { pageTools } from "../shared/ipc";
import { useApp } from "./store";

export const ACTIVITY_REPORT_INTERVAL_MS = 10_000;

export function createActivityReporter(
  report: () => void,
  intervalMs: number,
  now: () => number,
): () => void {
  let lastReported = Number.NEGATIVE_INFINITY;
  return () => {
    const current = now();
    if (current - lastReported < intervalMs) return;
    lastReported = current;
    report();
  };
}

export function useAutoClearActivity(): void {
  const mediaPlaying = useApp((s) => s.sessions.some((session) => session.playing));

  useEffect(() => {
    void pageTools.setClearMediaPlaying(mediaPlaying);
  }, [mediaPlaying]);

  useEffect(() => {
    const report = createActivityReporter(
      () => void pageTools.markActive(),
      ACTIVITY_REPORT_INTERVAL_MS,
      Date.now,
    );
    window.addEventListener("pointerdown", report, { passive: true });
    window.addEventListener("keydown", report);
    return () => {
      window.removeEventListener("pointerdown", report);
      window.removeEventListener("keydown", report);
    };
  }, []);
}
