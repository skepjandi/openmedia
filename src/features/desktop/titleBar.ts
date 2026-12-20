import type { CustomSearchEngine, SearchEngine } from "../../shared/ipc";
import { isStorelessDesktop } from "../../shared/platform";
import { routeInput } from "../ai/route";
import { normalizeWebUrl } from "../../shared/url";

/** Height, in CSS pixels, of the bar that stands in for the window frame on Windows and Linux. */
export const TITLE_BAR_SIZE = 40;

/**
 * Windows and Linux draw no system title bar (Rust turns the frame off), so the shell draws its
 * own. macOS keeps its native one.
 */
export const titleBarActive = (userAgent: string = navigator.userAgent): boolean =>
  isStorelessDesktop(userAgent);

export type AddressTarget = { kind: "address" | "search"; url: string };

export interface AddressContext {
  searchEngine: SearchEngine;
  customSearchEngines: CustomSearchEngine[];
  activeCustomSearchEngine: string | null;
}

/**
 * What a browser address bar does with the text: an address opens, anything else is searched
 * (`!nickname text` uses that custom engine). Unlike the command bar it never reaches the
 * assistant.
 */
export function addressTarget(text: string, context: AddressContext): AddressTarget | null {
  const route = routeInput(text, {
    ai: null,
    pageUrl: null,
    pro: false,
    mode: normalizeWebUrl(text) ? "link" : "search",
    searchEngine: context.searchEngine,
    customSearchEngines: context.customSearchEngines,
    activeCustomSearchEngine: context.activeCustomSearchEngine,
    collector: false,
    dashboard: false,
  });
  return route.kind === "address" || route.kind === "search" ? route : null;
}

/** An address as a person reads it while not editing: no scheme, no lone trailing slash. */
export function shortAddress(url: string): string {
  return url.replace(/^https?:\/\//i, "").replace(/\/$/, "");
}
