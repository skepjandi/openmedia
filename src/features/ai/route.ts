import type { AiState, InputMode, SearchEngine } from "../../shared/ipc";
import { searchUrl } from "../../shared/searchEngines";
import { normalizeWebUrl } from "../../shared/url";

export const MAX_REQUEST_LENGTH = 400;
/** A collector is described in more words than a page change, so its requests may be longer. */
export const MAX_COLLECTOR_REQUEST_LENGTH = 1_500;

/** What the user wants the bar to do with the text. `auto` decides from the text itself. */
export const INPUT_MODES: readonly InputMode[] = ["auto", "link", "search", "chat"];

export type Route =
  | { kind: "empty" }
  | { kind: "address"; url: string }
  | { kind: "search"; url: string }
  | { kind: "request"; request: string }
  | { kind: "hub"; request: string }
  | { kind: "collector"; request: string }
  | { kind: "data"; request: string }
  | { kind: "notLink" }
  | { kind: "paywall" }
  | { kind: "blocked"; reason: "noProvider" | "noPage" };

export interface RouteContext {
  /** `null` while provider settings have not loaded. */
  ai: AiState | null;
  /** The address of the page the user is on, when a site is open. */
  pageUrl: string | null;
  /** Whether the Pro entitlement is active. The assistant is the only Pro route. */
  pro: boolean;
  mode: InputMode;
  /** The engine a `search` route uses. */
  searchEngine: SearchEngine;
  /** A collector conversation is open in the bar: everything typed goes to it. */
  customSearchEngines?: { name: string; nickname: string; urlTemplate: string }[];
  activeCustomSearchEngine?: string | null;
  collector: boolean;
  /** A collector's dashboard is on screen: questions go to the chat about its data. */
  dashboard: boolean;
}

/**
 * The mode the bar opens in: the one the user chose in Settings. Chat is the assistant, so
 * without Pro it opens in Auto. In Auto, a site that already has a chat opens as that chat. On a
 * collector's dashboard it opens as Chat, which there is about the dashboard's data.
 */
export function openingMode(
  preferred: InputMode,
  context: { pro: boolean; siteHasChat: boolean; dashboard: boolean },
): InputMode {
  if (context.dashboard && context.pro) return "chat";
  if (preferred === "chat") return context.pro ? "chat" : "auto";
  if (preferred === "auto" && context.siteHasChat) return "chat";
  return preferred;
}

/** True when an active provider exists and has a key. */
export function providerReady(ai: AiState | null): boolean {
  const active = ai?.providers.find((p) => p.id === ai.activeId);
  return active?.hasKey === true;
}

const isSitePage = (url: string | null): boolean => url !== null && /^https?:\/\//i.test(url);

