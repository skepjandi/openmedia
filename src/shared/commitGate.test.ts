import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createCommitGate } from "./commitGate";

describe("createCommitGate", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("saves nothing while a finger is held, however long it pauses, then saves the last value on release", () => {
    const commit = vi.fn();
    const gate = createCommitGate(commit);
    gate.hold();
    gate.change(10);
    vi.advanceTimersByTime(1000);
    gate.change(20);
    vi.advanceTimersByTime(1000);
    expect(commit).not.toHaveBeenCalled();
    gate.release();
    expect(commit).toHaveBeenCalledOnce();
    expect(commit).toHaveBeenCalledWith(20);
  });

  it("saves a change made with nothing held once it has settled", () => {
    const commit = vi.fn();
    const gate = createCommitGate(commit);
    gate.change(5);
    vi.advanceTimersByTime(100);
    gate.change(6);
    vi.advanceTimersByTime(249);
    expect(commit).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(commit).toHaveBeenCalledExactlyOnceWith(6);
  });

  it("does not save again on release when the value was already saved", () => {
    const commit = vi.fn();
    const gate = createCommitGate(commit);
    gate.change(5);
    vi.advanceTimersByTime(300);
    gate.release();
    expect(commit).toHaveBeenCalledOnce();
  });
});
