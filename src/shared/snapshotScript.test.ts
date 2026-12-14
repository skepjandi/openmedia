// @vitest-environment jsdom

import { afterEach, beforeAll, describe, expect, it } from "vitest";
import { evaluate, resetDocument, scriptSource } from "../test-support/injectedScript";

const SOURCE = scriptSource("ai/snapshot.js");

interface SnapNode {
  t: string;
  r?: string;
  l?: string;
  i?: string;
  h?: string;
  d?: [string, string][];
  c?: string[];
  x?: string;
  f?: string[];
  n?: number;
  k?: SnapNode[];
}
interface Snapshot {
  v: number;
  host: string;
  path: string;
  w: number;
  vw: string;
  sl: boolean;
  tr: boolean;
  root: SnapNode;
}

const SHOP = {
  hostname: "shop.example",
  pathname: "/watch",
  origin: "https://shop.example",
  href: "https://shop.example/watch?v=1",
};

function snapshot(scope: Record<string, unknown> = {}): Snapshot {
  return evaluate<Snapshot>(SOURCE, { location: SHOP, ...scope });
}

function nodes(node: SnapNode): SnapNode[] {
  return [node, ...(node.k ?? []).flatMap(nodes)];
}

function tagOf(node: SnapNode): string {
  return node.t.split(">").pop() ?? "";
}

function find(snap: Snapshot, test: (node: SnapNode) => boolean | undefined): SnapNode | undefined {
  return nodes(snap.root).find(test);
}

function textOf(snap: Snapshot): string {
  return JSON.stringify(snap);
}

beforeAll(() => {
  // jsdom has no `isContentEditable`; the engine's own rule is "the attribute, inherited".
  if (!("isContentEditable" in HTMLElement.prototype)) {
    Object.defineProperty(HTMLElement.prototype, "isContentEditable", {
      configurable: true,
      get(this: HTMLElement) {
        const owner = this.closest("[contenteditable]");
        return !!owner && owner.getAttribute("contenteditable") !== "false";
      },
    });
  }
});

afterEach(() => {
  resetDocument();
});

