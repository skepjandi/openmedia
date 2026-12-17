import { readFileSync } from "node:fs";
import { JSDOM } from "jsdom";
import { describe, expect, it } from "vitest";

const runtime = readFileSync(
  new URL("../../src-tauri/src/target_runtime.js", import.meta.url),
  "utf8",
);
const fixture = readFileSync(
  new URL("../../recipes/fixtures/targets/semantic-targets.html", import.meta.url),
  "utf8",
);
const hide = { display: "none" };

type TargetRule = {
  target: Record<string, unknown>;
  declarations: Record<string, string>;
  muteWords?: string[];
  block?: Record<string, unknown>;
  reveal?: "hover" | "press";
};

const accountRule = (blocked: string[], allowed: string[] = []): TargetRule => ({
  target: { css: "article" },
  declarations: hide,
  block: {
    recipe: "video.example.org",
    rule: "accounts",
    key: { css: "a.channel", attr: "href", segments: 1 },
    blocked,
    allowed,
  },
});

function setup(markup: string, rules: TargetRule[]) {
  const dom = new JSDOM(markup, {
    pretendToBeVisual: true,
    runScripts: "outside-only",
    url: "https://example.test/page",
  });
  dom.window.eval(`${runtime}(${JSON.stringify(rules)})`);
  const marked = (selector: string) =>
    Array.from(dom.window.document.querySelectorAll(selector)).filter((element) =>
      Array.from(element.attributes).some((attribute) =>
        attribute.name.startsWith("data-om-target-"),
      ),
    );
  return { dom, marked };
}
function waitForMarker(window: Window & typeof globalThis, selector: string) {
  return new Promise<void>((resolve) => {
    const observer = new window.MutationObserver(() => {
      const element = window.document.querySelector(selector);
      if (
        element &&
        Array.from(element.attributes).some((attribute) =>
          attribute.name.startsWith("data-om-target-"),
        )
      ) {
        observer.disconnect();
        resolve();
      }
    });
    observer.observe(window.document, { attributes: true, childList: true, subtree: true });
  });
}

describe("bounded semantic target runtime", () => {
  it("combines semantic predicates, descendant scope and OR alternatives", () => {
    const rules: TargetRule[] = [
      {
        target: {
          css: "a",
          ariaLabel: { equals: "reels" },
          role: "tab",
          href: { contains: "/reels" },
          text: { equals: "REELS" },
        },
        declarations: hide,
      },
      {
        target: {
          css: "article.card",
          has: { css: "span.kind", text: { equals: "following" } },
        },
        declarations: hide,
      },
      {
        target: {
          css: "button",
          anyOf: [
            { css: "button", text: { equals: "reels" } },
            { css: "button", text: { equals: "following" } },
          ],
        },
        declarations: hide,
      },
      {
        target: { css: "button", text: { contains: "related" }, closest: ".actions" },
        declarations: { opacity: "0" },
      },
    ];
    const { dom, marked } = setup(fixture, rules);
    const document = dom.window.document;

    expect(marked("a").map((element) => element.getAttribute("href"))).toEqual(["/reels"]);
    expect(marked("article")).toHaveLength(1);
    expect(marked("button")).toHaveLength(3);
    expect(
      document
        .querySelector(".actions")
        ?.getAttributeNames()
        .some((name) => name.startsWith("data-om-target-")),
    ).toBe(true);
    expect(
      document
        .querySelector('a[href="/settings"]')
        ?.getAttributeNames()
        .some((name) => name.startsWith("data-om-target-")),
    ).toBe(false);
    dom.window.close();
  });

  it("matches added content and restores all effects when replaced", async () => {
    const { dom, marked } = setup(
      '<!doctype html><body><main><button aria-label="before"></button></main></body>',
      [
        { target: { css: "p", text: { contains: "new topic" } }, declarations: hide },
        { target: { css: "button", ariaLabel: { equals: "after" } }, declarations: hide },
      ],
    );
    const main = dom.window.document.querySelector("main");
    if (!main) throw new Error("fixture must include a main element");
    const added = dom.window.document.createElement("p");
    added.textContent = "A new topic";
    const matchAdded = waitForMarker(dom.window, "p");
    main.append(added);
    await matchAdded;
    const button = dom.window.document.querySelector("button");
    if (!button) throw new Error("fixture must include a button");
    const matchAttribute = waitForMarker(dom.window, "button");
    button.setAttribute("aria-label", "after");
    await matchAttribute;
    expect(marked("button")).toHaveLength(1);
    expect(marked("p")).toHaveLength(1);

    dom.window.eval("window[Symbol.for('openmedia.targetRuntime')].stop()");
    expect(marked("p")).toHaveLength(0);
    expect(marked("button")).toHaveLength(0);
    expect(dom.window.document.querySelector("[data-openmedia-target]")).toBeNull();
    added.textContent = "New topic after disable";
    expect(marked("p")).toHaveLength(0);
    dom.window.close();
  });
  it("matches case-folded Unicode whole-word phrases on dynamic text and after disabling", async () => {
    const rules: TargetRule[] = [
      {
        target: { css: "article", text: { contains: "post" } },
        declarations: hide,
        muteWords: ["café noir", "東京", "cat"],
      },
    ];
    const { dom, marked } = setup(
      "<!doctype html><body><article>Post: cafe\u0301—noir!</article><article>Post: cafe noir</article><article>Post: catapult</article><article>Post: 東京</article></body>",
      rules,
    );
    const matching = () => marked("article").map((element) => element.textContent);
    expect(matching()).toEqual(["Post: café—noir!", "Post: 東京"]);

    const dynamic = dom.window.document.createElement("article");
    dynamic.textContent = "POST: CAT.";
    const added = waitForMarker(dom.window, "article:last-child");
    dom.window.document.body.append(dynamic);
    await added;
    expect(matching()).toContain("POST: CAT.");

    const unmuted = rules.map((rule) => ({ ...rule, muteWords: [] }));
    dom.window.eval(`${runtime}(${JSON.stringify(unmuted)})`);
    const afterDisable = dom.window.document.createElement("article");
    afterDisable.textContent = "Post: no words";
    const restarted = waitForMarker(dom.window, "article:last-child");
    dom.window.document.body.append(afterDisable);
    await restarted;
    expect(matching()).toHaveLength(6);
    dom.window.close();
  });
  it("caps matched candidates per rule", () => {
    const markup = `<!doctype html><body>${"<button>Match</button>".repeat(501)}</body>`;
    const { dom, marked } = setup(markup, [
      { target: { css: "button", text: { equals: "match" } }, declarations: hide },
    ]);
    expect(marked("button")).toHaveLength(500);
    dom.window.close();
  });
});

