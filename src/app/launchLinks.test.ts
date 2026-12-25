// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { linkedWebUrl, rememberLinks, unopenedLinks } from "./launchLinks";

const setAgent = (agent: string) => vi.stubGlobal("navigator", { userAgent: agent });
const wrapped = (url: string) => `openmedia://open?url=${encodeURIComponent(url)}`;

beforeEach(() => sessionStorage.clear());
afterEach(() => vi.unstubAllGlobals());

describe("linkedWebUrl", () => {
  it("unwraps the address Android's activity hands over, query and fragment included", () => {
    setAgent("Mozilla/5.0 (Linux; Android 17)");
    const url = "https://example.com/a?b=1&c=%20d#e+f";
    expect(linkedWebUrl(wrapped(url))).toBe(url);
  });

  it("reads the plus signs Java's encoder writes for spaces", () => {
    setAgent("Mozilla/5.0 (Linux; Android 17)");
    expect(linkedWebUrl("openmedia://open?url=https%3A%2F%2Fexample.com%2F%3Fq%3Da+b")).toBe(
      "https://example.com/?q=a%20b",
    );
  });

  it("refuses anything inside the link that is not a web address", () => {
    setAgent("Mozilla/5.0 (Linux; Android 17)");
    expect(linkedWebUrl(wrapped("javascript:alert(1)"))).toBeNull();
    expect(linkedWebUrl(wrapped("https://user:pass@example.com/"))).toBeNull();
    expect(linkedWebUrl("openmedia://open")).toBeNull();
    expect(linkedWebUrl(`openmedia://elsewhere?url=https%3A%2F%2Fexample.com`)).toBeNull();
  });

  it("takes a wrapped link on Android only, and a plain one anywhere", () => {
    setAgent("Mozilla/5.0 (iPhone; CPU iPhone OS 27_0 like Mac OS X)");
    expect(linkedWebUrl(wrapped("https://example.com/"))).toBeNull();
    expect(linkedWebUrl("https://example.com/")).toBe("https://example.com/");
  });
});

describe("unopenedLinks", () => {
  it("opens the link the app started with once, not again after the shell reloads", () => {
    const start = ["https://example.com/"];
    expect(unopenedLinks(start)).toEqual(start);
    rememberLinks(start);
    expect(unopenedLinks(start)).toEqual([]);
  });

  it("still opens a link that arrived while the shell was reloading", () => {
    rememberLinks(["https://example.com/"]);
    expect(unopenedLinks(["https://example.org/"])).toEqual(["https://example.org/"]);
  });
});
