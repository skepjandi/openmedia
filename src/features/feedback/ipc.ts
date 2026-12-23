import { invoke } from "@tauri-apps/api/core";

export type ItemKind = "recipe" | "collector";
export type Vote = 1 | -1;

/** What everyone together made of a bundled recipe or collector. */
export interface Totals {
  kind: ItemKind;
  id: string;
  downloads: number;
  likes: number;
  dislikes: number;
  reviews: number;
}

export interface OwnReview {
  kind: ItemKind;
  id: string;
  text: string;
  /** Reports or a maintainer took it down: only its author still sees it. */
  hidden: boolean;
}

/** The signed-in GitHub account's own votes and reviews. */
export interface Mine {
  login: string;
  votes: { kind: ItemKind; id: string; value: Vote }[];
  reviews: OwnReview[];
}

export interface Review {
  id: string;
  login: string;
  text: string;
  /** Unix seconds. */
  createdAt: number;
  vote: Vote | null;
}

export interface ReviewPage {
  reviews: Review[];
  next: string | null;
}

/** Failures arrive as `feedback-…` codes, which `describeError` turns into sentences. */
export const feedback = {
  totals: () => invoke<Totals[]>("feedback_totals"),
  /** Null when nobody is signed in. */
  mine: () => invoke<Mine | null>("feedback_mine"),
  reviews: (kind: ItemKind, id: string, before: string | null) =>
    invoke<ReviewPage>("feedback_reviews", { kind, id, before }),
  /** Sends nothing in Incognito or when the user switched counting off. Never fails for the network. */
  countDownload: (kind: ItemKind, id: string) =>
    invoke<null>("feedback_count_download", { kind, id }),
  vote: (kind: ItemKind, id: string, value: Vote | 0) =>
    invoke<Totals>("feedback_vote", { kind, id, value }),
  saveReview: (kind: ItemKind, id: string, text: string) =>
    invoke<Totals>("feedback_save_review", { kind, id, text }),
  deleteReview: (kind: ItemKind, id: string) =>
    invoke<Totals>("feedback_delete_review", { kind, id }),
  report: (reviewId: string) => invoke<null>("feedback_report", { reviewId }),
  /** Opens the GitHub sign-in in the browser. Followed and cancelled like a share. */
  signIn: () => invoke<{ id: string }>("feedback_sign_in"),
};
