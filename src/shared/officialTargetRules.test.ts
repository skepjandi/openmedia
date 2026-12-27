import { readFileSync } from "node:fs";
import { JSDOM } from "jsdom";
import { describe, expect, it } from "vitest";
import { scriptSource } from "../test-support/injectedScript";

interface OfficialRule {
  id: string;
  type: string;
  option?: string;
  target?: { css: string; text?: unknown };
}

const runtime = scriptSource("target_runtime.js");

function rulesOf(site: string): OfficialRule[] {
  const recipe = JSON.parse(readFileSync(`recipes/official/${site}.json`, "utf8")) as {
    rules: OfficialRule[];
  };
  return recipe.rules;
}

function cssOf(site: string, id: string): string {
  const css = rulesOf(site).find((rule) => rule.id === id)?.target?.css;
  if (!css) throw new Error(`${site} has no rule ${id} with a selector`);
  return css;
}

function openFixture(path: string) {
  return new JSDOM(readFileSync(`recipes/fixtures/${path}`, "utf8"), {
    pretendToBeVisual: true,
    runScripts: "outside-only",
    url: "https://example.test/",
  });
}

/** The elements the page runtime hides for the text rules behind one option. */
function hiddenByText(dom: JSDOM, site: string, option: string): Element[] {
  const rules = rulesOf(site)
    .filter((rule) => rule.option === option && rule.type === "hide" && rule.target?.text)
    .map((rule) => ({ target: rule.target, declarations: { display: "none" } }));
  expect(rules.length).toBeGreaterThan(0);
  dom.window.eval(`${runtime}(${JSON.stringify(rules)})`);
  return Array.from(dom.window.document.querySelectorAll("*")).filter((element) =>
    Array.from(element.attributes).some((attribute) => attribute.name.startsWith("data-om-target")),
  );
}

const names = (elements: Element[], attribute: string) =>
  elements.map((element) => element.getAttribute(attribute));

describe("official text rules on captured signed-in pages", () => {
  it.each([
    ["app-prompts", ["open-app"]],
    ["sponsored", ["ad"]],
    ["suggested-sections", ["people"]],
    ["following-only", ["people", "follow"]],
  ])("facebook %s hides whole feed blocks and leaves a friend's post", (option, blocks) => {
    const dom = openFixture("facebook/signed-in-feed.html");
    expect(names(hiddenByText(dom, "facebook", option), "data-unit")).toEqual(blocks);
  });

  it("facebook keeps a post whose text is only the word Follow", () => {
    const dom = openFixture("facebook/signed-in-feed.html");
    const post = dom.window.document.querySelector('[data-unit="post"]');
    post?.insertAdjacentHTML(
      "beforeend",
      '<div data-mcomponent="TextArea" data-type="text"><div><span>Follow</span></div></div>',
    );
    expect(names(hiddenByText(dom, "facebook", "following-only"), "data-unit")).toEqual([
      "people",
      "follow",
    ]);
  });

  it("twitch hides the suggested rows and leaves Live on Twitch", () => {
    const signedIn = openFixture("twitch/signed-in-home.html");
    expect(names(hiddenByText(signedIn, "twitch", "suggested-rows"), "data-row")).toEqual([
      "all",
      "categories",
    ]);
    const signedOut = hiddenByText(openFixture("twitch/home.html"), "twitch", "suggested-rows");
    const headings = signedOut.map((row) => row.querySelector("h2")?.textContent);
    expect(headings).not.toContain("Live on Twitch");
  });

  it("twitter hides the Who to follow heading and leaves the posts", () => {
    const dom = openFixture("twitter/signed-in-profile.html");
    expect(names(hiddenByText(dom, "twitter", "who-to-follow"), "data-unit")).toEqual(["heading"]);
  });

  it("youtube hides the view count of a Home card and nothing else on it", () => {
    const dom = openFixture("youtube/signed-in-home.html");
    const hidden = hiddenByText(dom, "youtube", "video-stats");
    expect(hidden.map((element) => element.textContent)).toEqual(["12K views"]);
  });

  it.each([
    ["open-app", "Open App"],
    ["explore-tab", "Explore"],
  ])("youtube-music %s hides one menu entry", (option, label) => {
    const dom = openFixture("youtube-music/signed-in-home.html");
    const hidden = hiddenByText(dom, "youtube-music", option);
    expect(hidden.map((element) => element.textContent?.trim())).toEqual([label]);
  });
});

describe("official selectors that must tell two things apart", () => {
  it("facebook reaction counts leave the Like button, whose label also ends in reactions", () => {
    const { document } = openFixture("facebook/signed-in-feed.html").window;
    const counts = Array.from(
      document.querySelectorAll(cssOf("facebook", "reaction-count-buttons")),
    );
    expect(counts.length).toBeGreaterThan(0);
    expect(names(counts, "aria-label").filter((label) => label?.includes("like"))).toEqual([]);
  });

  it("instagram post media and profile pictures never pick the same image", () => {
    const { document } = openFixture("instagram/signed-in-feed.html").window;
    const photos = Array.from(document.querySelectorAll(cssOf("instagram", "post-media-hide")));
    const avatars = new Set(document.querySelectorAll(cssOf("instagram", "avatars-hide")));
    expect(photos.length).toBeGreaterThan(0);
    expect(avatars.size).toBeGreaterThan(0);
    expect(photos.filter((photo) => avatars.has(photo))).toEqual([]);
  });
});
