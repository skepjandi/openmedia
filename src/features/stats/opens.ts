import { create } from "zustand";
import { needsPause } from "./pause";
import { openPolicyFor, type OpenPolicies, type OpenPolicy } from "./policy";

/**
 * What counts as an open, and how a session ends. These rules are the user-facing contract of the
 * opt-in open budget, session length and minimum gap; `opens.test.ts` pins each of them.
 *
 * A **stretch** is one run of a retained session in front of the reader. It starts when the session
 * comes in front having never been in front (a site or favorite launched, a link opened) or having
 * been out of view for `AWAY_MS` or more (another tab, a sheet, the app in the background): the
 * same moment the pause screen asks. It continues while the session stays in front, and a look
 * elsewhere shorter than `AWAY_MS` does not end it.
 *
 * An **open** is the first time a stretch has a site in front, counted once per site per stretch.
 * A reload, an in-site navigation, a redirect inside the same site and a return after less than
 * `AWAY_MS` are not opens. Landing on another site by a link or a redirect is an open of that site
 * (once per stretch), because the site budget is about arriving at it. The local day changing in
 * the middle of a stretch does not make a new open.
 *
 * A **session** is a stretch, and its length is the foreground time of the stretch on the site: time with the
 * page in front, the app visible and no pause screen or cover up. The **gap** is measured from the
 * last foreground second the app counted for the site to the moment its next open is judged.
 */

/** What stopped a page from being used, and what the cover says about it. */
export type OpenBlockReason = "dailyLimit" | "minimumGap" | "sessionOver";

export interface OpenBlockInfo {
  host: string;
  reason: OpenBlockReason;
  /** The local day the block was decided on; a daily budget block ends when the day changes. */
  day: string;
  /** When a `minimumGap` block ends, as epoch milliseconds. */
  until: number | null;
  /** Opens counted today for the site, for the cover to show. */
  opens: number;
}

interface OpenControl {
  /** The cover each session carries, if any. Time on a covered page is not counted as use. */
  blocks: Record<string, OpenBlockInfo>;
}

export const useOpenControl = create<OpenControl>(() => ({ blocks: {} }));

function withoutKey<T>(record: Record<string, T>, key: string): Record<string, T> {
  return Object.fromEntries(Object.entries(record).filter(([name]) => name !== key));
}

export function setOpenBlock(sessionId: string, info: OpenBlockInfo | null): void {
  useOpenControl.setState((state) => {
    const rest = withoutKey(state.blocks, sessionId);
    return { blocks: info === null ? rest : { ...rest, [sessionId]: info } };
  });
}

export interface Stretch {
  lastFrontAt: number;
  /** Foreground milliseconds of this stretch, per site. */
  foregroundMs: Record<string, number>;
  /** The sites this stretch has already judged, so none is counted twice. */
  hosts: string[];
}

export interface OpenTracker {
  stretches: Record<string, Stretch>;
  /** The session that was in front at the previous observation. */
  active: string | null;
}

export const NO_OPENS: OpenTracker = { stretches: {}, active: null };

export interface FrontPage {
  sessionId: string;
  host: string;
}

export interface StepInput {
  now: number;
  /** The local day, `YYYY-MM-DD`. */
  day: string;
  /** The page the reader is looking at, or `null` when none is (app hidden, a sheet, no page). */
  front: FrontPage | null;
  /** Whether the front page's time counts towards a session: no pause screen or cover is up. */
  counting: boolean;
  policies: OpenPolicies;
  /** The covers sessions carry now. */
  blocks: Record<string, OpenBlockInfo>;
}

export interface StepResult {
  tracker: OpenTracker;
  /** Ask Rust to judge and count an open of the front page's site. */
  request: boolean;
  /** Take the front session's cover down; what it said no longer holds. */
  clearBlock: boolean;
  /** The front session has used its session length. */
  sessionOver: boolean;
}

const SECOND_MS = 1000;

function stillHolds(
  blocked: OpenBlockInfo,
  policy: OpenPolicy | undefined,
  input: StepInput,
  foregroundMs: number,
): boolean {
  if (policy === undefined) return false;
  switch (blocked.reason) {
    case "dailyLimit":
      return policy.dailyLimit !== null && blocked.day === input.day;
    case "minimumGap":
      return (
        policy.minimumGapSeconds !== null && (blocked.until === null || blocked.until > input.now)
      );
    case "sessionOver":
      return policy.sessionSeconds !== null && foregroundMs >= policy.sessionSeconds * SECOND_MS;
  }
}

/**
 * One observation of what is in front. Pure: the caller keeps the returned tracker and acts on the
 * flags, so each rule above is testable without a page.
 */
export function stepOpens(tracker: OpenTracker, input: StepInput): StepResult {
  const { front, now } = input;
  if (front === null) {
    return {
      tracker: { ...tracker, active: null },
      request: false,
      clearBlock: false,
      sessionOver: false,
    };
  }
  const prior = tracker.stretches[front.sessionId];
  const fresh = needsPause(prior?.lastFrontAt ?? null, now);
  const kept = fresh ? undefined : prior;
  const carried = tracker.active === front.sessionId && input.counting;
  const spent = kept?.foregroundMs[front.host] ?? 0;
  const foregroundMs =
    kept !== undefined && carried ? spent + Math.max(0, now - kept.lastFrontAt) : spent;
  const policy = openPolicyFor(input.policies, front.host);
  let hosts = kept?.hosts ?? [];

  const blocked = input.blocks[front.sessionId];
  const clearBlock =
    blocked !== undefined &&
    (fresh || blocked.host !== front.host || !stillHolds(blocked, policy, input, foregroundMs));
  if (clearBlock && blocked.reason !== "sessionOver") {
    hosts = hosts.filter((host) => host !== front.host);
  }

  const request = policy !== undefined && !hosts.includes(front.host);
  if (!hosts.includes(front.host)) hosts = [...hosts, front.host];

  const sessionOver =
    policy?.sessionSeconds != null &&
    foregroundMs >= policy.sessionSeconds * SECOND_MS &&
    (blocked === undefined || clearBlock);
  return {
    tracker: {
      stretches: {
        ...tracker.stretches,
        [front.sessionId]: {
          lastFrontAt: now,
          foregroundMs: { ...kept?.foregroundMs, [front.host]: foregroundMs },
          hosts,
        },
      },
      active: front.sessionId,
    },
    request,
    clearBlock,
    sessionOver,
  };
}

/** Forgets the stretch of a session that was closed. */
export function forgetSession(tracker: OpenTracker, sessionId: string): OpenTracker {
  const stretches = withoutKey(tracker.stretches, sessionId);
  return { stretches, active: tracker.active === sessionId ? null : tracker.active };
}
