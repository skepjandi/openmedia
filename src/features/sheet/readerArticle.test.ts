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
      "https://example.com/story",
    );
    const rendered = document.createElement("div");
    rendered.innerHTML = sanitized;
    expect(rendered.querySelector("script, img")).toBeNull();
    expect(rendered.querySelector("[onclick], [onmouseover], [onfocus], [onerror]")).toBeNull();
    expect(rendered.querySelector("a")).toBeNull();
    expect(rendered.textContent).toContain("Story");
    expect(rendered.textContent).toContain("Read");
  });

  const targetOf = (anchor: string) => {
    const rendered = document.createElement("div");
    rendered.innerHTML = sanitizeArticleHtml(anchor, "https://example.com/news/story?id=1");
    expect(rendered.textContent).toBe("text");
    expect(rendered.querySelector("[href]")).toBeNull();
    return rendered.querySelector("a")?.dataset.href ?? null;
  };

  it.each([
    ["https://other.test/a?b=1#c", "https://other.test/a?b=1#c"],
    ["http://other.test/", "http://other.test/"],
    ["more", "https://example.com/news/more"],
    ["/top", "https://example.com/top"],
    ["//cdn.test/x", "https://cdn.test/x"],
    [" ?id=2 ", "https://example.com/news/story?id=2"],
  ])("keeps a link to %s", (href, target) => {
    expect(targetOf(`<a href="${href}" data-href="javascript:1">text</a>`)).toBe(target);
  });

  it.each([
    "",
    "#note",
    "javascript:alert(1)",
    " JavaScript:alert(1)",
    "java&#10;script:alert(1)",
    "data:text/html,x",
    "blob:https://example.com/1",
    "file:///etc/hosts",
    "intent://x",
    "mailto:a@example.com",
    "https://",
  ])("shows a link to %j as plain text", (href) => {
    expect(targetOf(`<a href="${href}">text</a>`)).toBeNull();
  });

  it("shows a link without an address as plain text", () => {
    expect(targetOf('<a name="x" data-href="https://evil.test/">text</a>')).toBeNull();
  });
});
