import { invoke } from "@tauri-apps/api/core";
import { create } from "zustand";
import { localDay } from "./format";
import type { PathSection, PathSections, PathSeconds } from "./pathSections";
import { closedNow, nextOpening, type Schedule, type Schedules } from "./schedule";

export interface UsagePolicy {
  warnSeconds: number | null;
  limitSeconds: number | null;
  /** Draws the site in greys from the reminder on, for the rest of the day. Closes nothing. */
  grayscaleOnWarn?: boolean;
}

/** The limit of every site the user set one for, keyed by host. */
export type UsagePolicies = Record<string, UsagePolicy>;

/** The limit of every part of a site the user set one for, keyed by host and then by section. */
export type SectionPolicies = Record<string, UsagePolicies>;

/** The pause-screen delay in seconds of every site the user set one for, keyed by host. */
export type Pauses = Record<string, number>;

export interface PauseOptions {
  intentions: boolean;
  repause: boolean;
  escalatingDelay: boolean;
}

/**
 * Opt-in open controls of one site; `null` leaves a control off. They belong to the device, like
 * every other usage rule, so another profile is no way around them.
 */
export interface OpenPolicy {
  /** How many times the site may be opened in one local day. */
  dailyLimit: number | null;
  /** How long one foreground session may last, in seconds. */
  sessionSeconds: number | null;
  /** How long the site must have been out of the foreground before it opens again, in seconds. */
  minimumGapSeconds: number | null;
}

export type OpenPolicies = Record<string, OpenPolicy>;

export interface OpenDecision {
  allowed: boolean;
  /** Opens counted today for the site, this one included when it was allowed. */
  opensToday: number;
  blockedBy: "dailyLimit" | "minimumGap" | null;
  /** Seconds until a `minimumGap` block ends; 0 otherwise. */
  waitSeconds: number;
}

/** Every rule the user set: limits for sites and parts of them, schedules and pause screens. */
export interface UsageLimits {
  sites: UsagePolicies;
  sections: SectionPolicies;
  schedules: Schedules;
  pauses: Pauses;
  /** The global switch: off means no site shows a pause screen, whatever its delay. */
  pauseEnabled: boolean;
  pauseOptions: PauseOptions;
  openPolicies: OpenPolicies;
  /** Path sections with a daily allowance, keyed by host. */
  pathSections: PathSections;
}

export const NO_LIMITS: UsageLimits = {
  sites: {},
  sections: {},
  schedules: {},
  pauses: {},
  pauseEnabled: true,
  pauseOptions: { intentions: false, repause: false, escalatingDelay: false },
  openPolicies: {},
  pathSections: {},
};

export interface UsageControl {
  day: string;
  limits: UsageLimits;
  /** Today's seconds per site. */
  seconds: Record<string, number>;
  /** Today's seconds per part of a site. */
  sectionSeconds: Record<string, Record<string, number>>;
  /** Today's counted opens per site that carries open controls. */
  opens: Record<string, number>;
  /** Today's seconds in each path section, per host key and glob. */
  pathSeconds: PathSeconds;
  ready: boolean;
  /** The heads-up the app shows over the page: a reminder, or a part that is over its limit. */
  warning: {
    host: string;
    section: string | null;
    seconds: number;
    reached: boolean;
  } | null;
}

export const useUsageControl = create<UsageControl>(() => ({
  day: localDay(new Date()),
  limits: NO_LIMITS,
  seconds: {},
  sectionSeconds: {},
  opens: {},
  pathSeconds: {},
  ready: false,
  warning: null,
}));

/** The stricter of two thresholds. `null` means there is no threshold, so the other one wins. */
const least = (a: number | null, b: number | null): number | null =>
  a === null ? b : b === null ? a : Math.min(a, b);

/** The stricter of two policies. */
const strictest = (a: UsagePolicy | undefined, b: UsagePolicy): UsagePolicy => ({
  warnSeconds: least(a?.warnSeconds ?? null, b.warnSeconds),
  limitSeconds: least(a?.limitSeconds ?? null, b.limitSeconds),
  ...(a?.grayscaleOnWarn || b.grayscaleOnWarn ? { grayscaleOnWarn: true } : {}),
});

