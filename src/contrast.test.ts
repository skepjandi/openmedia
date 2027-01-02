import { readdirSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

type Rgb = [number, number, number];

const css = readFileSync("src/index.css", "utf8");

/** The hex colors a rule of `index.css` sets, by token. */
function tokens(selector: string): Record<string, string> {
  const start = css.indexOf(`${selector} {`);
  const body = css.slice(start, css.indexOf("\n}", start));
  return Object.fromEntries(
    [...body.matchAll(/--((?:text-)?color-[\w-]+): (#[0-9a-f]{6});/g)].map(([, name, hex]) => [
      name,
      hex,
    ]),
  );
}

const dark = tokens("@theme");
const themes = { dark, light: { ...dark, ...tokens(':root[data-theme="light"]') } };

const rgb = (hex: string) =>
  [1, 3, 5].map((at) => Number.parseInt(hex.slice(at, at + 2), 16) / 255) as Rgb;
const over = (front: Rgb, alpha: number, back: Rgb) =>
  front.map((part, at) => part * alpha + back[at] * (1 - alpha)) as Rgb;
function luminance(color: Rgb): number {
  const [r, g, b] = color.map((part) =>
    part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4,
  );
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
function contrast(text: Rgb, back: Rgb): number {
  const [low, high] = [luminance(text), luminance(back)].sort((a, b) => a - b);
  return (high + 0.05) / (low + 0.05);
}

/** The faintest `text-paper/NN` any component uses. */
const faintest = Math.min(
  ...readdirSync("src", { recursive: true, encoding: "utf8" })
    .filter((file) => file.endsWith(".tsx") && !file.includes(".test."))
    .flatMap((file) =>
      [...readFileSync(`src/${file}`, "utf8").matchAll(/text-paper\/(\d+)/g)].map(([, alpha]) =>
        Number(alpha),
      ),
    ),
);

describe.each(Object.entries(themes))("text in the %s theme", (_name, theme) => {
  const page = rgb(theme["color-ink"]);
  const paper = rgb(theme["color-paper"]);
  const card = over(paper, 0.05, page);
  const surface = rgb(theme["color-surface"]);

  it("reads at WCAG AA in its faintest shade", () => {
    for (const back of [page, card, surface])
      expect(contrast(over(paper, faintest / 100, back), back)).toBeGreaterThanOrEqual(4.5);
  });

  it.each(["accent", "warn", "danger", "good"])("reads at WCAG AA in the %s color", (name) => {
    const fill = rgb(theme[`color-${name}`]);
    const text = rgb(theme[`text-color-${name}`] ?? theme[`color-${name}`]);
    // Chips and quiet buttons put the color on a 15% tint of itself.
    const tints = [page, card].map((back) => over(fill, 0.15, back));
    for (const back of [page, card, surface, ...tints])
      expect(contrast(text, back)).toBeGreaterThanOrEqual(4.5);
  });
});