describe("account blocks", () => {
  const markup = `<!doctype html><body><main>
    <article id="spam-video"><a class="channel" href="/@spam">Spam Ann</a></article>
    <article id="spam-again"><a class="channel" href="/@spam">Spam Ann</a></article>
    <article id="kept"><a class="channel" href="/@ok">Ok Bob</a></article>
    <article id="elsewhere"><a class="channel" href="https://other.test/@spam">Elsewhere</a></article>
    <article id="long"><a class="channel" href="/@${"a".repeat(250)}">Long</a></article>
  </main></body>`;

  const accountAt = (dom: JSDOM, id: string) => {
    const window = dom.window as unknown as Record<string, unknown>;
    window.picked = dom.window.document.getElementById(id)?.querySelector("a");
    return dom.window.eval(
      "window[Symbol.for('openmedia.targetRuntime')].account(window.picked)",
    ) as unknown;
  };

  it("hides only the blocked account's items and keeps allowed ones", () => {
    const { dom, marked } = setup(markup, [accountRule(["/@spam"], ["/@ok"])]);
    expect(marked("article").map((element) => element.id)).toEqual(["spam-video", "spam-again"]);
    dom.window.close();
  });

  it("reads the account an item belongs to, with how many items show it", () => {
    const { dom } = setup(markup, [accountRule(["/@spam"])]);
    expect(accountAt(dom, "spam-video")).toEqual({
      recipe: "video.example.org",
      rule: "accounts",
      key: "/@spam",
      label: "Spam Ann",
      matches: 2,
    });
    dom.window.close();
  });

  it("reads no account for a link it cannot store as a key", () => {
    const { dom } = setup(markup, [accountRule(["/@spam"])]);
    expect(accountAt(dom, "elsewhere")).toBeNull();
    expect(accountAt(dom, "long")).toBeNull();
    dom.window.close();
  });
});

describe("reveal on hover or press", () => {
  const cssFor = (rule: TargetRule) => {
    const dom = new JSDOM("<main><article>x</article></main>", {
      runScripts: "outside-only",
      url: "https://example.test/page",
    });
    dom.window.eval(`${runtime}(${JSON.stringify([rule])})`);
    const text =
      dom.window.document.querySelector("style[data-openmedia-target]")?.textContent ?? "";
    dom.window.close();
    return text.replace(/data-om-target-[a-z0-9]+/g, "TOKEN");
  };

  it("applies the declarations without a reveal", () => {
    expect(cssFor({ target: { css: "article" }, declarations: hide })).toBe(
      '[TOKEN~="0"]{display:none !important;}',
    );
  });

  it("drops the declarations while a press holds the element", () => {
    expect(cssFor({ target: { css: "article" }, declarations: hide, reveal: "press" })).toBe(
      ':is([TOKEN~="0"]):not(:active){display:none !important;}',
    );
  });

  it("drops the declarations on hover, and on press where the device cannot hover", () => {
    expect(cssFor({ target: { css: "article" }, declarations: hide, reveal: "hover" })).toBe(
      '@media (hover: hover){:is([TOKEN~="0"]):not(:hover):not(:focus-within){display:none !important;}}' +
        '@media not all and (hover: hover){:is([TOKEN~="0"]):not(:active){display:none !important;}}',
    );
  });
});
