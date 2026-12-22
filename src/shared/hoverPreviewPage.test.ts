// @vitest-environment jsdom

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { evaluate, resetDocument, scriptSource } from "../test-support/injectedScript";

const SOURCE = scriptSource("hover_preview/page.js");
const KEY = "__openmediaHoverPreview";

type Mode = "off" | "hover" | "key";
type PageScript = (config: { mode: Mode; sites: Record<string, Mode> }) => void;

interface Size {
  width: number;
  height: number;
}

let sizes: Record<string, Size>;
let requested: string[];
let stack: Element[];

function run(mode: Mode, sites: Record<string, Mode> = {}) {
  evaluate<PageScript>(SOURCE, { location: { hostname: "www.example.com" } })({ mode, sites });
}

function teardown() {
  (document as unknown as Record<string, (() => void) | undefined>)[KEY]?.();
}

async function settle() {
  for (let turn = 0; turn < 12; turn += 1) await Promise.resolve();
}

function loadsLike(
  prototype: HTMLImageElement | HTMLVideoElement,
  widthKey: string,
  heightKey: string,
  done: "onload" | "onloadedmetadata",
) {
  Object.defineProperty(prototype, "src", {
    configurable: true,
    get(this: HTMLElement) {
      return this.getAttribute("data-requested") ?? this.getAttribute("src") ?? "";
    },
    set(this: HTMLElement & Record<string, unknown>, value: string) {
      this.setAttribute("data-requested", value);
      requested.push(value);
      queueMicrotask(() => {
        const size = sizes[value];
        const handler = this[size ? done : "onerror"] as (() => void) | null;
        if (size) {
          Object.defineProperty(this, widthKey, { value: size.width, configurable: true });
          Object.defineProperty(this, heightKey, { value: size.height, configurable: true });
        }
        handler?.call(this);
      });
    },
  });
}

function shown(element: Element, size: Size) {
  const box = { ...size, top: 0, left: 0, right: size.width, bottom: size.height, x: 0, y: 0 };
  element.getBoundingClientRect = () => ({ ...box, toJSON: () => box });
}

function thumbnail(src: string, size: Size = { width: 150, height: 100 }, link?: string) {
  const image = document.createElement("img");
  image.setAttribute("src", src);
  shown(image, size);
  if (link) {
    const anchor = document.createElement("a");
    anchor.setAttribute("href", link);
    anchor.appendChild(image);
    document.body.appendChild(anchor);
  } else {
    document.body.appendChild(image);
  }
  return image;
}

function point(target: Element, type: string, x = 200, y = 300, init: MouseEventInit = {}) {
  target.dispatchEvent(new MouseEvent(type, { bubbles: true, clientX: x, clientY: y, ...init }));
}

function viewer(): HTMLElement | null {
  const host = document.querySelector("[data-openmedia-hover-preview]");
  const frame = host?.shadowRoot?.firstElementChild as HTMLElement | undefined;
  return frame && frame.style.display === "block" ? frame : null;
}

async function rest(target: Element) {
  point(target, "mouseover");
  point(target, "mousemove");
  vi.advanceTimersByTime(200);
  await settle();
}

beforeEach(() => {
  resetDocument();
  sizes = {};
  requested = [];
  vi.useFakeTimers();
  window.matchMedia = vi.fn(() => ({ matches: true })) as unknown as typeof window.matchMedia;
  stack = [];
  document.elementsFromPoint = () => stack;
  loadsLike(HTMLImageElement.prototype, "naturalWidth", "naturalHeight", "onload");
  loadsLike(HTMLVideoElement.prototype, "videoWidth", "videoHeight", "onloadedmetadata");
  vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue(undefined);
  vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => {});
  vi.spyOn(HTMLMediaElement.prototype, "load").mockImplementation(() => {});
  Object.defineProperty(window, "innerWidth", { value: 1000, configurable: true });
  Object.defineProperty(window, "innerHeight", { value: 700, configurable: true });
});

