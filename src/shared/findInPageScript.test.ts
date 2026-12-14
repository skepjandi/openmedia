// @vitest-environment jsdom

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { evaluate, resetDocument, scriptSource } from "../test-support/injectedScript";

const SOURCE = scriptSource("find_in_page.js");

interface Answer {
  count: number;
  index: number;
  capped: boolean;
}

type Find = (op: string, argument?: string) => Answer;

function find(op: string, argument?: string): Answer {
  return evaluate<Find>(SOURCE)(op, argument);
}

/** jsdom reports no `display` for inline elements, which the script uses to tell them from blocks. */
function page(markup: string): void {
  resetDocument(`<style>a,b,i,span{display:inline}</style>${markup}`);
}

function selected(): string {
  return window.getSelection()?.toString() ?? "";
}

const scrolled = vi.fn();

beforeEach(() => {
  scrolled.mockReset();
  // jsdom lays nothing out, so visibility is answered from the styles the page really has.
  Object.defineProperty(Element.prototype, "checkVisibility", {
    configurable: true,
    value(this: Element): boolean {
      const style = getComputedStyle(this);
      if (style.display === "none" || style.visibility === "hidden") return false;
      return (
        !this.parentElement ||
        (this.parentElement as Element & { checkVisibility(): boolean }).checkVisibility()
      );
    },
  });
  Element.prototype.scrollIntoView = scrolled;
});

afterEach(() => {
  find("clear");
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  Reflect.deleteProperty(Element.prototype, "scrollIntoView");
  Reflect.deleteProperty(Element.prototype, "checkVisibility");
  resetDocument();
});

describe("find in page: matching", () => {
  it("finds text split across inline elements, ignoring case, and selects it", () => {
    page("<p>Say Hello <b>wor</b>ld to <a href='#x'>the</a> World</p>");
    expect(find("search", "WORLD")).toEqual({ count: 2, index: 1, capped: false });
    expect(selected()).toBe("world");
    expect(scrolled).toHaveBeenCalledWith({ block: "center", inline: "nearest" });
  });

  it("never joins two blocks into one match", () => {
    page("<p>foo</p><p>bar</p><div>baz</div>");
    expect(find("search", "foobar").count).toBe(0);
    expect(find("search", "barbaz").count).toBe(0);
    expect(find("search", "bar").count).toBe(1);
  });

  it("takes the needle literally: no pattern syntax, no markup", () => {
    page("<p>a.b(c and aXb(c and <i>&lt;img src=x&gt;</i></p>");
    expect(find("search", "a.b(c").count).toBe(1);
    expect(find("search", "<img src=x>").count).toBe(1);
    expect(find("search", ".*").count).toBe(0);
  });

  it("does not search what the reader cannot see or never reads", () => {
    page(`
      <p>visible needle</p>
      <p style="display:none">needle in hidden block</p>
      <p style="visibility:hidden">needle in invisible block</p>
      <div style="display:none"><span>needle nested in hidden</span></div>
      <script>var needle = 1</script>
      <style>.needle{}</style>
      <noscript>needle in noscript</noscript>
      <template><p>needle in template</p></template>
      <textarea>needle in textarea</textarea>`);
    expect(find("search", "needle").count).toBe(1);
  });

  it("reports no match as zero and moving on an empty search as zero", () => {
    page("<p>nothing here</p>");
    expect(find("search", "absent")).toEqual({ count: 0, index: 0, capped: false });
    expect(find("next")).toEqual({ count: 0, index: 0, capped: false });
    expect(selected()).toBe("");
  });

  it("stops at 1000 matches and says so", () => {
    page(`<p>${"x ".repeat(1500)}</p>`);
    expect(find("search", "x")).toEqual({ count: 1000, index: 1, capped: true });
  });

  it("searches the page as it is now when the page changed after the last search", () => {
    page("<p id='feed'>item one</p>");
    expect(find("search", "item").count).toBe(1);
    document.getElementById("feed")?.insertAdjacentHTML("afterend", "<p>item two</p>");
    expect(find("search", "item").count).toBe(2);
  });

  it("handles letters whose lowercase form changes the text length", () => {
    page("<p>İstanbul and istanbul</p>");
    expect(() => find("search", "istanbul")).not.toThrow();
  });
});

