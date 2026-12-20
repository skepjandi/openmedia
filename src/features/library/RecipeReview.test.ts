// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, describe, expect, it } from "vitest";
import { RecipeReview } from "./RecipeReview";
import type { RecipePreview, RulePreview } from "./ipc";

const KINDS: RulePreview["kind"][] = [
  "hide",
  "css",
  "script",
  "redirect",
  "prune",
  "sponsorBlock",
  "dislikeCount",
  "dark",
  "blockList",
  "scrollStop",
];

const preview = (): RecipePreview =>
  ({
    id: "market.test",
    name: "Test",
    version: "1.0.0",
    author: "Me",
    sites: ["example.com"],
    runsCode: false,
    options: [],
    rules: KINDS.map((kind) => ({
      id: kind,
      label: `rule-${kind}`,
      kind,
      selector: "div",
      declarations: {},
      code: kind === "script" ? "1" : null,
    })),
  }) as unknown as RecipePreview;

let host: HTMLDivElement | null = null;

afterEach(() => {
  host?.remove();
  host = null;
});

describe("the recipe review", () => {
  it("renders every rule kind Rust can preview without throwing", async () => {
    Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
    host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);
    await act(async () => root.render(createElement(RecipeReview, { preview: preview() })));
    for (const kind of KINDS) expect(host.textContent).toContain(`rule-${kind}`);
    await act(async () => root.unmount());
  });
});
