// @vitest-environment jsdom

import { afterEach, describe, expect, it } from "vitest";
import { evaluate, resetDocument, scriptSource } from "../test-support/injectedScript";

const MEASURE = scriptSource("page_audit.js");
const HIGHLIGHT = scriptSource("page_audit_highlight.js");
const MARK_ID = "openmedia-audit-mark";

interface Probe {
  selector: string;
  textChars: number;
  color: string;
  backgrounds: string[];
  backgroundImage: boolean;
  fontSize: number;
  fontWeight: number;
  width: number;
  height: number;
  hidden: boolean;
  clipped: boolean;
  interactive: boolean;
  inline: boolean;
  level: number;
  brokenImage: boolean;
}

interface Measurement {
  scanned: number;
  truncated: boolean;
  visibleTextChars: number;
  media: number;
  probes: Probe[];
}

/** Builds the page, lets the test shape layout and images, then runs the shipped measurement. */
function page(markup: string, setup: () => void = () => undefined): Measurement {
  resetDocument(markup);
  setup();
  return evaluate<Measurement>(MEASURE);
}

function place(selector: string, width: number, height: number): void {
  const el = document.querySelector<HTMLElement>(selector);
  if (!el) throw new Error(`no element for ${selector}`);
  el.getBoundingClientRect = () =>
    ({
      left: 0,
      top: 0,
      right: width,
      bottom: height,
      width,
      height,
      x: 0,
      y: 0,
      toJSON: () => ({}),
    }) as DOMRect;
}

function probeFor(result: Measurement, selector: string): Probe {
  const probe = result.probes.find((p) => p.selector === selector);
  if (!probe) throw new Error(`no probe for ${selector}`);
  return probe;
}

function highlight(selector: string): string {
  return evaluate<(selector: string) => string>(HIGHLIGHT)(selector);
}

Element.prototype.scrollIntoView = () => undefined;

afterEach(() => {
  document.getElementById(MARK_ID)?.remove();
});

describe("page audit measurement", () => {
  it("records size, weight and heading level without copying any text", () => {
    const result = page(
      '<h2 id="title" style="font-size:20px">PRIVATE-HEADING</h2><p id="tiny" style="font-size:9px">tiny words here</p>',
      () => {
        place("#title", 300, 30);
        place("#tiny", 200, 12);
      },
    );

    const heading = probeFor(result, "#title");
    expect(heading.level).toBe(2);
    expect(heading.fontSize).toBe(20);
    expect(heading.width).toBe(300);
    expect(heading.height).toBe(30);

    const tiny = probeFor(result, "#tiny");
    expect(tiny.fontSize).toBe(9);
    expect(tiny.textChars).toBe(13);
    expect(tiny.level).toBe(0);

    const serialised = JSON.stringify(result);
    expect(serialised).not.toContain("PRIVATE-HEADING");
    expect(serialised).not.toContain("tiny words");
  });

  it("finds interactive controls and names them with a stable test attribute", () => {
    const result = page('<button data-testid="submit">Go</button>', () => {
      place('[data-testid="submit"]', 30, 20);
    });

    const button = probeFor(result, '[data-testid="submit"]');
    expect(button.interactive).toBe(true);
    expect(button.width).toBe(30);
    expect(button.height).toBe(20);
  });

  it("flags an image that is marked complete with no natural width as broken", () => {
    const result = page('<img id="logo" src="https://example.test/logo.png">', () => {
      const img = document.querySelector<HTMLImageElement>("#logo");
      if (!img) throw new Error("no image");
      Object.defineProperty(img, "complete", { value: true });
      Object.defineProperty(img, "naturalWidth", { value: 0 });
      place("#logo", 80, 40);
    });

    expect(probeFor(result, "#logo").brokenImage).toBe(true);
  });

  it("reports nothing for an empty page", () => {
    const result = page("");

    expect(result.probes).toEqual([]);
    expect(result.visibleTextChars).toBe(0);
    expect(result.truncated).toBe(false);
  });

  // Laying out 4,100 elements in jsdom takes seconds on a busy machine.
  it("stops at the element cap and says the scan was truncated", () => {
    const result = page("<div></div>".repeat(4100));

    expect(result.truncated).toBe(true);
    expect(result.scanned).toBe(4000);
  }, 30_000);
});

describe("page audit highlight", () => {
  it("clears without a selector", () => {
    page('<p id="target">hello</p>');
    expect(highlight("#target")).toBe("shown");
    expect(highlight("")).toBe("cleared");
    expect(document.getElementById(MARK_ID)).toBeNull();
  });

  it("reports missing when nothing matches or the selector is invalid", () => {
    page('<p id="target">hello</p>');
    expect(highlight("#absent")).toBe("missing");
    expect(highlight("div[")).toBe("missing");
    expect(document.getElementById(MARK_ID)).toBeNull();
  });

  it("draws one non-interactive outline over the target and replaces it on the next call", () => {
    page('<p id="target">hello</p><p id="other">world</p>');

    expect(highlight("#target")).toBe("shown");
    expect(highlight("#other")).toBe("shown");

    const marks = document.querySelectorAll(`#${MARK_ID}`);
    expect(marks.length).toBe(1);
    const mark = marks[0] as HTMLElement;
    expect(mark.getAttribute("aria-hidden")).toBe("true");
    expect(mark.style.cssText).toContain("pointer-events");
  });
});
