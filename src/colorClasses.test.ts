import { readdirSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { __unstable__loadDesignSystem as loadDesignSystem } from "tailwindcss";
import ts from "typescript";
import { describe, expect, it } from "vitest";

/** Utilities that take a color, behind any variants. */
const COLOR_UTILITY =
  /^(?:[^\s:;[\]]*(?:\[[^\]]*\])?:)*!?(?:text|bg|border(?:-[trblxyse])?|ring|ring-offset|fill|stroke|outline|decoration|divide|from|via|to|placeholder|caret|accent|shadow)-[^;]+$/;

const tailwind = createRequire(import.meta.url).resolve("tailwindcss/index.css");
const design = await loadDesignSystem(readFileSync("src/index.css", "utf8"), {
  base: "src",
  loadStylesheet: async (id, base) => ({
    path: id,
    base,
    content: id === "tailwindcss" ? readFileSync(tailwind, "utf8") : "",
  }),
});

/** The class names in the string literals of `source` that look like colors but build no CSS. */
function unknownColorClasses(name: string, source: string): string[] {
  const words: string[] = [];
  const visit = (node: ts.Node) => {
    if (ts.isStringLiteralLike(node) || ts.isTemplateLiteralToken(node)) {
      words.push(...node.text.split(/\s+/).filter((word) => COLOR_UTILITY.test(word)));
    }
    ts.forEachChild(node, visit);
  };
  visit(ts.createSourceFile(name, source, ts.ScriptTarget.Latest));
  return design
    .candidatesToCss(words)
    .flatMap((css, index) => (css === null ? [words[index]] : []));
}

describe("color classes", () => {
  it("reports a color the theme does not define", () => {
    const source =
      'const a = <p className={`text-warn bg-paper/10 hover:text-warning ${x ? "border-error/50" : "text-sm"}`} />;';
    expect(unknownColorClasses("bad.tsx", source)).toEqual([
      "hover:text-warning",
      "border-error/50",
    ]);
  });

  it("are all defined by the theme or Tailwind", () => {
    const unknown = readdirSync("src", { recursive: true, encoding: "utf8" })
      .filter((file) => /\.tsx?$/.test(file) && !/\.test\.|\.d\.ts$|^i18n\/locales/.test(file))
      .flatMap((file) =>
        unknownColorClasses(file, readFileSync(`src/${file}`, "utf8")).map(
          (word) => `${file}: ${word}`,
        ),
      );
    expect(unknown).toEqual([]);
  }, 60_000);
});