/** True when `site` is `host` itself or a domain around it: a parent domain or a subdomain. */
export const sameSite = (host: string, site: string): boolean =>
  host === site || host.endsWith(`.${site}`) || site.endsWith(`.${host}`);

export function policyForHost(policies: UsagePolicies, host: string): UsagePolicy | undefined {
  // A subdomain's allowance must not bypass a configured parent-domain allowance.
  return Object.keys(policies)
    .filter((site) => sameSite(host, site))
    .map((site) => policies[site])
    .reduce<UsagePolicy | undefined>(strictest, undefined);
}

/**
 * The limit that applies to one part of a site: the strictest one among the host itself and the
 * domains around it, for the same section.
 */
export function policyForSection(
  sections: SectionPolicies,
  host: string,
  section: string,
): UsagePolicy | undefined {
  return Object.keys(sections)
    .filter((site) => sameSite(host, site))
    .map((site) => sections[site][section])
    .filter((policy): policy is UsagePolicy => policy !== undefined)
    .reduce<UsagePolicy | undefined>(strictest, undefined);
}

export function limitReached(policy: UsagePolicy | undefined, seconds: number): boolean {
  return policy?.limitSeconds != null && seconds >= policy.limitSeconds;
}

/**
 * The open controls that apply to `host`: those of the site and of the domains around it, the
 * strictest of each (the smallest budget and session, the longest gap), so a subdomain never
 * escapes the controls of its parent.
 */
export function openPolicyFor(policies: OpenPolicies, host: string): OpenPolicy | undefined {
  const matching = Object.keys(policies)
    .filter((site) => sameSite(host, site))
    .map((site) => policies[site]);
  if (matching.length === 0) return undefined;
  const smallest = (values: (number | null)[]) =>
    values.reduce<number | null>((best, value) => least(best, value), null);
  const gaps = matching
    .map((policy) => policy.minimumGapSeconds)
    .filter((gap): gap is number => gap !== null);
  return {
    dailyLimit: smallest(matching.map((policy) => policy.dailyLimit)),
    sessionSeconds: smallest(matching.map((policy) => policy.sessionSeconds)),
    minimumGapSeconds: gaps.length === 0 ? null : Math.max(...gaps),
  };
}

/** The schedule that applies to `host`: the windows of the site itself and of the domains around it. */
export function scheduleForHost(schedules: Schedules, host: string): Schedule {
  return {
    windows: Object.keys(schedules)
      .filter((site) => sameSite(host, site))
      .flatMap((site) => schedules[site].windows),
  };
}

/** The pause-screen delay that applies to `host`: the longest among the domains around it. */
export function pauseForHost(pauses: Pauses, host: string): number | null {
  const delays = Object.keys(pauses)
    .filter((site) => sameSite(host, site))
    .map((site) => pauses[site]);
  return delays.length === 0 ? null : Math.max(...delays);
}

/**
 * What closes a page: its whole site's daily limit, the limit of the part it is in, or a
 * schedule. A schedule closes the whole site until `opensAt` (`null` when it never opens).
 */
export type PageLock =
  { kind: "site" | "part"; spent: number } | { kind: "schedule"; opensAt: Date | null };

/** Whether the lock shuts the whole site, as opposed to one part of it. */
export const closesSite = (lock: PageLock | null): boolean =>
  lock?.kind === "site" || lock?.kind === "schedule";

/**
 * The limit or schedule that has closed the page at `target`, if any. A part's limit closes only
 * that part; the rest of the site stays open.
 */
export function pageLock(
  limits: UsageLimits,
  seconds: Record<string, number>,
  sectionSeconds: Record<string, Record<string, number>>,
  target: { host: string; section: string },
  now: Date = new Date(),
): PageLock | null {
  const schedule = scheduleForHost(limits.schedules, target.host);
  if (closedNow(schedule, now)) return { kind: "schedule", opensAt: nextOpening(schedule, now) };
  const site = usageSeconds(seconds, target.host);
  if (limitReached(policyForHost(limits.sites, target.host), site)) {
    return { kind: "site", spent: site };
  }
  const part = sectionUsageSeconds(sectionSeconds, target.host, target.section);
  if (limitReached(policyForSection(limits.sections, target.host, target.section), part)) {
    return { kind: "part", spent: part };
  }
  return null;
}

