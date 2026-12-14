// @vitest-environment jsdom

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { evaluate, resetDocument, scriptSource } from "../test-support/injectedScript";

const SOURCE = scriptSource("page_scroll.js");

type Scroll = (kind: string) => boolean;

const rootScroll = { by: vi.fn(), to: vi.fn() };

function scroll(kind: string, scope: Record<string, unknown> = {}): boolean {
  return evaluate<Scroll>(SOURCE, { window: { innerWidth: 1000, innerHeight: 800 }, ...scope })(
    kind,
  );
}

function panel(id: string, scrollable: boolean) {
  const element = document.getElementById(id) as HTMLElement;
  Object.defineProperty(element, "scrollHeight", { value: scrollable ? 2000 : 100 });
  Object.defineProperty(element, "clientHeight", { value: 500 });
  const by = vi.fn();
  const to = vi.fn();
  element.scrollBy = by;
  element.scrollTo = to;
  return { by, to };
}

beforeEach(() => {
  rootScroll.by.mockReset();
  rootScroll.to.mockReset();
  const root = document.documentElement;
  root.scrollBy = rootScroll.by;
  root.scrollTo = rootScroll.to;
  Object.defineProperty(document, "scrollingElement", { configurable: true, value: root });
  document.elementFromPoint = () => document.body;
});

afterEach(() => {
  Reflect.deleteProperty(document, "scrollingElement");
  Reflect.deleteProperty(document, "elementFromPoint");
  Reflect.deleteProperty(document.documentElement, "scrollBy");
  Reflect.deleteProperty(document.documentElement, "scrollTo");
  resetDocument();
});

describe("page scroll script: the page itself", () => {
  it.each([
    ["down", { left: 0, top: 60 }],
    ["up", { left: 0, top: -60 }],
    ["left", { left: -60, top: 0 }],
    ["right", { left: 60, top: 0 }],
    ["halfDown", { left: 0, top: 400 }],
    ["halfUp", { left: 0, top: -400 }],
    ["pageDown", { left: 0, top: 720 }],
    ["pageUp", { left: 0, top: -720 }],
  ])("%s moves the page by the step the key means", (kind, step) => {
    expect(scroll(kind)).toBe(true);
    expect(rootScroll.by).toHaveBeenCalledWith(step);
    expect(rootScroll.to).not.toHaveBeenCalled();
  });

  it("jumps to the top and to the bottom", () => {
    Object.defineProperty(document.documentElement, "scrollHeight", {
      configurable: true,
      value: 5000,
    });
    scroll("top");
    expect(rootScroll.to).toHaveBeenLastCalledWith({ top: 0 });
    scroll("bottom");
    expect(rootScroll.to).toHaveBeenLastCalledWith({ top: 5000 });
    Reflect.deleteProperty(document.documentElement, "scrollHeight");
  });

  it("ignores a kind it does not know instead of scrolling by accident", () => {
    expect(scroll("sideways")).toBe(true);
    expect(rootScroll.by).not.toHaveBeenCalled();
    expect(rootScroll.to).not.toHaveBeenCalled();
  });
});

describe("page scroll script: pages that scroll inside a panel", () => {
  beforeEach(() => {
    resetDocument(
      '<main id="outer"><div id="panel" style="overflow-y:auto"><p id="inner">x</p></div></main>',
    );
  });

  it("scrolls the scrollable panel under the middle of the screen, by its own height", () => {
    const { by, to } = panel("panel", true);
    document.elementFromPoint = () => document.getElementById("inner");
    scroll("pageDown");
    expect(by).toHaveBeenCalledWith({ left: 0, top: 450 });
    expect(rootScroll.by).not.toHaveBeenCalled();
    scroll("bottom");
    expect(to).toHaveBeenCalledWith({ top: 2000 });
    expect(rootScroll.to).not.toHaveBeenCalled();
  });

  it("falls back to the page when the panel has nothing to scroll", () => {
    const { by } = panel("panel", false);
    document.elementFromPoint = () => document.getElementById("inner");
    scroll("down");
    expect(by).not.toHaveBeenCalled();
    expect(rootScroll.by).toHaveBeenCalledWith({ left: 0, top: 60 });
  });

  it("falls back to the page when nothing is under the middle of the screen", () => {
    document.elementFromPoint = () => null;
    scroll("down");
    expect(rootScroll.by).toHaveBeenCalledWith({ left: 0, top: 60 });
  });

  it("asks about the middle of the window it was given", () => {
    const asked = vi.fn(() => null);
    document.elementFromPoint = asked;
    scroll("down", { window: { innerWidth: 600, innerHeight: 400 } });
    expect(asked).toHaveBeenCalledWith(300, 200);
  });
});