describe("find in page: moving between matches", () => {
  beforeEach(() => {
    page("<p>one</p><p>two one</p><p>three one</p>");
  });

  it("steps forward and backward through the matches, wrapping, counting from 1", () => {
    expect(find("search", "one").index).toBe(1);
    expect(find("next")).toEqual({ count: 3, index: 2, capped: false });
    expect(find("next").index).toBe(3);
    expect(find("next").index).toBe(1);
    expect(find("previous").index).toBe(3);
    expect(find("previous").index).toBe(2);
  });

  it("moves the selection and the scroll to the match it lands on", () => {
    find("search", "one");
    scrolled.mockClear();
    find("next");
    expect(selected()).toBe("one");
    expect(scrolled).toHaveBeenCalledTimes(1);
    const range = window.getSelection()?.getRangeAt(0);
    expect(range?.startContainer.parentElement?.textContent).toBe("two one");
  });

  it("starts over at the first match on a new search", () => {
    find("search", "one");
    find("next");
    expect(find("search", "one").index).toBe(1);
  });

  it("clears on an empty search", () => {
    find("search", "one");
    expect(find("search", "")).toEqual({ count: 0, index: 0, capped: false });
    expect(selected()).toBe("");
  });
});

describe("find in page: leaving the page as it was", () => {
  it("changes no markup, with or without the highlight API", () => {
    page("<p>a <b>match</b> here</p>");
    const before = document.documentElement.outerHTML;
    find("search", "match");
    find("next");
    expect(document.documentElement.outerHTML).toBe(before);
    find("clear");
    expect(document.documentElement.outerHTML).toBe(before);
  });

  it("clears the selection it made, but never a selection the reader made", () => {
    page("<p id='para'>keep this selection, find that</p>");
    const text = document.getElementById("para")?.firstChild as Text;
    const range = document.createRange();
    range.setStart(text, 0);
    range.setEnd(text, 4);
    window.getSelection()?.addRange(range);
    find("clear");
    expect(selected()).toBe("keep");
    find("search", "absent");
    find("clear");
    expect(selected()).toBe("keep");
    find("search", "find");
    expect(selected()).toBe("find");
    find("clear");
    expect(selected()).toBe("");
  });

  it("survives a page that blocks selection and scrolling", () => {
    page("<p>needle</p>");
    vi.spyOn(window, "getSelection").mockImplementation(() => {
      throw new Error("blocked");
    });
    scrolled.mockImplementation(() => {
      throw new Error("blocked");
    });
    expect(find("search", "needle")).toEqual({ count: 1, index: 1, capped: false });
    expect(() => find("clear")).not.toThrow();
  });
});

describe("find in page: highlights", () => {
  class FakeHighlight {
    ranges: Range[];
    constructor(...ranges: Range[]) {
      this.ranges = ranges;
    }
  }
  let registry: Map<string, FakeHighlight>;

  beforeEach(() => {
    registry = new Map();
    vi.stubGlobal("CSS", { highlights: registry });
    vi.stubGlobal("Highlight", FakeHighlight);
    page("<p>alpha beta alpha</p>");
  });

  it("paints every match and the current one, with one style element for the whole search", () => {
    find("search", "alpha");
    expect(registry.get("openmedia-find")?.ranges).toHaveLength(2);
    expect(registry.get("openmedia-find-active")?.ranges).toHaveLength(1);
    find("next");
    find("search", "beta");
    expect(document.querySelectorAll("style[data-openmedia-find]")).toHaveLength(1);
    expect(registry.get("openmedia-find")?.ranges).toHaveLength(1);
  });

  it("removes the highlights and the style on clear and when the search finds nothing", () => {
    find("search", "alpha");
    find("clear");
    expect(registry.size).toBe(0);
    expect(document.querySelectorAll("style[data-openmedia-find]")).toHaveLength(0);
    find("search", "alpha");
    find("search", "absent");
    expect(registry.size).toBe(0);
  });
});
