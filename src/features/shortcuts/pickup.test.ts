import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { PendingShortcut } from "../../shared/ipc";
import { startPickup, type PickupDeps } from "./pickup";

const note: PendingShortcut = { kind: "focus", id: "m1" };

function setup(takes: (PendingShortcut | null)[]) {
  let visible = true;
  let listener: () => void = () => undefined;
  let noteListener: () => void = () => undefined;
  const queue = [...takes];
  const deps: PickupDeps = {
    take: vi.fn(() => Promise.resolve(queue.shift() ?? null)),
    perform: vi.fn(() => Promise.resolve()),
    visible: () => visible,
    onVisibilityChange: (next) => {
      listener = next;
      return () => {
        listener = () => undefined;
      };
    },
    onNote: (next) => {
      noteListener = next;
      return () => {
        noteListener = () => undefined;
      };
    },
  };
  return {
    deps,
    show: () => {
      visible = true;
      listener();
    },
    hide: () => {
      visible = false;
      listener();
    },
    nudge: () => noteListener(),
  };
}

describe("startPickup", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("performs a note that is already there and stops looking", async () => {
    const { deps } = setup([note]);
    startPickup(deps);
    await vi.advanceTimersByTimeAsync(5000);
    expect(deps.perform).toHaveBeenCalledOnce();
    expect(deps.perform).toHaveBeenCalledWith(note);
    expect(deps.take).toHaveBeenCalledOnce();
  });

  it("finds a note that lands a moment after the app starts", async () => {
    const { deps } = setup([null, null, note]);
    startPickup(deps);
    await vi.advanceTimersByTimeAsync(5000);
    expect(deps.perform).toHaveBeenCalledWith(note);
    expect(deps.take).toHaveBeenCalledTimes(3);
  });

  it("looks again when the app comes back to the front, not when it leaves", async () => {
    const { deps, show, hide } = setup([null, null, null, null, note]);
    startPickup(deps);
    await vi.advanceTimersByTimeAsync(5000);
    expect(deps.perform).not.toHaveBeenCalled();
    hide();
    await vi.advanceTimersByTimeAsync(5000);
    expect(deps.take).toHaveBeenCalledTimes(4);
    show();
    await vi.advanceTimersByTimeAsync(5000);
    expect(deps.perform).toHaveBeenCalledWith(note);
  });

  it("looks at once when the intent says it left a note while the app was open", async () => {
    const { deps, nudge } = setup([null, null, null, null, note]);
    startPickup(deps);
    await vi.advanceTimersByTimeAsync(5000);
    expect(deps.perform).not.toHaveBeenCalled();
    nudge();
    await vi.advanceTimersByTimeAsync(5000);
    expect(deps.perform).toHaveBeenCalledWith(note);
  });

  it("does nothing after it is stopped", async () => {
    const { deps, show } = setup([note]);
    const stop = startPickup(deps);
    stop();
    show();
    await vi.advanceTimersByTimeAsync(5000);
    expect(deps.take).not.toHaveBeenCalled();
    expect(deps.perform).not.toHaveBeenCalled();
  });

  it("keeps looking when a read fails", async () => {
    const { deps } = setup([note]);
    vi.mocked(deps.take).mockRejectedValueOnce(new Error("busy"));
    startPickup(deps);
    await vi.advanceTimersByTimeAsync(5000);
    expect(deps.perform).toHaveBeenCalledWith(note);
  });
});
