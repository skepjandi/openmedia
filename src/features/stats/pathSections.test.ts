import { describe, expect, it } from "vitest";
import {
  matchPathSection,
  normalizePath,
  pathPauseFor,
  safeExit,
  type PathMatch,
  type PathSection,
  type PathSeconds,
  type PathSections,
} from "./pathSections";
import { NO_LIMITS, pageLock } from "./policy";

// The matchers Rust compiles from these globs (`usage_paths.rs` pins the same strings).
const reels: PathSection = {
  glob: "/reels/**",
  allowanceSeconds: 600,
  exit: null,
  matcher: "^/reels(?:/.*)?$",
};
const shorts: PathSection = {
  glob: "/shorts/**",
  allowanceSeconds: 300,
  exit: "/feed",
  matcher: "^/shorts(?:/.*)?$",
};
const sections: PathSections = { "example.com": [reels, shorts] };
const spent: PathSeconds = { "example.com": { "/reels/**": 600, "/shorts/**": 100 } };

const globOf = (address: string, host = "example.com") =>
  matchPathSection(sections, host, address)?.section.glob ?? null;

describe("path section matching", () => {
  it("matches the section and its descendants but never a lookalike", () => {
    for (const path of ["/reels", "/reels/", "/reels/abc", "/reels/a/b/c"]) {
      expect(globOf(`https://example.com${path}`), path).toBe("/reels/**");
    }
    for (const path of ["/reelsome", "/reels2", "/x/reels", "/", "/reel", "/shorts-reels"]) {
      expect(globOf(`https://example.com${path}`), path).toBeNull();
    }
  });

  it("ignores the query and the fragment", () => {
    expect(globOf("https://example.com/reels/abc?next=/feed#top")).toBe("/reels/**");
    expect(globOf("https://example.com/reelsome?next=/reels/abc#/reels/x")).toBeNull();
    expect(globOf("https://example.com/?go=/reels/1")).toBeNull();
  });

  it("sees through encodings of ordinary characters and keeps an encoded slash a character", () => {
    expect(globOf("https://example.com/re%65ls/abc")).toBe("/reels/**");
    expect(globOf("https://example.com/%72eels")).toBe("/reels/**");
    expect(globOf("https://example.com/%52eels/x")).toBe("/reels/**");
    expect(globOf("https://example.com/reels%2Fabc")).toBeNull();
    expect(globOf("https://example.com/%2Freels/abc")).toBeNull();
  });

  it("folds case and repeated slashes, and resolves dot segments", () => {
    expect(globOf("https://example.com/Reels/ABC")).toBe("/reels/**");
    expect(globOf("https://example.com//reels///abc")).toBe("/reels/**");
    expect(globOf("https://example.com/a/../reels/./x")).toBe("/reels/**");
    expect(normalizePath("/A%2fB//C")).toBe("/a%2fb/c");
  });

  it("covers the domains around the site and nothing else", () => {
    expect(globOf("https://m.example.com/reels/1", "m.example.com")).toBe("/reels/**");
    expect(globOf("https://notexample.com/reels/1", "notexample.com")).toBeNull();
  });

  it("never matches an address that is not a web page", () => {
    for (const address of [
      "about:blank",
      "data:text/html,/reels",
      "javascript:/reels",
      "nonsense",
    ]) {
      expect(globOf(address), address).toBeNull();
    }
  });

  it("counts a page toward the first section that selects it", () => {
    const overlapping: PathSections = {
      "example.com": [
        { ...shorts, glob: "/reels/audio/**", matcher: "^/reels/audio(?:/.*)?$" },
        reels,
      ],
    };
    const match = matchPathSection(overlapping, "example.com", "https://example.com/reels/audio/1");
    expect(match?.section.glob).toBe("/reels/audio/**");
  });

  it("does not infer a section for a site that keeps every page at one address", () => {
    expect(pathPauseFor({}, spent, "spa.test", "https://spa.test/")).toBeNull();
    expect(pathPauseFor(sections, spent, "spa.test", "https://spa.test/reels/1")).toBeNull();
  });

  it("ignores a saved matcher that does not compile", () => {
    const broken: PathSections = { "example.com": [{ ...reels, matcher: "(" }] };
    expect(matchPathSection(broken, "example.com", "https://example.com/reels")).toBeNull();
  });
});

