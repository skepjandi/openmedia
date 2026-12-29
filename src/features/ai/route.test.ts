import { describe, expect, it } from "vitest";
import {
  MAX_COLLECTOR_REQUEST_LENGTH,
  MAX_REQUEST_LENGTH,
  maxRequestLength,
  openingMode,
  providerReady,
  routeInput,
  type RouteContext,
} from "./route";
import { searchUrl } from "../../shared/searchEngines";
import type { AiState } from "../../shared/ipc";

const provider = (hasKey: boolean) => ({
  id: "p",
  name: "P",
  kind: "anthropic" as const,
  baseUrl: "https://api.anthropic.com",
  model: null,
  hasKey,
});
const ready: AiState = { providers: [provider(true)], activeId: "p" };
const page = "https://www.youtube.com/watch?v=1";
const context = (overrides: Partial<RouteContext> = {}): RouteContext => ({
  ai: ready,
  pageUrl: page,
  pro: true,
  mode: "auto",
  searchEngine: "duckDuckGo",
  collector: false,
  dashboard: false,
  ...overrides,
});

describe("routeInput", () => {
  it("is empty for blank text in every mode", () => {
    for (const mode of ["auto", "link", "search", "chat"] as const) {
      expect(routeInput("   ", context({ mode }))).toEqual({ kind: "empty" });
    }
  });

  describe("auto", () => {
    it("opens addresses for a free user with no provider or page", () => {
      expect(routeInput("youtube.com", context({ ai: null, pageUrl: null, pro: false }))).toEqual({
        kind: "address",
        url: "https://youtube.com/",
      });
    });

    it("searches plain text for a free user", () => {
      expect(routeInput(" cheap flights to rome ", context({ pro: false }))).toEqual({
        kind: "search",
        url: "https://duckduckgo.com/?q=cheap%20flights%20to%20rome",
      });
    });

    it("sends change requests to the assistant", () => {
      expect(routeInput("  hide the suggested videos ", context())).toEqual({
        kind: "request",
        request: "hide the suggested videos",
      });
    });

    it("asks a free user for setup, not a paywall, for a change request", () => {
      expect(routeInput("hide stories", context({ pro: false, ai: null, pageUrl: null }))).toEqual({
        kind: "blocked",
        reason: "noProvider",
      });
    });
  });

  describe("link", () => {
    it("opens addresses and rejects other text without paywall or search", () => {
      expect(routeInput("reddit.com", context({ mode: "link", pro: false }))).toEqual({
        kind: "address",
        url: "https://reddit.com/",
      });
      expect(routeInput("hide stories", context({ mode: "link", pro: false }))).toEqual({
        kind: "notLink",
      });
    });
  });

  describe("search", () => {
    it("searches everything, including text that looks like a request or an address", () => {
      expect(routeInput("hide stories", context({ mode: "search", pro: false }))).toEqual({
        kind: "search",
        url: searchUrl("hide stories", "duckDuckGo"),
      });
      expect(routeInput("reddit.com", context({ mode: "search", pro: false }))).toEqual({
        kind: "search",
        url: searchUrl("reddit.com", "duckDuckGo"),
      });
    });

    it("searches with the engine the user picked", () => {
      expect(routeInput("cats", context({ mode: "search", searchEngine: "google" }))).toEqual({
        kind: "search",
        url: "https://www.google.com/search?q=cats",
      });
      expect(routeInput("cats", context({ searchEngine: "yahoo" }))).toEqual({
        kind: "search",
        url: "https://search.yahoo.com/search?p=cats",
      });
    });

    it("routes a nickname command to its saved custom HTTPS template", () => {
      expect(
        routeInput(
          "!kagi red panda",
          context({
            customSearchEngines: [
              {
                name: "Kagi",
                nickname: "kagi",
                urlTemplate: "https://kagi.com/search?q=%s",
              },
            ],
          }),
        ),
      ).toEqual({ kind: "search", url: "https://kagi.com/search?q=red%20panda" });
    });

    it("encodes the query so it cannot add parameters", () => {
      expect(searchUrl("a&b=c#d")).toBe("https://www.google.com/search?q=a%26b%3Dc%23d");
      expect(searchUrl("a&b=c#d", "brave")).toBe("https://search.brave.com/search?q=a%26b%3Dc%23d");
    });
  });

  describe("chat", () => {
    it("sends a free user's chat text to the assistant, and collector requests to the paywall", () => {
      expect(routeInput("hide stories", context({ mode: "chat", pro: false }))).toEqual({
        kind: "request",
        request: "hide stories",
      });
      expect(
        routeInput("track the price of every laptop", context({ mode: "chat", pro: false })),
      ).toEqual({
        kind: "paywall",
      });
    });

    it("sends any text to the assistant for a Pro user", () => {
      expect(routeInput("cheap flights", context({ mode: "chat" }))).toEqual({
        kind: "request",
        request: "cheap flights",
      });
    });

    it("blocks requests without a ready provider", () => {
      const none: AiState = { providers: [provider(false)], activeId: "p" };
      for (const ai of [null, none, { providers: [provider(true)], activeId: null }]) {
        expect(routeInput("hide stories", context({ mode: "chat", ai }))).toEqual({
          kind: "blocked",
          reason: "noProvider",
        });
      }
      expect(providerReady(ready)).toBe(true);
    });

    it("blocks requests with no site page", () => {
      for (const pageUrl of [null, "about:blank"]) {
        expect(routeInput("hide stories", context({ mode: "chat", pageUrl }))).toEqual({
          kind: "blocked",
          reason: "noPage",
        });
      }
    });
  });
  describe("hub requests from chat", () => {
    it("routes a site-combination request without a page", () => {
      expect(
        routeInput("combine websites for messages", context({ mode: "chat", pageUrl: null })),
      ).toEqual({
        kind: "hub",
        request: "combine websites for messages",
      });
    });

    it("routes a direct-message recipe prompt without a page", () => {
      const request =
        "new recipe, with only direct messages of whatsapp, facebook, instagram, linkedin";
      expect(routeInput(request, context({ mode: "chat", pageUrl: null }))).toEqual({
        kind: "hub",
        request,
      });
    });
    it("routes another combined page request without a current page", () => {
      const request = "make another combined page for messaging";
      expect(routeInput(request, context({ mode: "chat", pageUrl: null }))).toEqual({
        kind: "hub",
        request,
      });
    });

    it("routes a hub request for a free user and requires a provider", () => {
      expect(routeInput("make a hub", context({ mode: "chat", pro: false }))).toEqual({
        kind: "hub",
        request: "make a hub",
      });
      expect(routeInput("make a hub", context({ mode: "chat", ai: null, pageUrl: null }))).toEqual({
        kind: "blocked",
        reason: "noProvider",
      });
    });
  });

  describe("collector requests", () => {
    const request = "track the price of every laptop on this shop";

    it("routes a data request from chat without a page", () => {
      expect(routeInput(request, context({ mode: "chat", pageUrl: null }))).toEqual({
        kind: "collector",
        request,
      });
      expect(routeInput("make me a collector for jobs", context({ mode: "chat" }))).toEqual({
        kind: "collector",
        request: "make me a collector for jobs",
      });
    });

    it("keeps page changes and hubs on their own routes", () => {
      expect(routeInput("hide the suggested videos", context({ mode: "chat" })).kind).toBe(
        "request",
      );
      expect(routeInput("track and combine my inboxes", context({ mode: "chat" })).kind).toBe(
        "hub",
      );
    });

    it("leaves auto mode alone, so a search for the word track is still a search", () => {
      expect(routeInput(request, context({ mode: "auto" })).kind).toBe("search");
    });

    it("sends everything to the collector while its conversation is open, in any mode", () => {
      for (const mode of ["auto", "link", "search", "chat"] as const) {
        expect(
          routeInput("add a page for the cheapest", context({ mode, collector: true })),
        ).toEqual({ kind: "collector", request: "add a page for the cheapest" });
      }
    });

    it("paywalls free users and requires a provider", () => {
      expect(routeInput(request, context({ mode: "chat", pro: false }))).toEqual({
        kind: "paywall",
      });
      expect(routeInput(request, context({ collector: true, ai: null }))).toEqual({
        kind: "blocked",
        reason: "noProvider",
      });
    });

    it("keeps a long description whole, and cuts only past the collector limit", () => {
      const long = `${request} ${"x".repeat(MAX_COLLECTOR_REQUEST_LENGTH)}`;
      const route = routeInput(long, context({ mode: "chat" }));
      expect(route.kind === "collector" && route.request.length).toBe(MAX_COLLECTOR_REQUEST_LENGTH);
      const mid = `${request} ${"x".repeat(MAX_REQUEST_LENGTH)}`;
      expect(routeInput(mid, context({ mode: "chat" }))).toEqual({
        kind: "collector",
        request: mid,
      });
    });
  });

  describe("maxRequestLength", () => {
    it("allows long text only for a collector request", () => {
      const chat = { mode: "chat", collector: false, dashboard: false } as const;
      expect(maxRequestLength("hide stories", chat)).toBe(MAX_REQUEST_LENGTH);
      expect(maxRequestLength("track prices", chat)).toBe(MAX_COLLECTOR_REQUEST_LENGTH);
      expect(
        maxRequestLength("track prices", { mode: "auto", collector: false, dashboard: false }),
      ).toBe(MAX_REQUEST_LENGTH);
      expect(maxRequestLength("", { mode: "link", collector: true, dashboard: false })).toBe(
        MAX_COLLECTOR_REQUEST_LENGTH,
      );
      expect(maxRequestLength("combine tracked collectors", chat)).toBe(MAX_REQUEST_LENGTH);
    });

    it("keeps a dashboard question short even when it mentions collectors", () => {
      const asked = { mode: "chat", collector: false, dashboard: true } as const;
      expect(maxRequestLength("which collector run failed", asked)).toBe(MAX_REQUEST_LENGTH);
    });
  });

  describe("on a collector's dashboard", () => {
    const onDashboard = (overrides: Partial<RouteContext> = {}) =>
      context({ dashboard: true, pageUrl: null, ...overrides });

    it("sends every Chat text to the dashboard's data, with no page needed", () => {
      for (const text of ["what got cheaper?", "track prices", "combine these", "example.com"]) {
        expect(routeInput(text, onDashboard({ mode: "chat" }))).toEqual({
          kind: "data",
          request: text,
        });
      }
    });

    it("treats a request-like text in Auto as a question, but still opens addresses and searches", () => {
      expect(routeInput("show me the biggest drops", onDashboard())).toEqual({
        kind: "data",
        request: "show me the biggest drops",
      });
      expect(routeInput("example.com", onDashboard())).toEqual({
        kind: "address",
        url: "https://example.com/",
      });
      expect(routeInput("cheap flights", onDashboard())).toEqual({
        kind: "search",
        url: searchUrl("cheap flights", "duckDuckGo"),
      });
    });

    it("asks for Pro first, then for a provider", () => {
      expect(routeInput("what changed?", onDashboard({ mode: "chat", pro: false }))).toEqual({
        kind: "paywall",
      });
      expect(routeInput("what changed?", onDashboard({ mode: "chat", ai: null }))).toEqual({
        kind: "blocked",
        reason: "noProvider",
      });
    });

    it("cuts a long question at the request limit", () => {
      const route = routeInput("a".repeat(MAX_REQUEST_LENGTH + 50), onDashboard({ mode: "chat" }));
      expect(route).toEqual({ kind: "data", request: "a".repeat(MAX_REQUEST_LENGTH) });
    });

    it("leaves an open collector conversation in charge", () => {
      expect(routeInput("make it hourly", onDashboard({ mode: "chat", collector: true }))).toEqual({
        kind: "collector",
        request: "make it hourly",
      });
    });
  });
});

