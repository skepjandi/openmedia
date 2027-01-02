// @vitest-environment jsdom

import { readFileSync } from "node:fs";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const SOURCE = readFileSync("src-tauri/src/picker.js", "utf8");
const KEY = Symbol.for("openmedia.picker");

interface Reading {
  status: string;
  selector: string | null;
  tag: string;
  text: string;
  canWiden: boolean;
  canNarrow: boolean;
  account: unknown;
}
interface Slot {
  read: () => Reading;
  widen: () => void;
  narrow: () => void;
  preview: (on: boolean) => void;
  stop: () => void;
}

const slot = () => (window as unknown as Record<symbol, Slot | undefined>)[KEY];
const reading = () => slot()?.read();
const layer = () => document.querySelector<HTMLElement>("[data-openmedia-picker]");

function start() {
  window.eval(SOURCE);
}

/** What a hit test at the tap would find, topmost first: the layer is always in front. */
function hitTest(...elements: Element[]) {
  Object.defineProperty(document, "elementsFromPoint", {
    configurable: true,
    value: () => [layer(), ...elements, document.body, document.documentElement],
  });
}

function tap(x = 5, y = 5) {
  const target = layer();
  if (!target) throw new Error("no layer");
  const events = ["pointerdown", "mousedown", "pointerup", "mouseup", "click"].map((type) => {
    const event = new window.MouseEvent(type, {
      bubbles: true,
      cancelable: true,
      clientX: x,
      clientY: y,
    });
    target.dispatchEvent(event);
    return event;
  });
  return events;
}

function page(html: string) {
  document.body.innerHTML = html;
  return (selector: string) => document.querySelector(selector) as HTMLElement;
}

/** Handlers the site itself could have on the page; none may hear a pick. */
function spyOnPage(element: Element) {
  const heard = vi.fn();
  for (const type of ["click", "mousedown", "pointerdown", "mouseup", "pointerup", "submit"]) {
    document.addEventListener(type, heard, true);
    document.body.addEventListener(type, heard);
    element.addEventListener(type, heard);
  }
  return heard;
}

beforeEach(() => {
  document.body.innerHTML = "";
  window.history.replaceState(null, "", "/start");
});

afterEach(() => {
  slot()?.stop();
  Reflect.deleteProperty(window, KEY);
  document.body.innerHTML = "";
});

