import { readFileSync } from "node:fs";
import vm from "node:vm";
import { JSDOM } from "jsdom";
import { describe, expect, it } from "vitest";

const source = readFileSync(
  new URL("../../src-tauri/src/video_subtitles.js", import.meta.url),
  "utf8",
);

function load(markup: string) {
  const dom = new JSDOM(markup, { url: "https://media.example/watch", runScripts: "outside-only" });
  vm.runInNewContext(source.replace("/*@CONFIG@*/", '{"subtitles":true}'), {
    window: dom.window,
    document: dom.window.document,
  });
  return dom;
}

function cue(text: string, startTime = 1, endTime = 3) {
  return { text, startTime, endTime };
}

function requiredElement<T extends Element>(element: T | null): T {
  if (!element) throw new Error("expected a video fixture element");
  return element;
}

describe("video subtitle page runtime", () => {
  it("reads native caption track cues and overlays translated text during playback", () => {
    const dom = load('<div><video><track kind="captions"></video></div>');
    const video = requiredElement(dom.window.document.querySelector("video"));
    const trackNode = requiredElement(dom.window.document.querySelector("track"));
    Object.defineProperty(trackNode, "track", {
      value: { cues: [cue("Hello there")] },
    });
    const state = (
      dom.window as unknown as Record<
        symbol,
        {
          read: (v: HTMLVideoElement) => unknown[];
          render: (v: HTMLVideoElement, t: (n: number) => string | undefined) => void;
          stop: () => void;
        }
      >
    )[Symbol.for("openmedia.videoSubtitles")];
    state.render(video as unknown as HTMLVideoElement, () => "Bonjour");
    expect(dom.window.document.querySelector("[data-openmedia-subtitle]")?.textContent).toBe(
      "Bonjour",
    );
    state.stop();
    expect(dom.window.document.querySelector("[data-openmedia-subtitle]")).toBeNull();
    dom.window.close();
  });

  it("reads custom-player text-track lists without requiring a track element", () => {
    const dom = load("<div><video></video></div>");
    const video = requiredElement(dom.window.document.querySelector("video"));
    Object.defineProperty(video, "textTracks", {
      value: [{ cues: [cue("Custom player caption")] }],
    });
    const state = (
      dom.window as unknown as Record<symbol, { read: (v: HTMLVideoElement) => unknown[] }>
    )[Symbol.for("openmedia.videoSubtitles")];
    expect(state.read(video as unknown as HTMLVideoElement)).toEqual([
      { start: 1, end: 3, text: "Custom player caption" },
    ]);
    dom.window.close();
  });

  it("leaves a page without captions unchanged", () => {
    const dom = load("<main><video></video><button>Play</button></main>");
    const body = dom.window.document.body.innerHTML;
    const video = requiredElement(dom.window.document.querySelector("video"));
    const state = (
      dom.window as unknown as Record<
        symbol,
        { read: (v: HTMLVideoElement) => unknown[]; stop: () => void }
      >
    )[Symbol.for("openmedia.videoSubtitles")];
    expect(state.read(video as unknown as HTMLVideoElement)).toEqual([]);
    expect(dom.window.document.querySelector("[data-openmedia-subtitle]")).toBeNull();
    state.stop();
    expect(dom.window.document.body.innerHTML).toBe(body);
    dom.window.close();
  });
});
