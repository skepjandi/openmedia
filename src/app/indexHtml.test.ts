import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const html = readFileSync(fileURLToPath(new URL("../../index.html", import.meta.url)), "utf8");
const splashStyle = (/<style>([\s\S]*?)<\/style>/.exec(html)?.[1] ?? "").replace(
  /\/\*[\s\S]*?\*\//g,
  "",
);

function backgroundSelectors(css: string): string[] {
  const selectors: string[] = [];
  for (const [, prelude, body] of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    if (!/(^|[\s;])background(-color)?\s*:/.test(body ?? "")) continue;
    for (const selector of (prelude ?? "").split(",")) selectors.push(selector.trim());
  }
  return selectors;
}

describe("index.html splash styles", () => {
  const selectors = backgroundSelectors(splashStyle);

  it("reads the splash rules", () => {
    expect(selectors).toContain("html");
    expect(selectors.some((selector) => selector.endsWith("#splash"))).toBe(true);
  });

  // The page is a native view under the shell. The shell stays see-through over it only while
  // `html` and `body` keep the plain element selectors index.css's `transparent` can outrank: a
  // themed `html[data-theme] body` fill wins for good and hides every page behind the shell.
  it("paints html and body only with plain element selectors", () => {
    const outranking = selectors.filter(
      (selector) => !selector.includes("#splash") && !/^(html|body)$/.test(selector),
    );
    expect(outranking).toEqual([]);
  });
});