describe("the element picker script", () => {
  it("does nothing to the page until it runs, then adds only its own layer", () => {
    page(`<button id="buy">Buy</button>`);
    const before = document.body.innerHTML;
    expect(slot()).toBeUndefined();
    start();
    expect(reading()?.status).toBe("waiting");
    expect(document.querySelectorAll("[data-openmedia-picker]")).toHaveLength(1);
    slot()?.stop();
    expect(document.body.innerHTML).toBe(before);
  });

  it("keeps a tap from reaching the page: nothing is clicked, submitted or followed", () => {
    const $ = page(
      `<form id="f"><a id="go" href="/elsewhere" data-testid="go-link">Go</a>` +
        `<button type="submit">Pay</button></form>`,
    );
    const heard = spyOnPage($("#go"));
    const submitted = vi.fn((event: Event) => event.preventDefault());
    $("#f").addEventListener("submit", submitted);
    start();
    hitTest($("#go"), $("#f"));
    const events = tap();
    expect(heard).not.toHaveBeenCalled();
    expect(submitted).not.toHaveBeenCalled();
    expect(events.find((event) => event.type === "click")?.defaultPrevented).toBe(true);
    expect(window.location.pathname).toBe("/start");
    expect(reading()).toMatchObject({ status: "selected", tag: "a", text: "Go" });
  });

  it("selects from stable parts: an id, then a data or aria attribute, never a rotating class", () => {
    const $ = page(
      `<div id="newsletter" class="css-1a2b3c">Sign up</div>` +
        `<div class="sc-AxjAm x9f8Kd2lq" aria-label="Cookie notice" data-react-id="1234">Cookies</div>` +
        `<p class="css-9zz8y7 sc-bdnylx">Only rotating classes</p>`,
    );
    start();
    hitTest($("#newsletter"));
    tap();
    expect(reading()?.selector).toBe("#newsletter");
    hitTest($("[aria-label]"));
    tap();
    expect(reading()?.selector).toBe('div[aria-label="Cookie notice"]');
    hitTest($("p"));
    tap();
    expect(reading()).toMatchObject({ status: "selected", selector: null });
  });

  it("uses a readable class when it is the only handle, and anchors to a parent to be unique", () => {
    const $ = page(
      `<div id="a"><span class="promo-tag">one</span></div>` +
        `<div id="b"><span class="promo-tag">two</span></div>` +
        `<aside class="sidebar-ad">ad</aside>`,
    );
    start();
    hitTest($("#a span"));
    tap();
    expect(reading()?.selector).toBe("#a > span.promo-tag");
    hitTest($("aside"));
    tap();
    expect(reading()?.selector).toBe("aside.sidebar-ad");
  });

  it("never offers a selector the recipe validator would refuse", () => {
    const $ = page(
      `<a href="/x?a=1;b=2" title='say "hi"' aria-label="{evil}" data-note="a\\b" class="a{b}">t</a>` +
        `<a href="/reels/" id="reels">Reels</a>`,
    );
    start();
    hitTest($("a"));
    tap();
    expect(reading()).toMatchObject({ status: "selected", selector: null });
    hitTest($("#reels"));
    tap();
    expect(reading()?.selector).toBe("#reels");
  });

  it("widens to the parent and narrows back, and never past the page's own body", () => {
    const $ = page(
      `<section id="feed"><article class="post-card"><h3 class="post-title">Hello</h3></article></section>`,
    );
    start();
    hitTest($("h3"));
    tap();
    expect(reading()).toMatchObject({
      selector: "h3.post-title",
      canNarrow: false,
      canWiden: true,
    });
    slot()?.widen();
    expect(reading()).toMatchObject({ selector: "article.post-card", canNarrow: true });
    slot()?.widen();
    expect(reading()).toMatchObject({ selector: "#feed", canWiden: false });
    slot()?.widen();
    expect(reading()?.selector).toBe("#feed");
    slot()?.narrow();
    slot()?.narrow();
    expect(reading()).toMatchObject({ selector: "h3.post-title", canNarrow: false });
  });

  it("takes a new tap as a new choice", () => {
    const $ = page(`<p id="one">1</p><p id="two">2</p>`);
    start();
    hitTest($("#one"));
    tap();
    hitTest($("#two"));
    tap();
    expect(reading()).toMatchObject({ selector: "#two", text: "2" });
  });

  it("reads the page's text but never a form field's value", () => {
    const $ = page(`<input id="card" value="4111111111111111"><p id="note">  a  \n b </p>`);
    start();
    hitTest($("#card"));
    tap();
    expect(reading()?.text).toBe("");
    hitTest($("#note"));
    tap();
    expect(reading()?.text).toBe("a b");
  });

  it("offers the account the page's target runtime reads for the tapped item", () => {
    const account = {
      recipe: "video.example.org",
      rule: "accounts",
      key: "/@ann",
      label: "Ann",
      matches: 2,
    };
    const runtime = vi.fn(() => account);
    Object.defineProperty(window, Symbol.for("openmedia.targetRuntime"), {
      configurable: true,
      value: { account: runtime },
    });
    const $ = page(
      `<article><a href="/@ann">Ann</a><p id="body">A video about gardens</p></article>`,
    );
    start();
    hitTest($("#body"));
    tap();
    expect(reading()?.status).toBe("selected");
    expect(runtime).toHaveBeenCalledWith($("#body"));
    expect(reading()).toMatchObject({ account });
    Reflect.deleteProperty(window, Symbol.for("openmedia.targetRuntime"));
  });

  it("offers no account when the page's target runtime is absent or fails", () => {
    Object.defineProperty(window, Symbol.for("openmedia.targetRuntime"), {
      configurable: true,
      value: {
        account: () => {
          throw new Error("hostile page");
        },
      },
    });
    const $ = page(`<p id="body">text</p>`);
    start();
    hitTest($("#body"));
    tap();
    expect(reading()?.status).toBe("selected");
    expect(reading()).toMatchObject({ account: null });
    Reflect.deleteProperty(window, Symbol.for("openmedia.targetRuntime"));
  });

  it("tears down on cancel, leaving the page as it was and later taps alone", () => {
    const $ = page(`<button id="buy">Buy</button>`);
    const before = document.body.innerHTML;
    start();
    hitTest($("#buy"));
    tap();
    slot()?.stop();
    expect(document.body.innerHTML).toBe(before);
    expect(reading()).toMatchObject({ status: "cancelled", selector: null });
    const heard = vi.fn();
    $("#buy").addEventListener("click", heard);
    $("#buy").click();
    expect(heard).toHaveBeenCalledTimes(1);
  });

  it("ends on Escape", () => {
    page(`<p>text</p>`);
    start();
    window.dispatchEvent(new window.KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    expect(layer()).toBeNull();
    expect(reading()?.status).toBe("cancelled");
  });

  it("ends when the page navigates under it, so nothing carries over", () => {
    const $ = page(`<p id="one">1</p>`);
    start();
    hitTest($("#one"));
    tap();
    expect(reading()?.status).toBe("selected");
    window.history.pushState(null, "", "/another");
    expect(reading()).toMatchObject({ status: "cancelled", selector: null });
    expect(layer()).toBeNull();
  });

  it("replaces a layer that is already up instead of stacking another", () => {
    page(`<p>text</p>`);
    start();
    start();
    expect(document.querySelectorAll("[data-openmedia-picker]")).toHaveLength(1);
  });

  it("hides its outline while the hide is previewed", () => {
    const $ = page(`<p id="one">1</p>`);
    start();
    hitTest($("#one"));
    tap();
    const outline = layer()?.firstElementChild as HTMLElement;
    expect(outline.style.display).toBe("");
    slot()?.preview(true);
    expect(outline.style.display).toBe("none");
    slot()?.preview(false);
    expect(outline.style.display).toBe("");
  });

  it("offers Larger for an element with nothing stable only when one around it has", () => {
    const $ = page(`<p>Bare</p><div id="card"><div><span>Nested</span></div></div>`);
    start();
    hitTest($("p"));
    tap();
    expect(reading()).toMatchObject({ selector: null, canWiden: false });
    hitTest($("#card div"));
    tap();
    expect(reading()?.canWiden).toBe(true);
    slot()?.widen();
    expect(reading()?.selector).toBe("#card");
  });
});
