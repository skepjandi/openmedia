// @vitest-environment jsdom

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createTranslator } from "../i18n/translate";
import { resetDocument, scriptSource } from "../test-support/injectedScript";
import { VIDEO_CONTROLS_DEFAULT, videoPanelLabels } from "./videoControls";

const SOURCE = scriptSource("video_controls.js")
  .replace("/*@DETECTORS@*/", () => scriptSource("video_detectors.js"))
  .replace("/*@BOOST@*/", () => scriptSource("volume_boost.js"))
  .replace("/*@AUDIO_ONLY@*/", () => scriptSource("audio_only.js"))
  .replace("/*@QUALITY@*/", () => scriptSource("video_quality.js"))
  .replace("/*@AMBIENT_GLOW@*/", () => scriptSource("ambient_glow.js"));

const CONFIG = {
  ...VIDEO_CONTROLS_DEFAULT,
  panel: true,
  fullVideos: true,
  sites: {},
  labels: videoPanelLabels(createTranslator("en"), "en"),
};

/** jsdom calls a test's own events untrusted, which the script ignores; these stand for a reader's. */
function asReader(target: Window | Document) {
  const add = target.addEventListener.bind(target);
  const remove = target.removeEventListener.bind(target);
  const wrapped = new Map<EventListener, EventListener>();
  target.addEventListener = (type: string, listener: EventListener, options?: unknown) => {
    const handler = (event: Event) =>
      listener(
        new Proxy(event, {
          get: (real, name) => {
            if (name === "isTrusted") return true;
            const value: unknown = Reflect.get(real, name);
            return typeof value === "function" ? value.bind(real) : value;
          },
        }),
      );
    wrapped.set(listener, handler);
    add(type, handler, options as AddEventListenerOptions);
  };
  target.removeEventListener = (type: string, listener: EventListener, options?: unknown) =>
    remove(type, wrapped.get(listener) ?? listener, options as EventListenerOptions);
  return () => {
    target.addEventListener = add;
    target.removeEventListener = remove;
  };
}

const BOX = { x: 0, y: 0, top: 0, left: 0, width: 800, height: 600, right: 800, bottom: 600 };

interface State {
  paused: boolean;
  readyState: number;
  networkState: number;
  currentTime: number;
  duration: number;
  play: () => Promise<void>;
}

/** A page with one video and, over all of it, the site's own Play button. */
function page(state: Partial<State> = {}) {
  resetDocument(`<video></video><button aria-label="site play">Play</button>`);
  const video = document.querySelector("video") as HTMLVideoElement;
  const cover = document.querySelector("button") as HTMLButtonElement;
  const values: State = {
    paused: true,
    readyState: 4,
    networkState: 1,
    currentTime: 0,
    duration: 100,
    play: () => {
      values.paused = false;
      return Promise.resolve();
    },
    ...state,
  };
  Object.defineProperties(video, {
    paused: { get: () => values.paused },
    readyState: { get: () => values.readyState },
    networkState: { get: () => values.networkState },
    currentTime: {
      get: () => values.currentTime,
      set: (time: number) => (values.currentTime = time),
    },
    duration: { get: () => values.duration },
    play: { value: () => values.play() },
    pause: { value: () => (values.paused = true) },
  });
  video.getBoundingClientRect = cover.getBoundingClientRect = () => BOX as DOMRect;
  const siteClicks = vi.fn();
  cover.addEventListener("click", siteClicks);
  video.addEventListener("click", siteClicks);
  return { video, cover, values, siteClicks };
}

function tap(target: Element) {
  for (const type of ["pointerdown", "pointerup", "click"]) {
    target.dispatchEvent(
      new MouseEvent(type, { bubbles: true, cancelable: true, clientX: 400, clientY: 300 }),
    );
  }
  vi.advanceTimersByTime(100);
}

function key(target: Element, name: string) {
  const event = new KeyboardEvent("keydown", { key: name, bubbles: true, cancelable: true });
  target.dispatchEvent(event);
  return event;
}

function panel() {
  return document.querySelector<HTMLElement>("[data-openmedia-controls]");
}

function shown() {
  return panel()?.style.display === "block";
}

function named(name: string) {
  const found = panel()?.querySelector<HTMLElement>(`[aria-label="${name}"]`);
  if (!found) throw new Error(`no control named ${name}`);
  return found;
}

function hidden(element: HTMLElement) {
  for (let node: HTMLElement | null = element; node; node = node.parentElement) {
    if (node.style.display === "none" || node.style.visibility === "hidden") return true;
  }
  return false;
}

let restore: Array<() => void> = [];

beforeEach(() => {
  vi.useFakeTimers();
  restore = [asReader(window), asReader(document)];
});

afterEach(() => {
  (document as unknown as Record<symbol, (() => void) | undefined>)[
    Symbol.for("openmedia.videoControls")
  ]?.();
  restore.forEach((step) => step());
  vi.useRealTimers();
});

function start() {
  (window.eval(SOURCE) as (config: unknown) => void)(CONFIG);
}

