import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createHealthScheduler } from "./ruleHealth";

describe("rule health scheduling", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  const setup = () => {
    const observe = vi.fn(() => Promise.resolve());
    const settled = vi.fn();
    const failed = vi.fn();
    return {
      observe,
      settled,
      failed,
      scheduler: createHealthScheduler(observe, settled, failed, 1000),
    };
  };

  it("counts a page only after it has had time to fill in", async () => {
    const { observe, settled, scheduler } = setup();
    scheduler.loadFinished("a");
    vi.advanceTimersByTime(999);
    expect(observe).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    expect(observe).toHaveBeenCalledWith("a");
    expect(settled).toHaveBeenCalledTimes(1);
    expect(scheduler.pending()).toBe(0);
  });

  it("does not count a page that started loading again", async () => {
    const { observe, scheduler } = setup();
    scheduler.loadFinished("a");
    vi.advanceTimersByTime(500);
    scheduler.loadStarted("a");
    await vi.advanceTimersByTimeAsync(5000);
    expect(observe).not.toHaveBeenCalled();
  });

  it("counts one load once, however many finish signals arrive", async () => {
    const { observe, scheduler } = setup();
    scheduler.loadFinished("a");
    await vi.advanceTimersByTimeAsync(600);
    scheduler.loadFinished("a");
    await vi.advanceTimersByTimeAsync(5000);
    expect(observe).toHaveBeenCalledTimes(1);
  });

  it("keeps sessions apart and drops a closed one", async () => {
    const { observe, scheduler } = setup();
    scheduler.loadFinished("a");
    scheduler.loadFinished("b");
    scheduler.closed("a");
    await vi.advanceTimersByTimeAsync(1000);
    expect(observe).toHaveBeenCalledTimes(1);
    expect(observe).toHaveBeenCalledWith("b");
  });

  it("reports a failed count instead of throwing", async () => {
    const { settled, failed, scheduler } = setup();
    const boom = new Error("no");
    const observe = vi.fn(() => Promise.reject(boom));
    const failing = createHealthScheduler(observe, settled, failed, 10);
    failing.loadFinished("a");
    await vi.advanceTimersByTimeAsync(10);
    expect(failed).toHaveBeenCalledWith(boom);
    expect(settled).not.toHaveBeenCalled();
    expect(scheduler.pending()).toBe(0);
  });
});
