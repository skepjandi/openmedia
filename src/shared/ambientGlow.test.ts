import { readFileSync } from "node:fs";
import vm from "node:vm";
import { describe, expect, it, vi, type Mock } from "vitest";

const SOURCE = readFileSync(
  new URL("../../src-tauri/src/ambient_glow.js", import.meta.url),
  "utf8",
);

const STILL_FRAME = [10, 20, 30, 255, 10, 20, 30, 255];

interface Rect {
  left: number;
  top: number;
  width: number;
  height: number;
}

interface Glow {
  glowActive(chosen: boolean, shortSide: number, finePointer: boolean): boolean;
  glowChange(prev: number[], next: number[]): number;
  glowBox(rect: Rect, spread: number): Rect;
  createAmbientGlow(): { sync(video: FakeVideo | null): void; release(): void };
}

function load(document: unknown, window: unknown): Glow {
  return vm.runInNewContext(`${SOURCE}\n({ glowActive, glowChange, glowBox, createAmbientGlow })`, {
    document,
    window,
  }) as Glow;
}

class FakeNode {
  parentNode: FakeNode | null = null;
  children: FakeNode[] = [];
  style: Record<string, string> = {};
  attributes: Record<string, string> = {};

  appendChild(child: FakeNode) {
    child.parentNode = this;
    this.children.push(child);
    return child;
  }

  removeChild(child: FakeNode) {
    this.children = this.children.filter((node) => node !== child);
    child.parentNode = null;
    return child;
  }

  setAttribute(name: string, value: string) {
    this.attributes[name] = value;
  }
}

interface FakeContext {
  drawImage: Mock;
  getImageData: Mock;
}

class FakeCanvas extends FakeNode {
  width = 0;
  height = 0;
  readonly context: FakeContext;

  constructor(context: FakeContext) {
    super();
    this.context = context;
  }

  getContext() {
    return this.context;
  }
}

class FakeVideo {
  isConnected = true;
  paused = false;
  ended = false;
  box: Rect = { left: 100, top: 50, width: 400, height: 200 };

  getBoundingClientRect() {
    return this.box;
  }
}

function fakeWindow() {
  let now = 0;
  let nextId = 1;
  const timers = new Map<number, { at: number; fn: () => void }>();
  const listeners = new Map<string, Array<(event: unknown) => void>>();
  return {
    innerWidth: 1280,
    innerHeight: 800,
    timers,
    listeners,
    setTimeout(fn: () => void, ms: number) {
      const id = nextId++;
      timers.set(id, { at: now + ms, fn });
      return id;
    },
    clearTimeout(id: number) {
      timers.delete(id);
    },
    addEventListener(type: string, fn: (event: unknown) => void) {
      listeners.set(type, [...(listeners.get(type) ?? []), fn]);
    },
    removeEventListener(type: string, fn: (event: unknown) => void) {
      listeners.set(
        type,
        (listeners.get(type) ?? []).filter((listener) => listener !== fn),
      );
    },
    advance(ms: number) {
      const end = now + ms;
      for (;;) {
        let due: { at: number; fn: () => void } | null = null;
        let dueId = 0;
        for (const [id, timer] of timers) {
          if (timer.at <= end && (!due || timer.at < due.at)) {
            due = timer;
            dueId = id;
          }
        }
        if (!due) break;
        timers.delete(dueId);
        now = due.at;
        due.fn();
      }
      now = end;
    },
  };
}

function setup({
  moving = false,
  tainted = false,
  hidden = false,
}: { moving?: boolean; tainted?: boolean; hidden?: boolean } = {}) {
  const win = fakeWindow();
  let frameCount = 0;
  const context: FakeContext = {
    drawImage: vi.fn(),
    getImageData: vi.fn(() => {
      if (tainted) throw new Error("SecurityError");
      frameCount += 1;
      const red = moving ? (frameCount * 40) % 256 : STILL_FRAME[0];
      return { data: moving ? [red, 0, 0, 255, 0, 0, 0, 255] : STILL_FRAME };
    }),
  };
  const body = new FakeNode();
  const document = {
    hidden,
    body,
    createElement: () => new FakeCanvas(context),
  };
  const glow = load(document, win).createAmbientGlow();
  const video = new FakeVideo();
  const canvas = () => body.children[0] as FakeCanvas;
  return { glow, win, body, context, video, canvas };
}

describe("glowActive", () => {
  it("is off until chosen", () => {
    expect(load({}, {}).glowActive(false, 1080, true)).toBe(false);
  });

  it("is on for a desktop at any size", () => {
    expect(load({}, {}).glowActive(true, 400, true)).toBe(true);
  });

  it("is on for a tablet, a touch screen at least 600 px on its short side", () => {
    expect(load({}, {}).glowActive(true, 768, false)).toBe(true);
  });

  it("is off for a phone", () => {
    expect(load({}, {}).glowActive(true, 390, false)).toBe(false);
  });
});