describe("openingMode", () => {
  it("opens in the mode the user chose", () => {
    for (const mode of ["auto", "link", "search"] as const) {
      expect(openingMode(mode, { pro: false, siteHasChat: false, dashboard: false })).toBe(mode);
    }
    expect(openingMode("chat", { pro: true, siteHasChat: false, dashboard: false })).toBe("chat");
  });

  it("opens in Chat when Chat was chosen, Pro or not", () => {
    expect(openingMode("chat", { pro: false, siteHasChat: false, dashboard: false })).toBe("chat");
    expect(openingMode("chat", { pro: false, siteHasChat: true, dashboard: false })).toBe("chat");
  });

  it("continues a site's chat only from Auto", () => {
    expect(openingMode("auto", { pro: true, siteHasChat: true, dashboard: false })).toBe("chat");
    expect(openingMode("link", { pro: true, siteHasChat: true, dashboard: false })).toBe("link");
    expect(openingMode("search", { pro: true, siteHasChat: true, dashboard: false })).toBe(
      "search",
    );
  });

  it("opens in Chat on a collector's dashboard whatever was chosen, when Pro is on", () => {
    for (const mode of ["auto", "link", "search", "chat"] as const) {
      expect(openingMode(mode, { pro: true, siteHasChat: false, dashboard: true })).toBe("chat");
    }
    expect(openingMode("search", { pro: false, siteHasChat: false, dashboard: true })).toBe(
      "search",
    );
    expect(openingMode("chat", { pro: false, siteHasChat: false, dashboard: true })).toBe("chat");
  });
});
