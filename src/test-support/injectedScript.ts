import { readFileSync } from "node:fs";

/** The text of a script that ships inside the app, read from `src-tauri/src` (Vitest runs from the repository root). */
export function scriptSource(path: string): string {
  return readFileSync(`src-tauri/src/${path}`, "utf8");
}

/**
 * Evaluates a shipped page script as the expression Rust hands to the webview. `scope` replaces
 * globals of the test document by name (`location`, `navigator`, `window`, ...), so a test can
 * present the origin or the capability it needs without a network or a real page.
 */
export function evaluate<T>(source: string, scope: Record<string, unknown> = {}): T {
  const build = new Function(...Object.keys(scope), `"use strict"; return (${source}\n);`) as (
    ...values: unknown[]
  ) => T;
  return build(...Object.values(scope));
}

/** Resets the shared jsdom document between tests. */
export function resetDocument(markup = ""): void {
  document.head.innerHTML = "";
  document.body.innerHTML = markup;
  document.body.removeAttribute("style");
  document.documentElement.removeAttribute("style");
}
