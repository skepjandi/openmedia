import { describe, expect, it } from "vitest";
import { AWAY_MS } from "./pause";
import {
  NO_OPENS,
  forgetSession,
  stepOpens,
  type FrontPage,
  type OpenBlockInfo,
  type OpenTracker,
  type StepInput,
  type StepResult,
} from "./opens";
import type { OpenPolicies } from "./policy";

const DAY = "2026-12-15";
const START = Date.parse("2026-12-15T09:00:00");
const BUDGET: OpenPolicies = {
  "a.com": { dailyLimit: 2, sessionSeconds: 600, minimumGapSeconds: 300 },
  "b.com": { dailyLimit: 1, sessionSeconds: null, minimumGapSeconds: null },
};
const A: FrontPage = { sessionId: "s1", host: "a.com" };
const B: FrontPage = { sessionId: "s2", host: "b.com" };

/** Drives `stepOpens` through a timeline, remembering the covers like the shell does. */
class Run {
  tracker: OpenTracker = NO_OPENS;
  blocks: Record<string, OpenBlockInfo> = {};
  requests: string[] = [];
  now = START;
  day = DAY;

  constructor(public policies: OpenPolicies = BUDGET) {}

  at(seconds: number): this {
    this.now = START + seconds * 1000;
    return this;
  }

  see(front: FrontPage | null, counting = true): StepResult {
    const input: StepInput = {
      now: this.now,
      day: this.day,
      front,
      counting: counting && (front === null || this.blocks[front.sessionId] === undefined),
      policies: this.policies,
      blocks: this.blocks,
    };
    const result = stepOpens(this.tracker, input);
    this.tracker = result.tracker;
    if (front && result.clearBlock) {
      this.blocks = Object.fromEntries(
        Object.entries(this.blocks).filter(([id]) => id !== front.sessionId),
      );
    }
    if (front && result.request) this.requests.push(front.host);
    if (front && result.sessionOver) {
      this.blocks[front.sessionId] = {
        host: front.host,
        reason: "sessionOver",
        day: this.day,
        until: null,
        opens: 0,
      };
    }
    return result;
  }

  /** The front page stays in front for `seconds`, observed once a second. */
  stay(front: FrontPage, seconds: number): void {
    const from = (this.now - START) / 1000;
    for (let second = 1; second <= seconds; second++) this.at(from + second).see(front);
  }

  block(sessionId: string, info: Partial<OpenBlockInfo> & Pick<OpenBlockInfo, "reason">): void {
    this.blocks[sessionId] = { host: "a.com", day: this.day, until: null, opens: 2, ...info };
  }
}

describe("what counts as an open", () => {
  it("counts a direct open once and not again while the page stays in front", () => {
    const run = new Run();
    run.see(A);
    run.stay(A, 120);
    expect(run.requests).toEqual(["a.com"]);
  });

  it("does not count a reload, an in-site navigation or a redirect inside the site", () => {
    const run = new Run();
    run.see(A);
    // A reload or navigation changes only the page's address; the session and its site stay.
    run.at(5).see({ sessionId: "s1", host: "a.com" });
    run.at(6).see({ sessionId: "s1", host: "a.com" });
    expect(run.requests).toEqual(["a.com"]);
  });

  it("counts landing on another policed site once, and not when coming back to the first", () => {
    const run = new Run();
    run.see(A);
    run.at(3).see({ sessionId: "s1", host: "b.com" });
    run.at(4).see({ sessionId: "s1", host: "b.com" });
    run.at(5).see({ sessionId: "s1", host: "a.com" });
    run.at(6).see({ sessionId: "s1", host: "b.com" });
    expect(run.requests).toEqual(["a.com", "b.com"]);
  });

  it("counts a first look at a retained session, and a return only after a minute away", () => {
    const run = new Run();
    run.see(A);
    run.at(10).see(B);
    expect(run.requests).toEqual(["a.com", "b.com"]);
    run.at(40).see(A);
    expect(run.requests).toEqual(["a.com", "b.com"]);
    run.at(41).see(B);
    run.at(41 + AWAY_MS / 1000).see(A);
    expect(run.requests).toEqual(["a.com", "b.com", "a.com"]);
  });

  it("treats a short background as the same stretch and a long one as a new open", () => {
    const run = new Run();
    run.see(A);
    run.at(2).see(null);
    run.at(40).see(A);
    expect(run.requests).toEqual(["a.com"]);
    run.at(41).see(A);
    run.at(42).see(null);
    run.at(42 + AWAY_MS / 1000).see(A);
    expect(run.requests).toEqual(["a.com", "a.com"]);
  });

  it("does not count a day change in the middle of a stretch", () => {
    const run = new Run();
    run.see(A);
    run.day = "2026-12-16";
    run.stay(A, 30);
    expect(run.requests).toEqual(["a.com"]);
  });

  it("does nothing for a site without controls, or when every control is off", () => {
    const none = new Run({});
    none.see(A);
    none.stay(A, 1000);
    expect(none.requests).toEqual([]);
    expect(none.blocks).toEqual({});
    const other = new Run();
    other.see({ sessionId: "s9", host: "c.com" });
    other.stay({ sessionId: "s9", host: "c.com" }, 1000);
    expect(other.requests).toEqual([]);
  });

  it("does nothing while no page is in front", () => {
    const run = new Run();
    expect(run.see(null)).toMatchObject({ request: false, clearBlock: false, sessionOver: false });
  });
});

