const DAY_MS = 86_400_000;
const TOP_LEVEL = 5;
/** Days until the next review for each box: index 0 is box 1 (due again at once). */
const INTERVAL_DAYS = [0, 1, 3, 7, 16];

export type ReviewGrade = "again" | "good";

export interface Review {
  level: number;
  dueAt: number;
}

export function reviewWord(level: number, grade: ReviewGrade, now: number): Review {
  const next = grade === "again" ? 1 : Math.min(TOP_LEVEL, level + 1);
  return { level: next, dueAt: now + INTERVAL_DAYS[next - 1] * DAY_MS };
}
