export interface SubtitleCue {
  start: number;
  end: number;
  text: string;
}

export const SUBTITLE_BATCH_CUES = 40;
export const SUBTITLE_BATCH_CHARS = 5_000;
export const SUBTITLE_MAX_CUE_CHARS = 1_000;

/** Keep only bounded, playable cue text; cue order is retained for provider response pairing. */
export function validSubtitleCues(cues: readonly SubtitleCue[]): SubtitleCue[] {
  return cues.filter(
    ({ start, end, text }) =>
      Number.isFinite(start) &&
      Number.isFinite(end) &&
      start >= 0 &&
      end > start &&
      typeof text === "string" &&
      text.trim().length > 0 &&
      [...text].length <= SUBTITLE_MAX_CUE_CHARS,
  );
}

export function subtitleBatches(cues: readonly SubtitleCue[]): SubtitleCue[][] {
  const batches: SubtitleCue[][] = [];
  let batch: SubtitleCue[] = [];
  let chars = 0;
  for (const cue of validSubtitleCues(cues)) {
    const length = [...cue.text].length;
    if (
      batch.length &&
      (batch.length >= SUBTITLE_BATCH_CUES || chars + length > SUBTITLE_BATCH_CHARS)
    ) {
      batches.push(batch);
      batch = [];
      chars = 0;
    }
    batch.push(cue);
    chars += length;
  }
  if (batch.length) batches.push(batch);
  return batches;
}

/** Return cues in a playback window, including cues already active at its start. */
export function subtitleWindow(
  cues: readonly SubtitleCue[],
  start: number,
  end: number,
): SubtitleCue[] {
  if (!Number.isFinite(start) || !Number.isFinite(end) || end <= start) return [];
  return validSubtitleCues(cues).filter((cue) => cue.end > start && cue.start < end);
}

/** Finds the translated cue active at playback time; cues are start-time indexed. */
export function subtitleAt<T extends SubtitleCue>(cues: readonly T[], time: number): T | undefined {
  let low = 0;
  let high = cues.length;
  while (low < high) {
    const middle = (low + high) >>> 1;
    const cue = cues[middle];
    if (cue && cue.start <= time) low = middle + 1;
    else high = middle;
  }
  for (let index = low - 1; index >= 0; index -= 1) {
    const cue = cues[index];
    if (cue && cue.start <= time && cue.end > time) return cue;
  }
  return undefined;
}