describe("a site's Play button over the whole video", () => {
  it("gets the tap while the video has never loaded", () => {
    const { cover, siteClicks } = page({ readyState: 0 });
    start();
    tap(cover);
    expect(siteClicks).toHaveBeenCalledOnce();
    expect(shown()).toBe(false);
  });

  it("gives the tap to the panel once the video has loaded", () => {
    const { cover, siteClicks } = page();
    start();
    tap(cover);
    expect(siteClicks).not.toHaveBeenCalled();
    expect(shown()).toBe(true);
  });

  it("leaves a video with nothing over it to the panel, loaded or not", () => {
    const { video } = page({ readyState: 0 });
    start();
    tap(video);
    expect(shown()).toBe(true);
  });

  it("does not ask an unloaded video what can be sought, which stalls WebKit's loading", () => {
    const { video, values } = page({ readyState: 0, duration: Number.NaN });
    const asked = vi.fn(() => ({ length: 0 }));
    Object.defineProperty(video, "seekable", { get: asked });
    start();
    tap(video);
    vi.advanceTimersByTime(1000);
    expect(shown()).toBe(true);
    expect(asked).not.toHaveBeenCalled();
    values.readyState = 1;
    vi.advanceTimersByTime(1000);
    expect(asked).toHaveBeenCalled();
  });

  it("is reachable again after the panel's Play fails", async () => {
    const { video, cover, siteClicks } = page({
      play: () => Promise.reject(new DOMException("no source", "NotSupportedError")),
    });
    start();
    tap(video);
    named("Play").dispatchEvent(new MouseEvent("pointerup", { bubbles: true }));
    await vi.advanceTimersByTimeAsync(600);
    expect(shown()).toBe(false);
    tap(cover);
    expect(siteClicks).toHaveBeenCalledOnce();
  });

  it("is reachable again when the last source of the video fails", () => {
    const { video, cover, siteClicks } = page();
    video.innerHTML = "<source><source>";
    const [first, last] = video.querySelectorAll("source");
    start();
    first.dispatchEvent(new Event("error"));
    tap(cover);
    expect(siteClicks).not.toHaveBeenCalled();
    last.dispatchEvent(new Event("error"));
    expect(shown()).toBe(false);
    tap(cover);
    expect(siteClicks).toHaveBeenCalledOnce();
  });
});

describe("the panel with a screen reader or a keyboard", () => {
  function open(state: Partial<State> = {}) {
    const made = page(state);
    start();
    tap(made.cover);
    return made;
  }

  it("offers every visible control with a role, a name and a place in the tab order", () => {
    open();
    const controls = [
      ...document.querySelectorAll<HTMLElement>(
        "[data-openmedia-controls] [role]:not([role='menu'])",
      ),
    ];
    const visible = controls.filter((control) => !hidden(control));
    expect(visible.map((control) => control.getAttribute("aria-label")).sort()).toEqual(
      [
        "Back 10 seconds",
        "Forward 10 seconds",
        "Full screen",
        "Mute",
        "Play",
        "Seek",
        "Small player",
        "Speed 1×",
        "Time left: 1:40",
        "Volume",
      ].sort(),
    );
    expect(visible.every((control) => control.tabIndex === 0)).toBe(true);
  });

  it("plays and pauses with Enter and Space, and says which it will do", () => {
    const { values } = open();
    key(named("Play"), "Enter");
    expect(values.paused).toBe(false);
    key(named("Pause"), " ");
    expect(values.paused).toBe(true);
    expect(named("Play")).toBeTruthy();
  });

  it("takes a screen reader's click, which has no pointer before it", () => {
    const { values } = open();
    vi.advanceTimersByTime(1000);
    named("Play").click();
    expect(values.paused).toBe(false);
  });

  it("says whether the sound is muted", () => {
    const { video } = open();
    expect(named("Mute").getAttribute("aria-pressed")).toBe("false");
    key(named("Mute"), "Enter");
    expect(video.muted).toBe(true);
    expect(named("Mute").getAttribute("aria-pressed")).toBe("true");
  });

  it("seeks and changes the volume with the arrow, Home and End keys on the sliders", () => {
    const { video, values } = open({ currentTime: 30 });
    const seek = named("Seek");
    expect(seek.getAttribute("role")).toBe("slider");
    expect(seek.getAttribute("aria-valuemin")).toBe("0");
    expect(seek.getAttribute("aria-valuemax")).toBe("100");
    expect(seek.getAttribute("aria-valuetext")).toBe("0:30 / 1:40");
    key(seek, "ArrowRight");
    expect(values.currentTime).toBe(40);
    expect(seek.getAttribute("aria-valuenow")).toBe("40");
    key(seek, "Home");
    expect(values.currentTime).toBe(0);

    const volume = named("Volume");
    key(volume, "ArrowDown");
    expect(video.volume).toBeCloseTo(0.9);
    expect(volume.getAttribute("aria-valuetext")).toBe("90%");
    key(volume, "End");
    expect(video.volume).toBe(1);
  });

  it("opens the speed list on its chosen speed and returns to its button", () => {
    const { video } = open();
    const pill = named("Speed 1×");
    key(pill, "Enter");
    expect(pill.getAttribute("aria-expanded")).toBe("true");
    const chosen = document.activeElement as HTMLElement;
    expect(chosen.getAttribute("role")).toBe("menuitemradio");
    expect(chosen.getAttribute("aria-checked")).toBe("true");
    key(chosen, "ArrowDown");
    key(document.activeElement ?? document.body, "Enter");
    expect(video.playbackRate).toBe(1.25);
    expect(pill.getAttribute("aria-expanded")).toBe("false");
    expect(document.activeElement).toBe(pill);
  });

  it("leaves keys to a field or a slider of the site's own", () => {
    open();
    document.body.insertAdjacentHTML("beforeend", `<input><div role="slider" tabindex="0"></div>`);
    for (const target of document.querySelectorAll("body > input, body > [role='slider']")) {
      expect(key(target, "ArrowRight").defaultPrevented).toBe(false);
    }
    expect(key(document.body, "ArrowRight").defaultPrevented).toBe(true);
  });
});