/** Includes a native domain's totals before a newly opened subdomain reports its scope. */
export function usageSeconds(seconds: Record<string, number>, host: string): number {
  let total = 0;
  for (const [site, value] of Object.entries(seconds)) {
    if (sameSite(host, site)) total += value;
  }
  return total;
}

/** Today's seconds in one part of a site, counting the domains around it. */
export function sectionUsageSeconds(
  sectionSeconds: Record<string, Record<string, number>>,
  host: string,
  section: string,
): number {
  let total = 0;
  for (const [site, parts] of Object.entries(sectionSeconds)) {
    if (sameSite(host, site)) total += parts[section] ?? 0;
  }
  return total;
}

export function isUsageBlocked(host: string): boolean {
  const state = useUsageControl.getState();
  return (
    state.ready &&
    (limitReached(policyForHost(state.limits.sites, host), usageSeconds(state.seconds, host)) ||
      closedNow(scheduleForHost(state.limits.schedules, host), new Date()))
  );
}

export const usageLimits = {
  get: () => invoke<UsageLimits>("get_usage_limits"),
  setSite: async (host: string, policy: UsagePolicy): Promise<UsageLimits> => {
    const limits = await invoke<UsageLimits>("set_usage_limit", { host, policy });
    useUsageControl.setState({ limits });
    return limits;
  },
  setSection: async (host: string, section: string, policy: UsagePolicy): Promise<UsageLimits> => {
    const limits = await invoke<UsageLimits>("set_usage_section_limit", { host, section, policy });
    useUsageControl.setState({ limits });
    return limits;
  },
  setSchedule: async (host: string, schedule: Schedule): Promise<UsageLimits> => {
    const limits = await invoke<UsageLimits>("set_usage_schedule", { host, schedule });
    useUsageControl.setState({ limits });
    return limits;
  },
  /** `null` removes the site's pause screen. */
  setPause: async (host: string, seconds: number | null): Promise<UsageLimits> => {
    const limits = await invoke<UsageLimits>("set_usage_pause", { host, seconds });
    useUsageControl.setState({ limits });
    return limits;
  },
  setPauseEnabled: async (enabled: boolean): Promise<UsageLimits> => {
    const limits = await invoke<UsageLimits>("set_usage_pause_enabled", { enabled });
    useUsageControl.setState({ limits });
    return limits;
  },
  setOpenPolicy: async (host: string, policy: OpenPolicy): Promise<UsageLimits> => {
    const limits = await invoke<UsageLimits>("set_usage_open_policy", { host, policy });
    useUsageControl.setState({ limits });
    return limits;
  },
  /** Judges one open and counts it when it may go ahead; see `opens.ts`. */
  beginOpen: (day: string, host: string) => invoke<OpenDecision>("begin_usage_open", { day, host }),
  opensOn: (day: string) => invoke<Record<string, number>>("get_usage_opens", { day }),
  setPathSection: async (
    host: string,
    section: Pick<PathSection, "glob" | "allowanceSeconds" | "exit">,
  ): Promise<UsageLimits> => {
    const limits = await invoke<UsageLimits>("set_usage_path_section", { host, section });
    useUsageControl.setState({ limits });
    return limits;
  },
  removePathSection: async (host: string, glob: string): Promise<UsageLimits> => {
    const limits = await invoke<UsageLimits>("remove_usage_path_section", { host, glob });
    useUsageControl.setState({ limits });
    return limits;
  },
  recordPath: (day: string, host: string, glob: string, seconds: number) =>
    invoke<null>("record_usage_path", { day, host, glob, seconds }),
  pathSecondsOn: (day: string) => invoke<PathSeconds>("get_usage_path_seconds", { day }),
  setPauseOptions: async (options: PauseOptions): Promise<UsageLimits> => {
    const limits = await invoke<UsageLimits>("set_usage_pause_options", { options });
    useUsageControl.setState({ limits });
    return limits;
  },
};

/** The sites whose usage has reached a reminder that asks for the grey look, keyed as the policies are. */
export function greySites(limits: UsagePolicies, seconds: Record<string, number>): string[] {
  return Object.entries(limits)
    .filter(
      ([host, policy]) =>
        policy.grayscaleOnWarn === true &&
        policy.warnSeconds !== null &&
        usageSeconds(seconds, host) >= policy.warnSeconds,
    )
    .map(([host]) => host);
}
