import type { ClearBrowsingRequest, ClearCapabilities, DataKind } from "../../shared/ipc";

export type ClearScope = "site" | "all";
export type ClearRange = "all" | "day" | "week" | "month";

export const ALL_DATA_KINDS: readonly DataKind[] = ["cache", "cookies", "storage"];

const RANGE_SECONDS: Record<Exclude<ClearRange, "all">, number> = {
  day: 86_400,
  week: 604_800,
  month: 2_592_000,
};

export function scopeChoices(caps: ClearCapabilities): ClearScope[] {
  const scopes: ClearScope[] = [];
  if (caps.oneSite) scopes.push("site");
  if (caps.allSites) scopes.push("all");
  return scopes;
}

export function defaultScope(caps: ClearCapabilities, hasSite: boolean): ClearScope {
  return caps.oneSite && hasSite ? "site" : "all";
}

export function rangeChoices(caps: ClearCapabilities, scope: ClearScope): ClearRange[] {
  return scope === "all" && caps.timeRange ? ["all", "day", "week", "month"] : ["all"];
}

export function sinceFor(range: ClearRange, nowSeconds: number): number | null {
  return range === "all" ? null : nowSeconds - RANGE_SECONDS[range];
}

export interface ClearChoice {
  caps: ClearCapabilities;
  scope: ClearScope;
  site: string | null;
  kinds: readonly DataKind[];
  range: ClearRange;
  nowSeconds: number;
}

export function buildRequest(choice: ClearChoice): ClearBrowsingRequest {
  const allSites = choice.scope === "all";
  return {
    site: allSites ? null : choice.site,
    kinds: choice.caps.chooseKinds ? [...choice.kinds] : [...ALL_DATA_KINDS],
    since: allSites ? sinceFor(choice.range, choice.nowSeconds) : null,
  };
}

export function touchesSignIns(kinds: readonly DataKind[]): boolean {
  return kinds.includes("cookies") || kinds.includes("storage");
}