describe("pausing a section", () => {
  const pause = (address: string, seconds = spent) =>
    pathPauseFor(sections, seconds, "example.com", address);

  it("pauses only a section whose allowance is used", () => {
    expect(pause("https://example.com/reels/1")?.match.section.glob).toBe("/reels/**");
    expect(pause("https://example.com/shorts/1")).toBeNull();
    expect(pause("https://example.com/feed")).toBeNull();
    expect(
      pause("https://example.com/reels/1", { "example.com": { "/reels/**": 599 } }),
    ).toBeNull();
    expect(pause("https://example.com/reels/1", {})).toBeNull();
  });

  it("follows single-page-app path changes, direct entry and back/forward", () => {
    const history = [
      "https://example.com/reels/1",
      "https://example.com/reels/2",
      "https://example.com/feed",
      "https://example.com/reels/1",
      "https://example.com/shorts/9",
    ];
    expect(history.map((address) => pause(address) !== null)).toEqual([
      true,
      true,
      false,
      true,
      false,
    ]);
  });

  it("is independent of the whole site's limits and of other sections", () => {
    const limits = { ...NO_LIMITS, pathSections: sections };
    const target = { host: "example.com", section: "/reels" };
    expect(pageLock(limits, {}, {}, target)).toBeNull();
    expect(pause("https://example.com/reels/1")).not.toBeNull();
    expect(pause("https://example.com/feed")).toBeNull();
  });
});

describe("leaving a section", () => {
  const match = (section: PathSection): PathMatch => ({ key: "example.com", section });

  it("goes to the site root by default, on the page's own origin", () => {
    expect(safeExit("https://example.com/reels/1?x=1#y", match(reels))).toBe(
      "https://example.com/",
    );
    expect(safeExit("http://example.com:8080/reels/1", match(reels))).toBe(
      "http://example.com:8080/",
    );
  });

  it("goes to the chosen same-site destination", () => {
    expect(safeExit("https://example.com/shorts/1", match(shorts))).toBe(
      "https://example.com/feed",
    );
    const withQuery = { ...shorts, exit: "/feed?tab=1#top" };
    expect(safeExit("https://example.com/shorts/1", match(withQuery))).toBe(
      "https://example.com/feed?tab=1#top",
    );
  });

  it("never leaves the origin, whatever the destination says", () => {
    for (const exit of [
      "//evil.example/",
      "https://evil.example/",
      "/\\evil.example",
      "\\\\evil.example",
      "javascript:alert(1)",
      "evil.example",
    ]) {
      expect(safeExit("https://example.com/reels/1", match({ ...reels, exit })), exit).toBeNull();
    }
  });

  it("gives no exit that lands in the paused section, or from a page that is not a web page", () => {
    expect(
      safeExit("https://example.com/reels/1", match({ ...reels, exit: "/reels/x" })),
    ).toBeNull();
    expect(safeExit("https://example.com/reels/1", match({ ...reels, exit: "/Reels" }))).toBeNull();
    expect(safeExit("about:blank", match(reels))).toBeNull();
    expect(safeExit("nonsense", match(reels))).toBeNull();
    expect(safeExit("https://example.com/reels/1", match({ ...reels, matcher: "(" }))).toBeNull();
  });

  it("reports a pause without an exit when none is safe, so the shell can fail open", () => {
    const unsafe: PathSections = { "example.com": [{ ...reels, exit: "//evil.example/" }] };
    const result = pathPauseFor(unsafe, spent, "example.com", "https://example.com/reels/1");
    expect(result?.exitUrl).toBeNull();
  });
});
