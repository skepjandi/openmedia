// @vitest-environment jsdom

import { afterEach, describe, expect, it } from "vitest";
import { evaluate, resetDocument, scriptSource } from "../test-support/injectedScript";

const SOURCE = scriptSource("tech_detect.js");

interface Probes {
  globals: string[];
  selectors: string[];
  expandos: string[];
  props: string[];
}

interface Evidence {
  globals: string[];
  selectors: string[];
  urls: string[];
  generator: string;
  cookies: string[];
  expandos: string[];
  props: string[];
}

const NONE: Probes = { globals: [], selectors: [], expandos: [], props: [] };

/** The script is a template: Rust fills `__PROBES__` with the table of what to look for. */
function detect(probes: Partial<Probes> = {}, scope: Record<string, unknown> = {}): Evidence {
  const source = SOURCE.replace("__PROBES__", JSON.stringify({ ...NONE, ...probes }));
  return evaluate<Evidence>(source, scope);
}

const planted: string[] = [];

function plant(name: string, descriptor: PropertyDescriptor) {
  Object.defineProperty(window, name, { configurable: true, ...descriptor });
  planted.push(name);
}

afterEach(() => {
  for (const name of planted.splice(0)) Reflect.deleteProperty(window, name);
  for (const cookie of document.cookie.split(";")) {
    document.cookie = `${cookie.split("=")[0]?.trim()}=; expires=Thu, 01 Jan 1970 00:00:00 GMT`;
  }
  resetDocument();
});

describe("technology detection script: probes", () => {
  it("reports only the globals that exist, including dotted paths", () => {
    plant("__probeLib", { value: { version: "1" } });
    plant("__probeNested", { value: { inner: { deep: 1 } } });
    const found = detect({
      globals: [
        "__probeLib",
        "__probeNested.inner.deep",
        "__probeNested.inner.gone",
        "__probeMissing",
      ],
    });
    expect(found.globals).toEqual(["__probeLib", "__probeNested.inner.deep"]);
  });

  it("treats a global that throws when read as absent and carries on", () => {
    plant("__probeHostile", {
      get() {
        throw new Error("page trap");
      },
    });
    plant("__probeFine", { value: 1 });
    expect(detect({ globals: ["__probeHostile", "__probeFine"] }).globals).toEqual(["__probeFine"]);
  });

  it("reports the selectors that match, and ignores one the browser cannot parse", () => {
    resetDocument('<div id="__next"></div><div class="wp-block"></div>');
    const found = detect({ selectors: ["#__next", ".missing", "!!bad(", ".wp-block"] });
    expect(found.selectors).toEqual(["#__next", ".wp-block"]);
  });

  it("finds a framework's marker on the element it renders into, near the top of the page only", () => {
    resetDocument(
      '<div id="root"></div><main><section><div id="deep"><i id="deeper"></i></div></section></main>',
    );
    Object.assign(document.getElementById("root") as Element, { __reactContainer$x1: {} });
    Object.assign(document.getElementById("deeper") as Element, { __vue_app__: {} });
    const found = detect({ expandos: ["__reactContainer$", "__vue_app__", "__svelte_meta"] });
    expect(found.expandos).toEqual(["__reactContainer$"]);
  });

  it("reports custom properties the page's stylesheet defines on the root", () => {
    document.documentElement.style.setProperty("--bs-blue", "#0d6efd");
    const found = detect({ props: ["--bs-blue", "--not-defined"] });
    expect(found.props).toEqual(["--bs-blue"]);
  });
});

describe("technology detection script: evidence from the page", () => {
  it("lists script and stylesheet addresses, leaving out inline data", () => {
    resetDocument(`
      <script src="https://cdn.example/lib.js"></script>
      <script src="data:text/javascript,alert(1)"></script>
      <script src="blob:https://shop.example/abc"></script>
      <link rel="stylesheet" href="https://fonts.example/css">`);
    const found = detect({}, { performance: { getEntriesByType: () => [] } });
    expect(found.urls).toEqual(["https://cdn.example/lib.js", "https://fonts.example/css"]);
  });

  it("adds what the page loaded by itself and caps address length and count", () => {
    const entries = Array.from({ length: 800 }, (_, index) => ({
      name: `https://x.example/${index}`,
    }));
    entries.unshift({ name: `https://x.example/${"a".repeat(600)}` });
    const found = detect({}, { performance: { getEntriesByType: () => entries } });
    expect(found.urls).toHaveLength(500);
    expect(found.urls[0]?.length).toBe(300);
  });

  it("still answers when the performance timeline is not available", () => {
    resetDocument('<script src="https://cdn.example/lib.js"></script>');
    const found = detect(
      {},
      {
        performance: {
          getEntriesByType: () => {
            throw new Error("no timeline");
          },
        },
      },
    );
    expect(found.urls).toEqual(["https://cdn.example/lib.js"]);
  });

  it("reads the generator tag whatever its case, trimmed to 200 characters", () => {
    resetDocument(`<meta NAME="Generator" content="${"G".repeat(300)}">`);
    expect(detect().generator).toBe("G".repeat(200));
    resetDocument("<p>no tag</p>");
    expect(detect().generator).toBe("");
  });

  it("reports cookie names and never their values", () => {
    document.cookie = "visitor=value-sentinel; path=/";
    document.cookie = "_ga=another-sentinel; path=/";
    const found = detect();
    expect(found.cookies.sort()).toEqual(["_ga", "visitor"]);
    expect(JSON.stringify(found)).not.toContain("sentinel");
  });

  it("answers an empty list where cookies cannot be read", () => {
    const blocked = {
      get cookie(): string {
        throw new DOMException("Blocked", "SecurityError");
      },
      querySelector: document.querySelector.bind(document),
      querySelectorAll: document.querySelectorAll.bind(document),
      documentElement: document.documentElement,
      body: document.body,
      getElementById: document.getElementById.bind(document),
    };
    expect(detect({}, { document: blocked }).cookies).toEqual([]);
  });

  it("carries no page text, form values or markup, only names and addresses", () => {
    resetDocument(`
      <main id="root"><h1>Private headline sentinel</h1>
      <input value="typed-sentinel"><a href="/inbox?id=link-sentinel">Mail</a></main>`);
    expect(JSON.stringify(detect({ selectors: ["#root"] }))).not.toContain("sentinel");
  });
});