describe("glowChange", () => {
  it("is zero for identical frames", () => {
    const frame = [1, 2, 3, 255, 4, 5, 6, 255];
    expect(load({}, {}).glowChange(frame, [...frame])).toBe(0);
  });

  it("is the mean change per colour channel, ignoring alpha", () => {
    const prev = [0, 0, 0, 255, 0, 0, 0, 255];
    const next = [255, 255, 255, 255, 0, 0, 0, 255];
    expect(load({}, {}).glowChange(prev, next)).toBe(127.5);
  });
});

describe("glowBox", () => {
  it("grows the video's box by the spread on every side", () => {
    expect(load({}, {}).glowBox({ left: 100, top: 50, width: 400, height: 200 }, 0.2)).toEqual({
      left: 20,
      top: 10,
      width: 560,
      height: 280,
    });
  });
});

describe("createAmbientGlow", () => {
  it("builds one canvas behind the video, placed over its box, and draws the frame", () => {
    const { glow, body, context, video, canvas } = setup();
    glow.sync(video);
    expect(body.children).toHaveLength(1);
    expect(canvas().attributes["aria-hidden"]).toBe("true");
    expect(canvas().style.cssText).toContain("z-index:-1");
    expect(canvas().style.cssText).toContain("blur(40px)");
    expect(canvas().style.display).toBe("");
    expect(canvas().style.left).toBe("20px");
    expect(canvas().style.top).toBe("10px");
    expect(canvas().style.width).toBe("560px");
    expect(canvas().style.height).toBe("280px");
    expect(context.drawImage).toHaveBeenCalledWith(video, 0, 0, 32, 18);
  });

  it("keeps the same canvas when it is synced again with the same video", () => {
    const { glow, body, video } = setup();
    glow.sync(video);
    glow.sync(video);
    expect(body.children).toHaveLength(1);
  });

  it("draws nothing and hides the glow while the video is paused", () => {
    const { glow, context, video, canvas } = setup();
    video.paused = true;
    glow.sync(video);
    expect(context.drawImage).not.toHaveBeenCalled();
    expect(canvas().style.display).toBe("none");
  });

  it("draws nothing while the tab is hidden", () => {
    const { glow, context, video } = setup({ hidden: true });
    glow.sync(video);
    expect(context.drawImage).not.toHaveBeenCalled();
  });

  it("draws ten frames a second while the picture moves", () => {
    const { glow, win, context, video } = setup({ moving: true });
    glow.sync(video);
    expect(context.drawImage).toHaveBeenCalledTimes(1);
    win.advance(100);
    expect(context.drawImage).toHaveBeenCalledTimes(2);
    win.advance(100);
    expect(context.drawImage).toHaveBeenCalledTimes(3);
  });

  it("slows to one frame a second once the picture holds still", () => {
    const { glow, win, context, video } = setup();
    glow.sync(video);
    win.advance(100);
    expect(context.drawImage).toHaveBeenCalledTimes(2);
    win.advance(999);
    expect(context.drawImage).toHaveBeenCalledTimes(2);
    win.advance(1);
    expect(context.drawImage).toHaveBeenCalledTimes(3);
  });

  it("keeps the fast rate when the frame cannot be read back", () => {
    const { glow, win, context, video } = setup({ tainted: true });
    glow.sync(video);
    win.advance(100);
    expect(context.drawImage).toHaveBeenCalledTimes(2);
    win.advance(100);
    expect(context.drawImage).toHaveBeenCalledTimes(3);
  });

  it("stops drawing when the video pauses and resumes when it plays again", () => {
    const { glow, win, context, video, canvas } = setup({ moving: true });
    glow.sync(video);
    video.paused = true;
    win.advance(100);
    expect(context.drawImage).toHaveBeenCalledTimes(1);
    expect(canvas().style.display).toBe("none");
    video.paused = false;
    glow.sync(video);
    expect(context.drawImage).toHaveBeenCalledTimes(2);
    expect(canvas().style.display).toBe("");
  });

  it("moves with the video on scroll", () => {
    const { glow, win, video, canvas } = setup();
    glow.sync(video);
    video.box = { left: 0, top: 300, width: 800, height: 400 };
    win.listeners.get("scroll")?.forEach((listener) => listener({}));
    expect(canvas().style.top).toBe("220px");
    expect(canvas().style.height).toBe("560px");
  });

  it("takes the canvas, its timer and its listeners away on release", () => {
    const { glow, win, body, context, video } = setup({ moving: true });
    glow.sync(video);
    glow.sync(null);
    expect(body.children).toHaveLength(0);
    expect(win.timers.size).toBe(0);
    expect(win.listeners.get("scroll")).toHaveLength(0);
    expect(win.listeners.get("resize")).toHaveLength(0);
    const drawn = context.drawImage.mock.calls.length;
    win.advance(1000);
    expect(context.drawImage).toHaveBeenCalledTimes(drawn);
  });
});
