// @vitest-environment jsdom

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { evaluate, resetDocument, scriptSource } from "../test-support/injectedScript";

const SOURCE = scriptSource("accessibility/page.js");
const KEY = Symbol.for("openmedia.accessibility");
const NO_AUTOPLAY = Symbol.for("openmedia.noAutoplay");

interface Config {
  css: string;
  topCss: string;
  calm: boolean;
  fonts: { data: string; weight: string }[];
  family: string;
}

const OFF: Config = { css: "", topCss: "", calm: false, fonts: [], family: "OpenMedia Reading" };

type PageScript = (config: Config) => void;

function run(config: Partial<Config>, scope: Record<string, unknown> = {}) {
  evaluate<PageScript>(SOURCE, scope)({ ...OFF, ...config });
}

function teardown() {
  const undo = (document as unknown as Record<symbol, (() => void) | undefined>)[KEY];
  undo?.();
}

function injectedStyles() {
  return Array.from(document.querySelectorAll("style[data-openmedia]"));
}

function image(src: string, size = { width: 4, height: 3 }) {
  const element = document.createElement("img");
  element.src = src;
  element.alt = "an animation";
  Object.defineProperty(element, "complete", { value: true });
  Object.defineProperty(element, "naturalWidth", { value: size.width });
  Object.defineProperty(element, "naturalHeight", { value: size.height });
  const holder = document.createElement("div");
  holder.appendChild(element);
  document.body.appendChild(holder);
  return element;
}

const drawImage = vi.fn();

beforeEach(() => {
  drawImage.mockClear();
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation(
    () => ({ drawImage }) as unknown as CanvasRenderingContext2D,
  );
  resetDocument();
});

afterEach(() => {
  teardown();
  vi.restoreAllMocks();
  Reflect.deleteProperty(document, "fonts");
  Reflect.deleteProperty(document, "readyState");
  resetDocument();
});

describe("accessibility page script: styles", () => {
  it("adds the page styles, and the top-frame styles only in the top frame", () => {
    run({ css: "p{color:red}", topCss: "html::after{content:''}" });
    expect(injectedStyles().map((style) => style.textContent)).toEqual([
      "p{color:red}",
      "html::after{content:''}",
    ]);
    teardown();
    run({ css: "p{color:red}", topCss: "html::after{content:''}" }, { window: { top: {} } });
    expect(injectedStyles().map((style) => style.textContent)).toEqual(["p{color:red}"]);
  });

  it("removes what it added when the next run has every option off, and never stacks runs", () => {
    run({ css: "p{color:red}" });
    run({ css: "p{color:blue}" });
    expect(injectedStyles().map((style) => style.textContent)).toEqual(["p{color:blue}"]);
    run({});
    expect(injectedStyles()).toHaveLength(0);
    expect((document as unknown as Record<symbol, unknown>)[KEY]).toBeUndefined();
  });

  it("does not touch the page's own styles or markup", () => {
    resetDocument('<style id="site-style">p{margin:0}</style><p>Text</p>');
    const before = document.body.innerHTML;
    run({ css: "p{color:red}", calm: true });
    teardown();
    expect(document.body.innerHTML).toBe(before);
  });

  it("swallows a malformed config instead of throwing into the page", () => {
    expect(() => evaluate<PageScript>(SOURCE)({ css: "x" } as unknown as Config)).not.toThrow();
  });
});

describe("accessibility page script: autoplay guard", () => {
  function playing(scope: Record<string, unknown>) {
    run({ calm: true }, scope);
    const video = document.createElement("video");
    const pause = vi.fn();
    video.pause = pause;
    document.body.appendChild(video);
    return { video, pause, play: () => video.dispatchEvent(new Event("play")) };
  }

  it("pauses a video that starts without the reader's own tap or key press", () => {
    const { pause, play } = playing({ navigator: { userActivation: { isActive: false } } });
    play();
    expect(pause).toHaveBeenCalledTimes(1);
  });

  it("lets the reader's own play through", () => {
    const { pause, play } = playing({ navigator: { userActivation: { isActive: true } } });
    play();
    expect(pause).not.toHaveBeenCalled();
  });

  it("does nothing where the browser cannot tell user activation, rather than blocking all video", () => {
    const { pause, play } = playing({ navigator: {} });
    play();
    expect(pause).not.toHaveBeenCalled();
  });

  it("gives up on a page that restarts the video in a loop, so the page cannot spin the script", () => {
    const { pause, play } = playing({ navigator: { userActivation: { isActive: false } } });
    for (let round = 0; round < 50; round++) play();
    expect(pause).toHaveBeenCalledTimes(20);
  });

  it("ignores play events of anything that is not a video", () => {
    run({ calm: true }, { navigator: { userActivation: { isActive: false } } });
    const audio = document.createElement("audio");
    const pause = vi.fn();
    audio.pause = pause;
    document.body.appendChild(audio);
    audio.dispatchEvent(new Event("play"));
    expect(pause).not.toHaveBeenCalled();
  });

  it("stops guarding, and clears its marker, on teardown", () => {
    const { pause, play } = playing({ navigator: { userActivation: { isActive: false } } });
    expect((document as unknown as Record<symbol, unknown>)[NO_AUTOPLAY]).toBe(true);
    teardown();
    play();
    expect(pause).not.toHaveBeenCalled();
    expect((document as unknown as Record<symbol, unknown>)[NO_AUTOPLAY]).toBeUndefined();
  });
});

