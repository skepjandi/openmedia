import { describe, expect, it } from "vitest";
import { reviewWord } from "./leitner";

const DAY_MS = 86_400_000;
const now = 1_700_000_000_000;

describe("reviewWord", () => {
  it("moves a good answer up one box and spaces the next review further out", () => {
    expect(reviewWord(1, "good", now)).toEqual({ level: 2, dueAt: now + DAY_MS });
    expect(reviewWord(3, "good", now)).toEqual({ level: 4, dueAt: now + 7 * DAY_MS });
  });

  it("sends a missed word back to box 1 for review right away", () => {
    expect(reviewWord(4, "again", now)).toEqual({ level: 1, dueAt: now });
  });

  it("keeps a word in the top box once it is there", () => {
    expect(reviewWord(5, "good", now)).toEqual({ level: 5, dueAt: now + 16 * DAY_MS });
  });
});