describe("the snapshot script: what the model is allowed to see", () => {
  it("describes structure with roles, labels, stable ids, readable classes and short text", () => {
    resetDocument(`
      <main role="main">
        <nav aria-label="Main" id="site-nav" class="site-menu">
          <a href="/videos?token=abc#frag" data-testid="nav-videos">Videos</a>
        </nav>
        <button class="card-list">Subscribe</button>
      </main>`);
    const snap = snapshot();
    expect(snap).toMatchObject({ v: 1, host: "shop.example", path: "/watch", vw: "desktop" });
    const nav = find(snap, (n) => tagOf(n) === "nav");
    expect(nav).toMatchObject({ l: "Main", i: "site-nav", c: ["site-menu"] });
    const link = find(snap, (n) => n.x === "Videos");
    expect(link).toMatchObject({ h: "/videos", d: [["data-testid", "nav-videos"]] });
    expect(find(snap, (n) => n.x === "Subscribe")?.c).toEqual(["card-list"]);
    expect(find(snap, (n) => n.r === "main")).toBeDefined();
  });

  it("classifies the viewport from the window width", () => {
    resetDocument("<p>x</p>");
    const widths: [number, string][] = [
      [390, "phone"],
      [800, "tablet"],
      [1280, "desktop"],
    ];
    for (const [width, expected] of widths) {
      const snap = snapshot({ window: { innerWidth: width, innerHeight: 800 } });
      expect(snap.vw).toBe(expected);
      expect(snap.w).toBe(width);
    }
  });

  it("reduces every address to a path, a host or a scheme, never a query or fragment", () => {
    resetDocument(`
      <a id="a1" href="/videos?token=SECRET1#frag">Own</a>
      <a id="a2" href="https://other.example/deep/path?session=SECRET2">Out</a>
      <a id="a3" href="mailto:someone@example.test?subject=SECRET3">Mail</a>
      <a id="a4" href="javascript:alert('SECRET4')">Script</a>
      <a id="a5" href="data:text/html,SECRET5">Data</a>
      <a id="a6" href="blob:https://shop.example/SECRET6">Blob</a>`);
    const snap = snapshot();
    const byText = (text: string) => find(snap, (n) => n.x === text);
    expect(byText("Own")?.h).toBe("/videos");
    expect(byText("Out")?.h).toBe("//other.example");
    expect(byText("Mail")?.h).toBe("mailto:");
    for (const unsafe of ["Script", "Data"]) expect(byText(unsafe)?.h).toBeUndefined();
    expect(textOf(snap)).not.toMatch(/SECRET/);
  });

  it("never sends what a form holds: password fields, typed values, options, textarea text", () => {
    resetDocument(`
      <form class="login-form">
        <input type="text" name="login" value="typed-name-sentinel" class="login-field">
        <input type="password" value="hunter2-sentinel" class="secret-field">
        <textarea class="notes-box">draft-sentinel</textarea>
        <select class="plan-select"><option>option-sentinel</option></select>
        <button>Sign in</button>
      </form>`);
    const snap = snapshot();
    const out = textOf(snap);
    for (const leaked of [
      "typed-name-sentinel",
      "hunter2-sentinel",
      "draft-sentinel",
      "option-sentinel",
    ]) {
      expect(out).not.toContain(leaked);
    }
    expect(find(snap, (n) => n.c?.includes("secret-field"))).toBeUndefined();
    expect(find(snap, (n) => tagOf(n) === "input")?.x).toBeUndefined();
    expect(find(snap, (n) => n.x === "Sign in")).toBeDefined();
  });

  it("leaves out the text of editable regions, whether the region or an ancestor is editable", () => {
    resetDocument(`
      <div contenteditable="true" role="textbox" aria-label="Compose" id="composer">
        <a href="/x">inner-draft-sentinel</a>
        <h2>heading-draft-sentinel</h2>
      </div>
      <h2 id="mixed-heading">Title <span contenteditable="true">mixed-draft-sentinel</span></h2>
      <h2 id="plain-heading">Readable heading</h2>`);
    const snap = snapshot();
    expect(textOf(snap)).not.toContain("draft-sentinel");
    expect(find(snap, (n) => n.i === "composer")?.x).toBeUndefined();
    expect(find(snap, (n) => n.x === "Readable heading")).toBeDefined();
    expect(find(snap, (n) => n.i === "mixed-heading")?.x).toBe("Title");
  });

  it("drops text longer than a label, so article and chat bodies never leave the page", () => {
    const body = "A long private-looking paragraph that is clearly page content and not a label.";
    resetDocument(`<a href="/a">${body}</a><button>Short label</button>`);
    const snap = snapshot();
    expect(textOf(snap)).not.toContain("private-looking");
    expect(find(snap, (n) => n.x === "Short label")).toBeDefined();
  });

  it("keeps no generated ids, utility classes, hashes or sensitive data values", () => {
    resetDocument(`
      <div id="session-9f8e7d6c5b" class="text-sm css-1x2y3z Feed_item__a1B2c card-list"
           data-testid="feed-card" data-session-id="tok-sentinel" data-user-email="a@b.test"
           data-id="1234567" data-blob="aGVsbG8gd29ybGQ="></div>
      <div id="main-nav-bar"></div>`);
    const snap = snapshot();
    const card = find(snap, (n) => n.d?.some(([name]) => name === "data-testid"));
    expect(card?.i).toBeUndefined();
    expect(card?.c).toEqual(["Feed_item*", "card-list"]);
    const values = Object.fromEntries(card?.d ?? []);
    expect(values["data-testid"]).toBe("feed-card");
    for (const name of ["data-session-id", "data-user-email", "data-id", "data-blob"]) {
      expect(values[name] ?? "").toBe("");
    }
    expect(textOf(snap)).not.toContain("tok-sentinel");
    expect(find(snap, (n) => n.i === "main-nav-bar")).toBeDefined();
  });

  it("caps hostile attribute payloads: long labels, long ids, long class names, many data attributes", () => {
    const long = "x".repeat(500);
    const many = Array.from(
      { length: 30 },
      (_, index) => `data-flag-${"abcdefghij"[index % 10]}${index}="v"`,
    ).join(" ");
    resetDocument(`
      <section aria-label="${long}" id="${long}" class="${long} real-name" ${many}></section>`);
    const snap = snapshot();
    const section = find(snap, (n) => tagOf(n) === "section");
    expect(section?.l).toBeUndefined();
    expect(section?.i).toBeUndefined();
    expect(section?.c).toEqual(["real-name"]);
    expect(section?.d?.length ?? 0).toBeLessThanOrEqual(8);
    expect(textOf(snap)).not.toContain(long);
  });
});

