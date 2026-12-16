// @vitest-environment jsdom

import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { evaluate, resetDocument, scriptSource } from "../test-support/injectedScript";

const SOURCE = scriptSource("gpc/page.js");
const KEY = "__openmediaGpc";

interface Config {
  mode: "off" | "on";
  sites: Record<string, "off" | "on">;
}

type PageScript = (config: Config) => void;

function frame(host: string, topHost = host) {
  return {
    Navigator: window.Navigator,
    top: { location: { hostname: topHost } },
    location: { hostname: host },
  };
}

function run(config: Partial<Config>, scope: Record<string, unknown>) {
  evaluate<PageScript>(SOURCE, { window: scope })({ mode: "off", sites: {}, ...config });
}

function signal(): unknown {
  return (navigator as unknown as { globalPrivacyControl?: unknown }).globalPrivacyControl;
}

function teardown() {
  (document as unknown as Record<string, (() => void) | undefined>)[KEY]?.();
}

beforeEach(() => {
  resetDocument();
});

afterEach(teardown);

describe("Global Privacy Control page script", () => {
  it("leaves the page without the signal while it is off", () => {
    run({ mode: "off" }, frame("example.com"));
    expect(signal()).toBeUndefined();
    expect("globalPrivacyControl" in navigator).toBe(false);
  });

  it("gives the page the signal as true while it is on", () => {
    run({ mode: "on" }, frame("example.com"));
    expect(signal()).toBe(true);
  });

  it("lets a site's own choice win over the global one, in both directions", () => {
    run({ mode: "on", sites: { "example.com": "off" } }, frame("example.com"));
    expect(signal()).toBeUndefined();
    teardown();
    run({ mode: "off", sites: { "example.com": "on" } }, frame("www.example.com"));
    expect(signal()).toBe(true);
  });

  it("matches a site by its registrable domain and not by a longer lookalike", () => {
    run({ mode: "on", sites: { "example.com": "off" } }, frame("notexample.com"));
    expect(signal()).toBe(true);
  });

  it("makes a frame follow the page it sits on", () => {
    run({ mode: "on", sites: { "news.test": "off" } }, frame("player.example", "news.test"));
    expect(signal()).toBeUndefined();
  });

  it("removes the signal when the script runs again with the choice off", () => {
    run({ mode: "on" }, frame("example.com"));
    expect(signal()).toBe(true);
    run({ mode: "off" }, frame("example.com"));
    expect(signal()).toBeUndefined();
  });

  it("restores a property the page already had when it is taken back", () => {
    Object.defineProperty(Navigator.prototype, "globalPrivacyControl", {
      configurable: true,
      get: () => "native",
    });
    run({ mode: "on" }, frame("example.com"));
    expect(signal()).toBe(true);
    teardown();
    expect(signal()).toBe("native");
    delete (Navigator.prototype as unknown as Record<string, unknown>).globalPrivacyControl;
  });
});
