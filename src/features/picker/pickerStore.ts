import { create } from "zustand";
import { appError, useApp } from "../../app/store";
import { isProRequired } from "../paywall/ipc";
import {
  elementPicker,
  type PickAccount,
  type PickAdded,
  type PickReading,
} from "../../shared/ipc";

type OpenReading = Exclude<PickReading, { status: "idle" } | { status: "cancelled" }>;

interface PickerState {
  /** What the layer on the page holds; null while no pick is under way. */
  reading: OpenReading | null;
  /** The page shows what the rule would hide. */
  previewing: boolean;
  /** The rule that was just saved, until it is undone or the bar is dismissed. */
  added: PickAdded | null;
  /** The account whose items were just hidden, until the bar is dismissed. */
  blocked: PickAccount | null;
  busy: boolean;
  /** The free plan's recipe limit when adding a rule on this page would need Pro. */
  recipeLimit: number | null;
  /** Puts the layer over the page in front. */
  start: () => Promise<void>;
  /** Records what the layer found; a layer that is gone closes the bar. */
  apply: (reading: PickReading) => void;
  widen: () => Promise<void>;
  narrow: () => Promise<void>;
  togglePreview: () => Promise<void>;
  accept: () => Promise<void>;
  /** Hides the account the page shows; nothing else on the page is changed. */
  blockAccount: () => Promise<void>;
  undo: () => Promise<void>;
  /** Takes the layer and any preview down; nothing is saved. */
  end: () => void;
}

/** Each pick carries its number, so an answer for an earlier one cannot reopen or change a later. */
let epoch = 0;

const closed = {
  reading: null,
  previewing: false,
  added: null,
  blocked: null,
  busy: false,
  recipeLimit: null,
};

const selectorOf = (reading: OpenReading | null) =>
  reading?.status === "selected" ? reading.selector : null;

const accountOf = (reading: OpenReading | null) =>
  reading?.status === "selected" || reading?.status === "unusable" ? reading.account : null;

export const usePicker = create<PickerState>((set, get) => {
  const fail = (error: unknown) => {
    epoch += 1;
    set(closed);
    useApp.getState().reportError(appError(error));
  };

  const step = (move: () => Promise<PickReading>) => async () => {
    const mine = epoch;
    try {
      const reading = await move();
      if (mine === epoch) get().apply(reading);
    } catch (error) {
      if (mine === epoch) fail(error);
    }
  };

  return {
    ...closed,

    start: async () => {
      const mine = ++epoch;
      set({ ...closed, reading: { status: "waiting" } });
      try {
        const recipeLimit = await elementPicker.start();
        if (mine === epoch) set({ recipeLimit });
      } catch (error) {
        if (mine === epoch) fail(error);
      }
    },

    apply: (reading) => {
      if (get().added || get().blocked) return;
      if (reading.status === "idle" || reading.status === "cancelled") {
        epoch += 1;
        set(closed);
        return;
      }
      const open: OpenReading = reading;
      const sameChoice = selectorOf(open) === selectorOf(get().reading);
      set((state) => ({
        reading: open,
        previewing: sameChoice && open.status === "selected" && state.previewing,
      }));
    },

    widen: step(() => elementPicker.widen()),
    narrow: step(() => elementPicker.narrow()),

    togglePreview: async () => {
      const mine = epoch;
      const next = !get().previewing;
      try {
        await elementPicker.preview(next);
        if (mine === epoch) set({ previewing: next });
      } catch (error) {
        if (mine === epoch) fail(error);
      }
    },

    accept: async () => {
      const { reading, busy } = get();
      if (reading?.status !== "selected" || busy) return;
      const mine = epoch;
      set({ busy: true });
      try {
        const added = await elementPicker.accept(reading.selector);
        // The rule is saved even if the pick ended meanwhile, so Settings must list it either way.
        void useApp.getState().loadSites();
        if (mine === epoch) set({ added, reading: null, previewing: false, busy: false });
      } catch (error) {
        if (mine !== epoch) return;
        if (!isProRequired(error)) {
          fail(error);
          return;
        }
        set({ busy: false });
        useApp.getState().openSheet("paywall");
      }
    },

    blockAccount: async () => {
      const { reading, busy } = get();
      const account = accountOf(reading);
      if (!account || busy) return;
      const mine = epoch;
      set({ busy: true });
      try {
        await elementPicker.blockAccount(account);
        if (mine === epoch) {
          epoch += 1;
          set({ ...closed, blocked: account });
        }
      } catch (error) {
        if (mine === epoch) fail(error);
      }
    },

    undo: async () => {
      const mine = epoch;
      set({ busy: true });
      try {
        await elementPicker.undo();
        void useApp.getState().loadSites();
        if (mine === epoch) {
          epoch += 1;
          set(closed);
        }
      } catch (error) {
        if (mine === epoch) fail(error);
      }
    },

    end: () => {
      const { reading, added } = get();
      if (reading || added) void elementPicker.cancel().catch(() => {});
      epoch += 1;
      set(closed);
    },
  };
});
