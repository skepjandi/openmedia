/**
 * Decides when a slider's value is saved: once, when the gesture ends. A change that arrives with
 * no gesture held (a screen reader's step) is saved after it has stopped for `settleMs`. While a
 * finger or a key is held no timer runs, so a pause in the middle of a drag saves nothing.
 */
export function createCommitGate(initial: (value: number) => void, settleMs = 250) {
  let commit = initial;
  let pending: number | null = null;
  let held = false;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const flush = () => {
    clearTimeout(timer);
    const value = pending;
    pending = null;
    if (value !== null) commit(value);
  };

  return {
    /** Replaces what a save does; the gate's timing is untouched. */
    onCommit(next: (value: number) => void) {
      commit = next;
    },
    change(value: number) {
      pending = value;
      clearTimeout(timer);
      if (!held) timer = setTimeout(flush, settleMs);
    },
    hold() {
      held = true;
      clearTimeout(timer);
    },
    release() {
      held = false;
      flush();
    },
    dispose() {
      clearTimeout(timer);
    },
  };
}