describe("accessibility page script: animated image stills", () => {
  it("replaces a GIF by a canvas of its first frame and keeps the image, hidden, in the page", () => {
    const gif = image("https://cdn.example/loop.gif?size=2");
    run({ calm: true });
    const still = gif.nextElementSibling;
    expect(still?.localName).toBe("canvas");
    expect(still?.getAttribute("role")).toBe("img");
    expect(still?.getAttribute("aria-label")).toBe("an animation");
    expect((still as HTMLCanvasElement).width).toBe(4);
    expect(drawImage).toHaveBeenCalledWith(gif, 0, 0);
    expect(gif.isConnected).toBe(true);
    expect(gif.style.getPropertyValue("display")).toBe("none");
    expect(gif.style.getPropertyPriority("display")).toBe("important");
  });

  it("recognises a GIF by address, including a data address, and leaves other images alone", () => {
    const data = image("data:image/gif;base64,R0lGODlhAQABAAAAACw=");
    const png = image("https://cdn.example/photo.png");
    const fakeGif = image("https://cdn.example/gif/photo.png");
    run({ calm: true });
    expect(data.nextElementSibling?.localName).toBe("canvas");
    expect(png.nextElementSibling).toBeNull();
    expect(fakeGif.nextElementSibling).toBeNull();
  });

  it("freezes an image that finishes loading after the script ran, once", () => {
    run({ calm: true });
    const late = image("https://cdn.example/late.gif");
    late.dispatchEvent(new Event("load"));
    late.dispatchEvent(new Event("load"));
    expect(document.querySelectorAll("canvas[data-openmedia-still]")).toHaveLength(1);
  });

  it("leaves an image it cannot draw exactly as the page made it", () => {
    vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation(() => {
      throw new Error("tainted canvas");
    });
    const gif = image("https://cdn.example/loop.gif");
    run({ calm: true });
    expect(gif.nextElementSibling).toBeNull();
    expect(gif.style.getPropertyValue("display")).toBe("");
  });

  it("skips an image that has not loaded or has no size", () => {
    const unloaded = image("https://cdn.example/a.gif", { width: 0, height: 0 });
    run({ calm: true });
    expect(unloaded.nextElementSibling).toBeNull();
  });

  it("puts every GIF back on teardown", () => {
    const gif = image("https://cdn.example/loop.gif");
    run({ calm: true });
    teardown();
    expect(document.querySelectorAll("canvas")).toHaveLength(0);
    expect(gif.hasAttribute("data-openmedia-still")).toBe(false);
    expect(gif.style.getPropertyValue("display")).toBe("");
  });
});

describe("accessibility page script: SVG and marquee", () => {
  it("pauses SVG animation and stops marquees once the document is ready", () => {
    resetDocument('<svg id="spinner"></svg><marquee id="ticker"></marquee>');
    const pauseAnimations = vi.fn();
    const stop = vi.fn();
    Object.assign(document.getElementById("spinner") as Element, { pauseAnimations });
    Object.assign(document.getElementById("ticker") as Element, { stop });
    run({ calm: true });
    expect(pauseAnimations).toHaveBeenCalledTimes(1);
    expect(stop).toHaveBeenCalledTimes(1);
  });

  it("waits for DOMContentLoaded while the document is still loading", () => {
    Object.defineProperty(document, "readyState", { configurable: true, get: () => "loading" });
    resetDocument('<svg id="spinner"></svg>');
    const pauseAnimations = vi.fn();
    Object.assign(document.getElementById("spinner") as Element, { pauseAnimations });
    run({ calm: true });
    expect(pauseAnimations).not.toHaveBeenCalled();
    document.dispatchEvent(new Event("DOMContentLoaded"));
    expect(pauseAnimations).toHaveBeenCalledTimes(1);
  });

  it("copes with elements that lack the methods", () => {
    resetDocument("<svg></svg><marquee></marquee>");
    expect(() => run({ calm: true })).not.toThrow();
  });
});

describe("accessibility page script: reading fonts", () => {
  class FakeFace {
    constructor(
      public family: string,
      public data: ArrayBuffer,
      public descriptors: { weight: string },
    ) {}
  }

  it("registers each face under the reading family and removes it on teardown", () => {
    const fonts = { add: vi.fn(), delete: vi.fn() };
    Object.defineProperty(document, "fonts", { configurable: true, value: fonts });
    run(
      {
        fonts: [
          { data: "AAEC", weight: "400" },
          { data: "AwQF", weight: "700" },
        ],
      },
      { FontFace: FakeFace },
    );
    expect(fonts.add).toHaveBeenCalledTimes(2);
    const face = fonts.add.mock.calls[1]?.[0] as FakeFace;
    expect(face.family).toBe("OpenMedia Reading");
    expect(face.descriptors.weight).toBe("700");
    expect(Array.from(new Uint8Array(face.data))).toEqual([3, 4, 5]);
    teardown();
    expect(fonts.delete).toHaveBeenCalledTimes(2);
  });

  it("skips a face that cannot be decoded and still installs the rest of the page changes", () => {
    const fonts = { add: vi.fn(), delete: vi.fn() };
    Object.defineProperty(document, "fonts", { configurable: true, value: fonts });
    run(
      {
        css: "p{font-family:x}",
        fonts: [
          { data: "!!!not base64!!!", weight: "400" },
          { data: "AAEC", weight: "700" },
        ],
      },
      { FontFace: FakeFace },
    );
    expect(fonts.add).toHaveBeenCalledTimes(1);
    expect(injectedStyles()).toHaveLength(1);
  });
});
