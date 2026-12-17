import type { PendingShortcut } from "../../shared/ipc";

/** The system starts the app and only then runs the intent, so the note can land a moment late. */
const LOOK_AT_MS = [0, 500, 1500, 4000];

export interface PickupDeps {
  take: () => Promise<PendingShortcut | null>;
  perform: (pending: PendingShortcut) => Promise<void>;
  visible: () => boolean;
  onVisibilityChange: (listener: () => void) => () => void;
  /** The system just left a note while the app was already open. */
  onNote: (listener: () => void) => () => void;
}

/**
 * Looks for a note a system shortcut left: now, for a few seconds after each time the app comes to
 * the front, and whenever the intent says it just wrote one. A note is taken once, so a later look
 * finds nothing.
 */
export function startPickup(deps: PickupDeps): () => void {
  let timers: ReturnType<typeof setTimeout>[] = [];
  const cancel = () => {
    for (const timer of timers) clearTimeout(timer);
    timers = [];
  };
  const look = () => {
    cancel();
    timers = LOOK_AT_MS.map((delay) =>
      setTimeout(() => {
        void deps
          .take()
          .catch(() => null)
          .then(async (pending) => {
            if (!pending) return;
            cancel();
            await deps.perform(pending);
          });
      }, delay),
    );
  };
  const stopVisibility = deps.onVisibilityChange(() => {
    if (deps.visible()) look();
  });
  const stopNote = deps.onNote(look);
  look();
  return () => {
    cancel();
    stopVisibility();
    stopNote();
  };
}
