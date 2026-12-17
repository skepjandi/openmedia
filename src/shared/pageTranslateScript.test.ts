// @vitest-environment jsdom

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { evaluate, resetDocument, scriptSource } from "../test-support/injectedScript";

const SCRIPT = scriptSource("page_translate.js");
const STATE_KEY = Symbol.for("openmedia.pageTranslate");

interface ScanReply {
  url: string;
  units: { text: string; tag: string }[];
}

interface ApplyReply {
  applied: number;
  moved: boolean;
}

/** Runs the shipped script with one request, exactly as Rust evaluates it. */
function run<T>(request: Record<string, unknown>): T {
  return JSON.parse(evaluate<string>(`(${SCRIPT})(${JSON.stringify(request)})`)) as T;
}

function paragraph(index: number): HTMLElement {
  const el = document.querySelectorAll<HTMLElement>("p")[index];
  if (!el) throw new Error(`no paragraph ${index}`);
  return el;
}

beforeEach(() => {
  Reflect.deleteProperty(window, STATE_KEY);
  resetDocument('<main><p>Hello world</p><pre>let x = 1</pre><p translate="no">Brand</p></main>');
  vi.spyOn(Element.prototype, "getClientRects").mockReturnValue([{}] as unknown as DOMRectList);
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("page translate scan", () => {
  it("collects visible prose and leaves code and no-translate blocks alone", () => {
    const scan = run<ScanReply>({ op: "scan", dirtyOnly: false });

    expect(scan.units.map((unit) => unit.text)).toEqual(["Hello world"]);
  });
});

describe("page translate apply and restore", () => {
  it("replaces text in place and restores the exact original", () => {
    run<ScanReply>({ op: "scan", dirtyOnly: false });
    const reply = run<ApplyReply>({
      op: "apply",
      url: window.location.href,
      mode: "replace",
      items: [{ text: "Hello world", translation: "Bonjour" }],
    });

    expect(reply).toEqual({ applied: 1, moved: false });
    expect(paragraph(0).textContent).toBe("Bonjour");
    expect(run<{ restored: number }>({ op: "restore" })).toEqual({ restored: 1 });
    expect(paragraph(0).textContent).toBe("Hello world");
  });

  it("inserts the translation after the original and removes it on restore", () => {
    run<ScanReply>({ op: "scan", dirtyOnly: false });
    run<ApplyReply>({
      op: "apply",
      url: window.location.href,
      mode: "bilingual",
      items: [{ text: "Hello world", translation: "Bonjour" }],
    });

    const mark = paragraph(0).querySelector("span.openmedia-translation");
    expect(mark?.textContent).toBe("Bonjour");
    expect(mark?.previousSibling?.textContent).toBe("Hello world");
    run<{ restored: number }>({ op: "restore" });
    expect(paragraph(0).querySelector("span.openmedia-translation")).toBeNull();
    expect(paragraph(0).textContent).toBe("Hello world");
  });

  it("refuses to write into a page that navigated away", () => {
    run<ScanReply>({ op: "scan", dirtyOnly: false });
    const reply = run<ApplyReply>({
      op: "apply",
      url: "https://other.test/",
      mode: "replace",
      items: [{ text: "Hello world", translation: "Bonjour" }],
    });

    expect(reply).toEqual({ applied: 0, moved: true });
    expect(paragraph(0).textContent).toBe("Hello world");
  });
});

describe("page translate dirty rescan", () => {
  it("returns only text added after the last scan", async () => {
    run<ScanReply>({ op: "scan", dirtyOnly: false });
    run<ApplyReply>({
      op: "apply",
      url: window.location.href,
      mode: "replace",
      items: [{ text: "Hello world", translation: "Bonjour" }],
    });
    expect(run<ScanReply>({ op: "scan", dirtyOnly: true }).units).toEqual([]);

    const added = document.createElement("p");
    added.textContent = "New paragraph";
    document.body.append(added);
    await Promise.resolve();

    const rescan = run<ScanReply>({ op: "scan", dirtyOnly: true });
    expect(rescan.units.map((unit) => unit.text)).toEqual(["New paragraph"]);
  });
});
