import { create } from "zustand";
import { pageTranslate, type PageTranslateProgress } from "../../shared/ipc";

// Polling lives in the store, not in the panel, so a translation keeps
// running after the user leaves the panel to read the page.
const POLL_MS = 2000;

interface PageTranslateState {
  active: boolean;
  translated: boolean;
  applied: number;
  error: string | null;
  start: (id: string) => Promise<void>;
  restore: () => Promise<void>;
  reset: () => void;
}

let timer: ReturnType<typeof setInterval> | null = null;

function clearTimer() {
  if (timer !== null) {
    clearInterval(timer);
    timer = null;
  }
}

export const usePageTranslate = create<PageTranslateState>((set, get) => {
  const settle = (progress: PageTranslateProgress) => {
    set((state) => ({
      applied: state.applied + progress.applied,
      active: !progress.done,
      translated: state.translated || progress.applied > 0,
    }));
    if (progress.done) clearTimer();
  };

  const fail = (error: unknown) => {
    clearTimer();
    set({ active: false, error: String(error) });
  };

  return {
    reset: () => {
      clearTimer();
      set({ active: false, translated: false, applied: 0, error: null });
    },
    active: false,
    translated: false,
    applied: 0,
    error: null,
    start: async (id) => {
      if (get().active) return;
      set({ active: true, applied: 0, error: null });
      try {
        settle(await pageTranslate.send(id));
      } catch (error) {
        fail(error);
        return;
      }
      if (!get().active) return;
      clearTimer();
      timer = setInterval(() => {
        pageTranslate.update().then(settle, fail);
      }, POLL_MS);
    },
    restore: async () => {
      clearTimer();
      try {
        await pageTranslate.stop();
      } finally {
        set({ active: false, translated: false });
      }
    },
  };
});
