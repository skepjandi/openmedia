import { create } from "zustand";
import { videoSubtitles } from "../../shared/ipc";

const POLL_MS = 2000;

type State = {
  active: boolean;
  applied: number;
  error: string | null;
  start: (id: string) => Promise<void>;
  stop: () => Promise<void>;
};

let timer: ReturnType<typeof setTimeout> | null = null;
let generation = 0;

function clearTimer() {
  if (timer !== null) clearTimeout(timer);
  timer = null;
}

export const useVideoSubtitleSession = create<State>((set, get) => {
  const stop = async () => {
    generation += 1;
    clearTimer();
    try {
      await videoSubtitles.stop();
    } catch {
      set({ active: false, error: null });
      return;
    }
    set({ active: false });
  };

  const poll = async (run: number) => {
    try {
      const progress = await videoSubtitles.update();
      if (run !== generation) return;
      set((state) => ({ applied: state.applied + progress.applied, active: !progress.done }));
      if (progress.done) return;
      timer = setTimeout(() => void poll(run), POLL_MS);
    } catch (error) {
      if (run !== generation) return;
      clearTimer();
      set({ active: false, error: String(error) });
    }
  };

  return {
    active: false,
    applied: 0,
    error: null,
    start: async (id) => {
      if (get().active) return;
      generation += 1;
      const run = generation;
      clearTimer();
      set({ active: true, applied: 0, error: null });
      try {
        set({ applied: await videoSubtitles.send(id) });
        if (run === generation) timer = setTimeout(() => void poll(run), POLL_MS);
      } catch (error) {
        set({ active: false, error: String(error) });
      }
    },
    stop,
  };
});
