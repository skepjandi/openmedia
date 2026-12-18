import { describe, expect, it } from "vitest";
import {
  SUBTITLE_BATCH_CUES,
  subtitleAt,
  subtitleBatches,
  subtitleWindow,
  validSubtitleCues,
  type SubtitleCue,
} from "./videoSubtitles";

const cue = (start: number, end: number, text: string): SubtitleCue => ({ start, end, text });

describe("subtitle cue planning", () => {
  it("rejects invalid timing and oversized or empty cues", () => {
    expect(
      validSubtitleCues([
        cue(-1, 1, "bad"),
        cue(2, 2, "bad"),
        cue(1, 2, "  "),
        cue(1, 2, "x".repeat(1_001)),
        cue(0, 2, "valid"),
      ]),
    ).toEqual([cue(0, 2, "valid")]);
  });

  it("keeps batches under item and character bounds", () => {
    const many = Array.from({ length: SUBTITLE_BATCH_CUES + 1 }, (_, index) =>
      cue(index, index + 1, "x"),
    );
    expect(subtitleBatches(many).map((batch) => batch.length)).toEqual([SUBTITLE_BATCH_CUES, 1]);
    const large = Array.from({ length: 6 }, (_, index) => cue(index, index + 1, "x".repeat(1_000)));
    expect(subtitleBatches(large).map((batch) => batch.length)).toEqual([5, 1]);
  });

  it("selects overlapping window cues and finds the active cue by time", () => {
    const cues = [cue(0, 4, "first"), cue(2, 3, "second"), cue(5, 7, "third")];
    expect(subtitleWindow(cues, 3, 6)).toEqual([cues[0], cues[2]]);
    expect(subtitleWindow(cues, 4, 4)).toEqual([]);
    expect(subtitleAt(cues, 2.5)).toBe(cues[1]);
    expect(subtitleAt(cues, 3.5)).toBe(cues[0]);
    expect(subtitleAt(cues, 4)).toBeUndefined();
  });
});