describe("how a session ends", () => {
  it("is over after its length of foreground time", () => {
    const run = new Run();
    run.see(A);
    run.stay(A, 599);
    expect(run.blocks).toEqual({});
    run.stay(A, 1);
    expect(run.blocks.s1?.reason).toBe("sessionOver");
  });

  it("does not count time with the page out of view or covered", () => {
    const run = new Run();
    run.see(A);
    run.stay(A, 300);
    run.at(301).see(null);
    run.at(330).see(A);
    run.stay(A, 200);
    expect(run.blocks).toEqual({});
    run.at(530).see(A, false);
    run.at(1000).see(A, false);
    expect(run.blocks).toEqual({});
  });

  it("starts over with a new stretch", () => {
    const run = new Run();
    run.see(A);
    run.stay(A, 600);
    expect(run.blocks.s1?.reason).toBe("sessionOver");
    run.at(700).see(null);
    run.at(700 + AWAY_MS / 1000).see(A);
    expect(run.blocks).toEqual({});
    expect(run.requests).toEqual(["a.com", "a.com"]);
  });

  it("lifts the cover when the length is raised or the control is turned off", () => {
    const run = new Run();
    run.see(A);
    run.stay(A, 600);
    run.policies = { "a.com": { ...BUDGET["a.com"], sessionSeconds: 1200 } };
    run.at(601).see(A);
    expect(run.blocks).toEqual({});
    run.stay(A, 600);
    expect(run.blocks.s1?.reason).toBe("sessionOver");
    run.policies = {};
    run.at(1300).see(A);
    expect(run.blocks).toEqual({});
  });

  it("counts a session per site", () => {
    const run = new Run();
    run.see(A);
    run.stay(A, 500);
    run.at(502).see({ sessionId: "s1", host: "b.com" });
    run.stay({ sessionId: "s1", host: "b.com" }, 500);
    expect(run.blocks).toEqual({});
  });
});

describe("blocked opens", () => {
  it("keeps a daily-budget cover for the day and judges again the next day", () => {
    const run = new Run();
    run.see(A);
    run.block("s1", { reason: "dailyLimit" });
    run.stay(A, 5);
    expect(run.requests).toEqual(["a.com"]);
    run.day = "2026-12-16";
    run.at(10).see(A);
    expect(run.blocks).toEqual({});
    expect(run.requests).toEqual(["a.com", "a.com"]);
  });

  it("keeps a gap cover until its time passes, then judges again", () => {
    const run = new Run();
    run.see(A);
    run.block("s1", { reason: "minimumGap", until: START + 30_000 });
    run.stay(A, 29);
    expect(run.requests).toEqual(["a.com"]);
    run.at(30).see(A);
    expect(run.blocks).toEqual({});
    expect(run.requests).toEqual(["a.com", "a.com"]);
  });

  it("judges again when the budget is raised or removed", () => {
    const run = new Run();
    run.see(A);
    run.block("s1", { reason: "dailyLimit" });
    run.policies = { "a.com": { ...BUDGET["a.com"], dailyLimit: null } };
    run.at(2).see(A);
    expect(run.blocks).toEqual({});
    expect(run.requests).toEqual(["a.com", "a.com"]);
  });

  it("drops the cover when the page moves to another site", () => {
    const run = new Run();
    run.see(A);
    run.block("s1", { reason: "dailyLimit" });
    run.at(2).see({ sessionId: "s1", host: "b.com" });
    expect(run.blocks).toEqual({});
    expect(run.requests).toEqual(["a.com", "b.com"]);
  });

  it("forgets a closed session", () => {
    const run = new Run();
    run.see(A);
    run.tracker = forgetSession(run.tracker, "s1");
    expect(run.tracker.stretches).toEqual({});
    run.at(2).see(A);
    expect(run.requests).toEqual(["a.com", "a.com"]);
  });
});
