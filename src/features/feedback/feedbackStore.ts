import { create } from "zustand";
import { useApp } from "../../app/store";
import { feedback, type ItemKind, type Mine, type Totals, type Vote } from "./ipc";

export const itemKey = (kind: ItemKind, id: string): string => `${kind}:${id}`;

interface FeedbackStore {
  /** By `itemKey`. An item nobody added, voted on or reviewed is missing. */
  totals: Readonly<Record<string, Totals>>;
  /** Null while nobody is signed in, and in Incognito, where the account is not used. */
  mine: Mine | null;
  /** Reads the totals and the account's own votes. The libraries work without either. */
  load: () => Promise<void>;
  loadMine: () => Promise<void>;
  countDownload: (kind: ItemKind, id: string) => Promise<void>;
  vote: (kind: ItemKind, id: string, value: Vote | 0) => Promise<void>;
  saveReview: (kind: ItemKind, id: string, text: string) => Promise<void>;
  deleteReview: (kind: ItemKind, id: string) => Promise<void>;
}

export const useFeedback = create<FeedbackStore>((set, get) => {
  const loadTotals = async () => {
    try {
      const totals = await feedback.totals();
      set({
        totals: Object.fromEntries(totals.map((item) => [itemKey(item.kind, item.id), item])),
      });
    } catch {
      // Offline or no Worker in this build: what is known stays, and Popular is the maintainers' list.
    }
  };

  /** A write answers with the item's new totals. When the sign-in ran out, it is offered again. */
  const write = async (request: Promise<Totals>, change: (mine: Mine) => Partial<Mine>) => {
    try {
      const item = await request;
      set(({ totals, mine }) => ({
        totals: { ...totals, [itemKey(item.kind, item.id)]: item },
        mine: mine && { ...mine, ...change(mine) },
      }));
    } catch (failure) {
      if (failure === "feedback-sign-in") set({ mine: null });
      throw failure;
    }
  };

  return {
    totals: {},
    mine: null,

    load: async () => {
      await Promise.all([loadTotals(), get().loadMine()]);
    },

    loadMine: async () => {
      if (useApp.getState().incognito.active) {
        set({ mine: null });
        return;
      }
      try {
        set({ mine: await feedback.mine() });
      } catch {
        // Unreachable: the sign-in is offered, and works once the Worker answers again.
        set({ mine: null });
      }
    },

    countDownload: async (kind, id) => {
      try {
        await feedback.countDownload(kind, id);
      } catch {
        return;
      }
      await loadTotals();
    },

    vote: (kind, id, value) =>
      write(feedback.vote(kind, id, value), ({ votes }) => {
        const others = votes.filter((vote) => vote.kind !== kind || vote.id !== id);
        return { votes: value === 0 ? others : [...others, { kind, id, value }] };
      }),

    saveReview: async (kind, id, text) => {
      await write(feedback.saveReview(kind, id, text), () => ({}));
      // Read back rather than assumed: a review that was taken down stays hidden when edited.
      await get().loadMine();
    },

    deleteReview: (kind, id) =>
      write(feedback.deleteReview(kind, id), ({ reviews }) => ({
        reviews: reviews.filter((review) => review.kind !== kind || review.id !== id),
      })),
  };
});
