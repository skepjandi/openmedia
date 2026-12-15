// @vitest-environment jsdom

import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { sanitizeArticleHtml } from "./readerArticle";

const EXTRACT = readFileSync("src-tauri/src/reader_mode.js", "utf8");

const ARTICLE_FIXTURES: [string, string][] = ["news", "magazine", "journal"].map((name) => [
  name,
  readFileSync(`src/features/sheet/fixtures/reader/${name}.html`, "utf8"),
]);
const NON_ARTICLE_FIXTURE = readFileSync("src/features/sheet/fixtures/reader/portal.html", "utf8");

function extract(html: string) {
  document.open();
  document.write(html);
  document.close();
  const before = document.documentElement.outerHTML;
  const article = window.eval(EXTRACT);
  expect(document.documentElement.outerHTML).toBe(before);
  return article as { title: string; html: string; text: string } | null;
}

describe("Reader mode extraction", () => {
  it.each(ARTICLE_FIXTURES)("%s article fixture is detected", (_name, fixture) => {
    const article = extract(fixture);
    expect(article).not.toBeNull();
    expect(article?.title).toBeTruthy();
    expect(article?.html).toContain("<p>");
    expect(article?.text.length).toBeGreaterThan(300);
  });
  it("bounds the extracted visible text", () => {
    const fixture = `<article><h1>Story</h1>${"<p>Readable text.</p>".repeat(2500)}</article>`;
    const article = extract(fixture);
    expect(article?.text.length).toBeLessThanOrEqual(30_000);
  });

  it("does not detect a page made of short listing cards", () => {
    expect(extract(NON_ARTICLE_FIXTURE)).toBeNull();
  });

  it("removes executable markup, event handlers, and javascript URLs", () => {
    const sanitized = sanitizeArticleHtml(
      '<h1 onclick="alert(1)">Story</h1><script>alert(1)</script>' +
        '<p onmouseover="alert(2)"><a href="javascript:alert(3)" onfocus="alert(4)">Read</a></p>' +
        '<img src="javascript:alert(5)" onerror="alert(6)">',
    );
    const rendered = document.createElement("div");
    rendered.innerHTML = sanitized;
    expect(rendered.querySelector("script, img")).toBeNull();
    expect(rendered.querySelector("[onclick], [onmouseover], [onfocus], [onerror]")).toBeNull();
    expect(rendered.querySelector("a")?.hasAttribute("href")).toBe(false);
    expect(rendered.textContent).toContain("Story");
    expect(rendered.textContent).toContain("Read");
  });
});