// Text that starts like a request to change a page ("hide the suggested videos") goes to the
// assistant in auto mode; anything else is a web search. English only: in other languages, pick
// Chat to reach the assistant.
const REQUEST_START =
  /^(hide|remove|block|show|make|change|turn|disable|enable|mute|stop|delete|filter|clean|declutter|get|only|no|don'?t|without|replace|move|dim|collapse|skip|unfollow)\b/i;

const HUB_REQUEST =
  /\b(?:hub|multi[- ]site|combin(?:e|ed|ation|ing))\b|\bnew recipe\b.{0,120}\b(?:messages?|inbox(?:es)?)\b/i;

// A request to read data from a site ("track the price of every laptop"), or a mention of
// collectors. Chat mode only; the bar's Collect button reaches the collector assistant in any language.
const COLLECTOR_REQUEST =
  /^(?:track|monitor|collect|scrape|keep track of|keep an eye on)\b|\bcollectors?\b/i;

const isCollectorText = (text: string): boolean =>
  !HUB_REQUEST.test(text) && COLLECTOR_REQUEST.test(text);

/** How much the bar accepts for this text: collector requests are the only long ones. */
export function maxRequestLength(
  text: string,
  context: { mode: InputMode; collector: boolean; dashboard: boolean },
) {
  const collector =
    context.collector || (context.mode === "chat" && !context.dashboard && isCollectorText(text));
  return collector ? MAX_COLLECTOR_REQUEST_LENGTH : MAX_REQUEST_LENGTH;
}

/** An assistant request. Pro is checked first so a free user is shown the paywall, not setup steps. */
function assistantRoute(text: string, context: RouteContext): Route {
  if (!context.pro) return { kind: "paywall" };
  if (!providerReady(context.ai)) return { kind: "blocked", reason: "noProvider" };
  if (!isSitePage(context.pageUrl)) return { kind: "blocked", reason: "noPage" };
  return { kind: "request", request: text.slice(0, MAX_REQUEST_LENGTH) };
}

/** A hub request has no current-page dependency: its only context is the user's words. */
function hubRoute(text: string, context: RouteContext): Route {
  if (!context.pro) return { kind: "paywall" };
  if (!providerReady(context.ai)) return { kind: "blocked", reason: "noProvider" };
  return { kind: "hub", request: text.slice(0, MAX_REQUEST_LENGTH) };
}

/** A collector request has no current-page dependency either: it reads the pages it is told about. */
function collectorRoute(text: string, context: RouteContext): Route {
  if (!context.pro) return { kind: "paywall" };
  if (!providerReady(context.ai)) return { kind: "blocked", reason: "noProvider" };
  return { kind: "collector", request: text.slice(0, MAX_COLLECTOR_REQUEST_LENGTH) };
}

/** A question about a dashboard's data has no page dependency: it reads what the collector kept. */
function dataRoute(text: string, context: RouteContext): Route {
  if (!context.pro) return { kind: "paywall" };
  if (!providerReady(context.ai)) return { kind: "blocked", reason: "noProvider" };
  return { kind: "data", request: text.slice(0, MAX_REQUEST_LENGTH) };
}

/**
 * Decides what the typed text does. Links and searches are free; only the assistant is Pro.
 *
 * - `link`: opens the text as an address, or says it is not one.
 * - `search`: searches the web for the text.
 * - `chat`: hub or combination requests use the hub builder, requests to read data from a site use
 *   the collector assistant; other text is a page-scoped request. On a collector's dashboard all of
 *   it is a question about that dashboard's data.
 * - While a collector conversation is open (`context.collector`), all text goes to it.
 * - `auto`: an address opens, text that starts like a change request goes to the assistant,
 *   anything else is searched. On a dashboard that text is a question about its data.
 */
export function routeInput(text: string, context: RouteContext): Route {
  const trimmed = text.trim();
  if (trimmed === "") return { kind: "empty" };
  if (context.collector) return collectorRoute(trimmed, context);
  const engineQuery = /^!([a-z0-9-]{1,16})\s+([\s\S]+)$/i.exec(trimmed);
  const addressed =
    engineQuery &&
    context.customSearchEngines?.find(
      (engine) => engine.nickname.toLowerCase() === engineQuery[1].toLowerCase(),
    );
  if (addressed && context.mode !== "chat" && context.mode !== "link") {
    return {
      kind: "search",
      url: searchUrl(
        engineQuery[2],
        context.searchEngine,
        context.customSearchEngines ?? [],
        addressed.nickname,
      ),
    };
  }
  const url = normalizeWebUrl(trimmed);
  switch (context.mode) {
    case "link":
      return url ? { kind: "address", url } : { kind: "notLink" };
    case "search":
      return {
        kind: "search",
        url: searchUrl(
          trimmed,
          context.searchEngine,
          context.customSearchEngines ?? [],
          context.activeCustomSearchEngine ?? undefined,
        ),
      };
    case "chat":
      if (context.dashboard) return dataRoute(trimmed, context);
      if (HUB_REQUEST.test(trimmed)) return hubRoute(trimmed, context);
      return isCollectorText(trimmed)
        ? collectorRoute(trimmed, context)
        : assistantRoute(trimmed, context);
    case "auto":
      if (url) return { kind: "address", url };
      if (REQUEST_START.test(trimmed)) {
        return context.dashboard ? dataRoute(trimmed, context) : assistantRoute(trimmed, context);
      }
      return {
        kind: "search",
        url: searchUrl(
          trimmed,
          context.searchEngine,
          context.customSearchEngines ?? [],
          context.activeCustomSearchEngine ?? undefined,
        ),
      };
  }
}
