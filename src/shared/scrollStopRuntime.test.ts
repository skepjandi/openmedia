import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import { describe, expect, it } from "vitest";

const source = readFileSync(new URL("../../src-tauri/src/scroll_stop.js", import.meta.url), "utf8");

class Element {
  children: Element[] = [];
  attributes = new Map<string, string>();
  listeners = new Map<string, (() => void)[]>();
  parent: Element | null = null;
  shadowRoot: Element | null = null;
  hidden = false;
  value = "";
  textContent = "";
  type = "";
  min = "";
  max = "";
  step = "";

  constructor(readonly selector = "") {}

  append(...children: Element[]): void {
    for (const child of children) this.appendChild(child);
  }

  appendChild(child: Element): void {
    child.parent = this;
    this.children.push(child);
  }

  attachShadow(): Element {
    this.shadowRoot = new Element("#shadow");
    return this.shadowRoot;
  }

  addEventListener(type: string, listener: () => void): void {
    this.listeners.set(type, [...(this.listeners.get(type) ?? []), listener]);
  }

  fire(type: string): void {
    for (const listener of this.listeners.get(type) ?? []) listener();
  }

  contains(element: Element): boolean {
    return element === this || element.parent === this;
  }

  matches(selector: string): boolean {
    return this.selector === selector;
  }

  querySelectorAll(selector: string): Element[] {
    return selector === "article"
      ? this.children.filter((child) => child.selector === selector)
      : [];
  }

  remove(): void {
    if (this.parent) this.parent.children = this.parent.children.filter((child) => child !== this);
  }

  setAttribute(name: string, value: string): void {
    this.attributes.set(name, value);
  }
}

class Observer {
  static instance: Observer;

  constructor(readonly callback: (entries: { target: Element }[], observer: Observer) => void) {
    Observer.instance = this;
  }

  emit(target: Element): void {
    this.callback([{ target }], this);
  }
}

describe("scroll-stop runtime", () => {
  it("holds the selected load trigger at the cap and releases it on show-more, off, and teardown", () => {
    const root = new Element("html");
    const feed = new Element(".feed");
    const sentinel = new Element(".load-more");
    feed.append(sentinel, new Element("article"), new Element("article"));
    root.appendChild(feed);
    const document = {
      documentElement: root,
      createElement: (tag: string) => new Element(tag),
      createTextNode: (text: string) => Object.assign(new Element("#text"), { textContent: text }),
      querySelector: (selector: string) => (selector === ".feed" ? feed : null),
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
    };
    const history = {
      pushState: () => undefined,
      replaceState: () => undefined,
    };
    const window = {
      IntersectionObserver: Observer,
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
    };
    const runtime = runInNewContext(source, {
      document,
      history,
      location: { protocol: "https:", hostname: "example.test", pathname: "/feed" },
      MutationObserver: class {
        observe(): void {}
        disconnect(): void {}
      },
      window,
    }) as (rules: unknown[]) => { set: (rules: unknown[]) => void };
    const rules = [
      {
        id: "cap",
        container: ".feed",
        items: "article",
        sentinel: ".load-more",
        limit: 2,
        matchers: [{ scheme: "https", host: "^example\\.test$", path: ".*" }],
      },
    ];
    const state = runtime(rules);
    const observer = new window.IntersectionObserver(() => undefined);
    let released = 0;
    const pageObserver = new window.IntersectionObserver(() => {
      released += 1;
    });

    pageObserver.emit(sentinel);
    expect(released).toBe(0);
    const panel = root.children.find((child) => child.attributes.has("data-openmedia-scroll-stop"));
    const buttons = panel?.shadowRoot?.children.flatMap((child) => child.children) ?? [];
    const showMore = buttons.find((button) => button.textContent === "Show more");
    const turnOff = buttons.find((button) => button.textContent === "Turn off");
    expect(showMore?.hidden).toBe(false);
    showMore?.fire("click");
    expect(released).toBe(1);

    feed.append(new Element("article"), new Element("article"));
    pageObserver.emit(sentinel);
    expect(released).toBe(1);
    turnOff?.fire("click");
    expect(released).toBe(2);

    state.set([]);
    expect(window.IntersectionObserver).toBe(Observer);
    expect(history.pushState).not.toBeUndefined();
    expect(observer).toBeInstanceOf(Observer);
  });
});