describe("the snapshot script: what is not content", () => {
  it("skips scripts, styles, templates, noscript, head parts and everything that is not rendered", () => {
    resetDocument(`
      <script>var secret = "script-sentinel"</script>
      <style>.a{}</style>
      <template><p class="template-card">template-sentinel</p></template>
      <noscript><p class="noscript-card">noscript-sentinel</p></noscript>
      <div style="display:none"><button>hidden-display</button></div>
      <div style="visibility:hidden"><button>hidden-visibility</button></div>
      <div hidden><button>hidden-attribute</button></div>
      <button>Visible</button>`);
    const out = textOf(snapshot());
    for (const skipped of [
      "script-sentinel",
      "template-sentinel",
      "noscript-sentinel",
      "hidden-display",
      "hidden-visibility",
      "hidden-attribute",
    ]) {
      expect(out).not.toContain(skipped);
    }
    expect(out).toContain("Visible");
  });

  it("does not look inside embedded content or media", () => {
    resetDocument(`
      <svg class="icon-svg"><text>svg-sentinel</text><g id="inner-group"></g></svg>
      <iframe class="embed-frame"></iframe>
      <video class="player-box"><source src="https://cdn.example/a.mp4"><track label="track-sentinel"></video>
      <object class="legacy-box"><param name="p" value="object-sentinel"></object>`);
    const snap = snapshot();
    expect(find(snap, (n) => n.i === "inner-group")).toBeUndefined();
    expect(textOf(snap)).not.toMatch(/sentinel|cdn\.example/);
    expect(find(snap, (n) => n.c?.includes("embed-frame"))).toBeDefined();
  });

  it("marks fixed and sticky layers, and large ones as overlays", () => {
    resetDocument(`
      <div id="consent-banner" style="position:fixed"></div>
      <div id="toolbar-strip" style="position:sticky"></div>`);
    const banner = document.getElementById("consent-banner");
    if (!banner) throw new Error("fixture missing");
    banner.getBoundingClientRect = () => ({ width: 1000, height: 700 }) as DOMRect;
    const snap = snapshot({ window: { innerWidth: 1024, innerHeight: 768 } });
    expect(find(snap, (n) => n.i === "consent-banner")?.f).toEqual(["fixed", "overlay"]);
    expect(find(snap, (n) => n.i === "toolbar-strip")?.f).toEqual(["sticky"]);
  });
});

describe("the snapshot script: bounds on a hostile or enormous page", () => {
  it("stops at 600 nodes, says it truncated and counts what it left out", () => {
    const cards = Array.from({ length: 900 }, () => '<div class="feed-card"></div>').join("");
    resetDocument(`<div id="feed-list">${cards}</div>`);
    const snap = snapshot();
    expect(snap.tr).toBe(true);
    expect(nodes(snap.root).length).toBeLessThanOrEqual(600);
    const feed = find(snap, (n) => n.i === "feed-list");
    expect(feed?.n).toBeGreaterThan(0);
    expect((feed?.k?.length ?? 0) + (feed?.n ?? 0)).toBe(900);
  });

  it("stops descending at a fixed depth however deeply a page nests", () => {
    let markup = '<p class="deepest-leaf">end</p>';
    for (let level = 0; level < 40; level++)
      markup = `<div class="level-${"ab"[level % 2]}x">${markup}</div>`;
    resetDocument(markup);
    const snap = snapshot();
    expect(snap.tr).toBe(true);
    let depth = 0;
    for (let cursor: SnapNode | undefined = snap.root; cursor; cursor = cursor.k?.[0]) {
      depth += cursor.t.split(">").length;
    }
    expect(depth).toBeLessThanOrEqual(15);
    expect(textOf(snap)).not.toContain("deepest-leaf");
  });

  it("is a pure read: the page is unchanged and a second run gives the same answer", () => {
    resetDocument('<main id="feed-root"><a href="/a">One</a></main>');
    const before = document.body.innerHTML;
    const first = snapshot();
    expect(document.body.innerHTML).toBe(before);
    expect(snapshot()).toEqual(first);
    document.getElementById("feed-root")?.insertAdjacentHTML("beforeend", '<a href="/b">Two</a>');
    expect(find(snapshot(), (n) => n.x === "Two")).toBeDefined();
  });
});

describe("the snapshot script: the preview stylesheet", () => {
  function setUpPreview(disabled: boolean) {
    resetDocument('<p id="hidden-by-preview" class="target-box">x</p>');
    const style = document.createElement("style");
    style.id = "openmedia-ai-preview";
    style.textContent = ".target-box{display:none}";
    document.head.appendChild(style);
    const sheet = style.sheet;
    if (!sheet) throw new Error("jsdom attached no sheet");
    sheet.disabled = disabled;
    return sheet;
  }

  it("switches the preview off while it reads, so the model sees the page, and back on after", () => {
    const sheet = setUpPreview(false);
    const seen: boolean[] = [];
    snapshot({
      getComputedStyle: (element: Element) => {
        seen.push(sheet.disabled);
        return getComputedStyle(element);
      },
    });
    expect(seen.length).toBeGreaterThan(0);
    expect(seen.every(Boolean)).toBe(true);
    expect(sheet.disabled).toBe(false);
  });

  it("puts the preview back even when the read fails part-way", () => {
    const sheet = setUpPreview(false);
    expect(() =>
      snapshot({
        getComputedStyle: () => {
          throw new Error("page broke styles");
        },
      }),
    ).toThrow("page broke styles");
    expect(sheet.disabled).toBe(false);
  });

  it("leaves a preview the user had already switched off switched off", () => {
    const sheet = setUpPreview(true);
    snapshot();
    expect(sheet.disabled).toBe(true);
  });
});
