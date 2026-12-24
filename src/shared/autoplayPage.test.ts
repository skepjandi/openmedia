// @vitest-environment jsdom

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { evaluate, resetDocument, scriptSource } from "../test-support/injectedScript";

const SOURCE = scriptSource("autoplay/page.js");
const KEY = "__openmediaAutoplay";
const ASK = Symbol.for("openmedia.askAutoplay");

interface Config {
  mode: "allow" | "ask";
  sites: Record<string, "allow" | "ask">;
}

type PageScript = (config: Config) => void;

interface Frame {
  top: { location: { hostname: string } };
  location: { hostname: string };
  addEventListener: Window["addEventListener"];
  removeEventListener: Window["removeEventListener"];
}

function frame(host: string, topHost = host): Frame {
  return {
    top: { location: { hostname: topHost } },
    location: { hostname: host },
    addEventListener: (...args: Parameters<Window["addEventListener"]>) =>
      window.addEventListener(...args),
    removeEventListener: (...args: Parameters<Window["removeEventListener"]>) =>
      window.removeEventListener(...args),
  };
}

function run(config: Partial<Config>, scope: Record<string, unknown> = {}) {
  evaluate<PageScript>(SOURCE, scope)({ mode: "allow", sites: {}, ...config });
}

function media(tag: "video" | "audio" = "video"): HTMLMediaElement {
  const element = document.createElement(tag);
  document.body.appendChild(element);
  return element;
}

function started(element: HTMLMediaElement) {
  element.dispatchEvent(new Event("play"));
}

function pressed(type = "pointerdown") {
  document.body.dispatchEvent(new Event(type, { bubbles: true }));
}

function teardown() {
  (document as unknown as Record<string, (() => void) | undefined>)[KEY]?.();
}

let pause: ReturnType<typeof vi.spyOn>;

beforeEach(() => {
  resetDocument();
  pause = vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => {});
});

afterEach(() => {
  teardown();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

describe("autoplay page script", () => {
  it("leaves media alone while the choice is allow", () => {
    run({ mode: "allow" }, { window: frame("example.com") });
    started(media());
    expect(pause).not.toHaveBeenCalled();
    expect((document as unknown as Record<symbol, unknown>)[ASK]).toBeUndefined();
  });

  it("pauses a video that starts without the reader's tap when asking", () => {
    run({ mode: "ask" }, { window: frame("example.com") });
    const video = media();
    started(video);
    expect(pause).toHaveBeenCalledTimes(1);
    expect((document as unknown as Record<symbol, unknown>)[ASK]).toBe(true);
  });

  it("pauses sound that starts without the reader's tap, not only video", () => {
    run({ mode: "ask" }, { window: frame("example.com") });
    started(media("audio"));
    expect(pause).toHaveBeenCalledTimes(1);
  });

  it("hears a player that keeps its video in a shadow root, and leaves it alone afterwards", () => {
    const original = Element.prototype.attachShadow;
    run({ mode: "ask" }, { window: frame("example.com") });
    const host = document.createElement("div");
    document.body.appendChild(host);
    const video = document.createElement("video");
    host.attachShadow({ mode: "closed" }).appendChild(video);
    started(video);
    expect(pause).toHaveBeenCalledTimes(1);
    teardown();
    started(video);
    expect(pause).toHaveBeenCalledTimes(1);
    expect(Element.prototype.attachShadow).toBe(original);
  });

  it("does not touch elements that are not media", () => {
    run({ mode: "ask" }, { window: frame("example.com") });
    const div = document.createElement("div");
    document.body.appendChild(div);
    div.dispatchEvent(new Event("play"));
    expect(pause).not.toHaveBeenCalled();
  });

  it("lets media start within a tap or key press of the reader", () => {
    run({ mode: "ask" }, { window: frame("example.com") });
    pressed();
    started(media());
    expect(pause).not.toHaveBeenCalled();
  });

  it("lets media start within a key press of the reader", () => {
    run({ mode: "ask" }, { window: frame("example.com") });
    pressed("keydown");
    started(media());
    expect(pause).not.toHaveBeenCalled();
  });

  it("pauses media once the tap is older than the gesture window", () => {
    vi.useFakeTimers();
    run({ mode: "ask" }, { window: frame("example.com") });
    pressed();
    vi.setSystemTime(Date.now() + 6000);
    started(media());
    expect(pause).toHaveBeenCalledTimes(1);
  });

  it("reads the browser's own activation when it reports one", () => {
    const activation = { isActive: true };
    run(
      { mode: "ask" },
      { window: frame("example.com"), navigator: { userActivation: activation } },
    );
    started(media());
    expect(pause).not.toHaveBeenCalled();
    activation.isActive = false;
    started(media());
    expect(pause).toHaveBeenCalledTimes(1);
  });

  it("applies a site's own choice over the global one", () => {
    run({ mode: "ask", sites: { "example.com": "allow" } }, { window: frame("shop.example.com") });
    started(media());
    expect(pause).not.toHaveBeenCalled();
  });

  it("asks a site that chose ask while the global choice is allow", () => {
    run(
      { mode: "allow", sites: { "video.example.com": "ask" } },
      { window: frame("video.example.com") },
    );
    started(media());
    expect(pause).toHaveBeenCalledTimes(1);
  });

  it("takes the most specific registrable domain", () => {
    run(
      { mode: "ask", sites: { "example.com": "ask", "news.example.com": "allow" } },
      { window: frame("www.news.example.com") },
    );
    started(media());
    expect(pause).not.toHaveBeenCalled();
  });

  it("gives an iframe the choice of the page it sits in", () => {
    run(
      { mode: "allow", sites: { "news.example": "ask" } },
      { window: frame("player.cdn.test", "news.example") },
    );
    started(media());
    expect(pause).toHaveBeenCalledTimes(1);
  });

  it("removes its listeners and flags when torn down", () => {
    run({ mode: "ask" }, { window: frame("example.com") });
    teardown();
    expect((document as unknown as Record<symbol, unknown>)[ASK]).toBeUndefined();
    started(media());
    expect(pause).not.toHaveBeenCalled();
  });

  it("replaces an earlier run instead of stacking a second guard", () => {
    run({ mode: "ask" }, { window: frame("example.com") });
    run({ mode: "ask" }, { window: frame("example.com") });
    started(media());
    expect(pause).toHaveBeenCalledTimes(1);
  });
});