afterEach(() => {
  teardown();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

describe("hover preview page script", () => {
  it("does nothing while the mode is off, and a site's own choice wins over the global one", async () => {
    sizes["https://www.example.com/a.jpg"] = { width: 1600, height: 1200 };
    const image = thumbnail("https://www.example.com/a.jpg");
    run("off");
    await rest(image);
    expect(requested).toEqual([]);
    expect(document[KEY as keyof Document]).toBeUndefined();

    teardown();
    run("hover", { "example.com": "off" });
    await rest(image);
    expect(requested).toEqual([]);

    teardown();
    run("off", { "example.com": "hover" });
    await rest(image);
    expect(viewer()).not.toBeNull();
  });

  it("does nothing on a device without a fine hovering pointer", async () => {
    window.matchMedia = vi.fn(() => ({ matches: false })) as unknown as typeof window.matchMedia;
    sizes["https://www.example.com/a.jpg"] = { width: 1600, height: 1200 };
    run("hover");
    await rest(thumbnail("https://www.example.com/a.jpg"));
    expect(requested).toEqual([]);
  });

  it("enlarges a thumbnail to the picture its link points at, with its size, once the pointer rests", async () => {
    const full = "https://www.example.com/photos/a.jpg";
    sizes[full] = { width: 1600, height: 1200 };
    run("hover");
    const image = thumbnail("https://www.example.com/photos/a-150x100.jpg", undefined, full);
    point(image, "mouseover");
    vi.advanceTimersByTime(100);
    await settle();
    expect(requested).toEqual([]);
    vi.advanceTimersByTime(100);
    await settle();
    expect(requested).toEqual([full]);
    const frame = viewer();
    expect(frame?.textContent).toContain("1600 \u00d7 1200");
    const host = (frame?.getRootNode() as ShadowRoot).host as HTMLElement;
    expect(host.style.pointerEvents).toBe("none");
    expect(frame?.style.pointerEvents).toBe("none");
  });

  it("fits the picture into the window and keeps it off the pointer's edge", async () => {
    const full = "https://www.example.com/big.jpg";
    sizes[full] = { width: 4000, height: 1000 };
    run("hover");
    await rest(thumbnail("https://www.example.com/big.jpg?w=100", undefined, full));
    const frame = viewer() as HTMLElement;
    expect(parseFloat(frame.style.width)).toBeLessThanOrEqual(1000 - 24);
    expect(parseFloat(frame.style.height)).toBeLessThanOrEqual(700 - 24);
    expect(parseFloat(frame.style.left)).toBeGreaterThanOrEqual(12);
  });

  it("falls back to the next address when one does not load, and uses the largest srcset entry", async () => {
    const small = "https://www.example.com/s.jpg";
    const large = "https://www.example.com/l.jpg";
    sizes[large] = { width: 2000, height: 1500 };
    const image = thumbnail(small);
    image.setAttribute("srcset", `${small} 300w, ${large} 2000w`);
    image.setAttribute("data-src", "https://www.example.com/missing.jpg");
    run("hover");
    await rest(image);
    expect(requested).toEqual(["https://www.example.com/missing.jpg", large]);
    expect(viewer()).not.toBeNull();
  });

  it("strips a thumbnail size suffix from the file name", async () => {
    const full = "https://www.example.com/up/cat.jpg";
    sizes[full] = { width: 1200, height: 800 };
    run("hover");
    await rest(thumbnail("https://www.example.com/up/cat-300x200.jpg"));
    expect(requested[0]).toBe(full);
    expect(viewer()).not.toBeNull();
  });

  it("shows nothing when no address is larger than the picture already is", async () => {
    const same = "https://www.example.com/same.jpg";
    sizes[same] = { width: 150, height: 100 };
    run("hover");
    await rest(thumbnail(same));
    expect(requested).toEqual([same]);
    expect(viewer()).toBeNull();
  });

  it("only loads addresses on a host the page or the hovered picture already uses", async () => {
    const own = "https://cdn.example.com/t.jpg";
    sizes[own] = { width: 1000, height: 800 };
    sizes["https://tracker.test/full.jpg"] = { width: 3000, height: 2000 };
    run("hover");
    await rest(thumbnail(own, undefined, "https://tracker.test/full.jpg"));
    expect(requested).toEqual([own]);
    expect(viewer()).not.toBeNull();
  });

  it("looks through a textless overlay to the picture under it, but not through text", async () => {
    const full = "https://www.example.com/a.jpg";
    sizes[full] = { width: 1600, height: 1200 };
    const image = thumbnail("https://www.example.com/a-1.jpg", undefined, full);
    const overlay = document.createElement("a");
    overlay.setAttribute("href", full);
    document.body.appendChild(overlay);
    run("hover");

    stack = [overlay, image, document.body];
    await rest(overlay);
    expect(viewer()).not.toBeNull();

    point(document.body, "mouseover");
    stack = [];
    const caption = document.createElement("p");
    caption.textContent = "A caption sitting over the picture";
    document.body.appendChild(caption);
    stack = [caption, image, document.body];
    await rest(caption);
    expect(viewer()).toBeNull();
  });

  it("leaves tiny elements and form fields alone", async () => {
    sizes["https://www.example.com/icon.png"] = { width: 512, height: 512 };
    run("hover");
    await rest(thumbnail("https://www.example.com/icon.png", { width: 12, height: 12 }));
    expect(requested).toEqual([]);
    const field = document.createElement("div");
    field.setAttribute("contenteditable", "true");
    const inside = document.createElement("img");
    inside.setAttribute("src", "https://www.example.com/icon.png");
    shown(inside, { width: 100, height: 100 });
    field.appendChild(inside);
    document.body.appendChild(field);
    await rest(inside);
    expect(requested).toEqual([]);
  });

  it("closes when the pointer leaves, on Escape, on a click and on a scroll, and the page keeps the click", async () => {
    const full = "https://www.example.com/a.jpg";
    sizes[full] = { width: 1600, height: 1200 };
    run("hover");
    const image = thumbnail("https://www.example.com/a-1.jpg", undefined, full);
    const clicks = vi.fn();
    image.addEventListener("mousedown", clicks);

    await rest(image);
    expect(viewer()).not.toBeNull();
    point(document.body, "mouseover");
    expect(viewer()).toBeNull();

    await rest(image);
    expect(viewer()).not.toBeNull();
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    expect(viewer()).toBeNull();

    point(document.body, "mouseover");
    await rest(image);
    expect(viewer()).not.toBeNull();
    point(image, "mousedown");
    expect(viewer()).toBeNull();
    expect(clicks).toHaveBeenCalledTimes(1);

    point(document.body, "mouseover");
    await rest(image);
    window.dispatchEvent(new Event("scroll"));
    expect(viewer()).toBeNull();
  });

  it("shows only while Shift is held in key mode", async () => {
    const full = "https://www.example.com/a.jpg";
    sizes[full] = { width: 1600, height: 1200 };
    run("key");
    const image = thumbnail("https://www.example.com/a-1.jpg", undefined, full);
    await rest(image);
    expect(requested).toEqual([]);
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Shift" }));
    vi.advanceTimersByTime(1);
    await settle();
    expect(viewer()).not.toBeNull();
    window.dispatchEvent(new KeyboardEvent("keyup", { key: "Shift" }));
    expect(viewer()).toBeNull();
  });

  it("previews a video file muted and looping once its size is known", async () => {
    const clip = "https://www.example.com/clip.mp4";
    sizes[clip] = { width: 1280, height: 720 };
    const video = document.createElement("video");
    video.setAttribute("src", clip);
    shown(video, { width: 160, height: 90 });
    document.body.appendChild(video);
    run("hover");
    await rest(video);
    const preview = viewer()?.querySelector("video") as HTMLVideoElement;
    expect(preview.muted).toBe(true);
    expect(preview.loop).toBe(true);
    expect(HTMLMediaElement.prototype.play).toHaveBeenCalled();
  });

  it("does not try to re-fetch a video that is a blob stream", async () => {
    const video = document.createElement("video");
    video.setAttribute("src", "blob:https://www.example.com/1234");
    shown(video, { width: 160, height: 90 });
    document.body.appendChild(video);
    run("hover");
    await rest(video);
    expect(requested).toEqual([]);
  });

  it("leaves a page without pictures untouched and removes itself when run again", async () => {
    run("hover");
    point(document.body, "mouseover");
    expect(document.querySelector("[data-openmedia-hover-preview]")).toBeNull();

    const full = "https://www.example.com/a.jpg";
    sizes[full] = { width: 1600, height: 1200 };
    await rest(thumbnail("https://www.example.com/a-1.jpg", undefined, full));
    expect(document.querySelector("[data-openmedia-hover-preview]")).not.toBeNull();
    run("off");
    expect(document.querySelector("[data-openmedia-hover-preview]")).toBeNull();
  });
});
