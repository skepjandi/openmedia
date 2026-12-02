import { describe, expect, it, vi } from "vitest";
import { createFollower, createRegionReporter } from "./regionReporter";

const regions = [{ x: 1, y: 2, width: 3, height: 4 }];
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("createRegionReporter", () => {
  it("sends a set once while it does not change", () => {
    const send = vi.fn(() => Promise.resolve());
    const reporter = createRegionReporter(send);
    reporter.report(regions);
    reporter.report([...regions]);
    expect(send).toHaveBeenCalledTimes(1);
  });

  it("sends the same set again after a send failed, so native code is never left without it", async () => {
    const send = vi.fn().mockRejectedValueOnce(new Error("not ready")).mockResolvedValue(undefined);
    const reporter = createRegionReporter(send);
    reporter.report(regions);
    await settle();
    reporter.report(regions);
    expect(send).toHaveBeenCalledTimes(2);
  });

  it("does not let a stale failure erase a newer set", async () => {
    let fail: (error: Error) => void = () => {};
    const send = vi
      .fn()
      .mockImplementationOnce(() => new Promise((_, reject) => (fail = reject)))
      .mockResolvedValue(undefined);
    const reporter = createRegionReporter(send);
    const next = [{ x: 9, y: 9, width: 9, height: 9 }];
    reporter.report(regions);
    reporter.report(next);
    fail(new Error("late"));
    await settle();
    reporter.report(next);
    expect(send).toHaveBeenCalledTimes(2);
  });

  it("sends the last set again once told to forget it", () => {
    const send = vi.fn(() => Promise.resolve());
    const reporter = createRegionReporter(send);
    reporter.report(regions);
    reporter.forget();
    reporter.report(regions);
    expect(send).toHaveBeenCalledTimes(2);
  });
});

describe("createFollower", () => {
  function fakeClock() {
    let time = 0;
    let next = 1;
    const queue = new Map<number, () => void>();
    return {
      clock: {
        request: (callback: () => void) => {
          queue.set(next, callback);
          return next++;
        },
        cancel: (id: number) => queue.delete(id),
        now: () => time,
      },
      frame(milliseconds = 16) {
        time += milliseconds;
        const due = [...queue.values()];
        queue.clear();
        due.forEach((callback) => callback());
      },
      queued: () => queue.size,
    };
  }

  it("steps every frame for the duration after a start, then stops", () => {
    const fake = fakeClock();
    const step = vi.fn();
    createFollower(step, fake.clock, 50).start();
    for (let frame = 0; frame < 10; frame++) fake.frame();
    expect(step).toHaveBeenCalledTimes(4);
    expect(fake.queued()).toBe(0);
  });

  it("is extended by a start while it runs, without a second loop", () => {
    const fake = fakeClock();
    const step = vi.fn();
    const follower = createFollower(step, fake.clock, 50);
    follower.start();
    fake.frame(40);
    follower.start();
    expect(fake.queued()).toBe(1);
    for (let frame = 0; frame < 10; frame++) fake.frame();
    expect(step).toHaveBeenCalledTimes(5);
  });

  it("stops at once and can start again", () => {
    const fake = fakeClock();
    const step = vi.fn();
    const follower = createFollower(step, fake.clock, 50);
    follower.start();
    follower.stop();
    fake.frame();
    expect(step).not.toHaveBeenCalled();
    follower.start();
    fake.frame();
    expect(step).toHaveBeenCalledTimes(1);
  });
});
