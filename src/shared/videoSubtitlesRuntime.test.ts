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
    MutationObserver: dom.window.MutationObserver,
  });
  return dom;
}

function cue(text: string, startTime = 1, endTime = 3) {
  return { text, startTime, endTime };
}

type SubtitleRuntime = {
  collect: () => { start: number; end: number; text: string }[];
  apply: (items: { start: number; end: number; text: string; translation: string }[]) => void;
  stop: () => void;
};

function runtime(dom: JSDOM): SubtitleRuntime {
  return (dom.window as unknown as Record<symbol, SubtitleRuntime>)[
    Symbol.for("openmedia.videoSubtitles")
  ];
}

describe("video subtitle page runtime", () => {
  it("collects loaded native caption tracks and overlays the translation at playback time", () => {
    const dom = load('<div><video><track kind="captions"></video></div>');
    const video = dom.window.document.querySelector("video");
    const trackNode = dom.window.document.querySelector("track");
    if (!video || !trackNode) throw new Error("expected native track fixture");
    Object.defineProperty(trackNode, "track", { value: { cues: [cue("Hello there")] } });
    Object.defineProperty(video, "currentTime", { value: 2 });
    expect(runtime(dom).collect()).toEqual([{ start: 1, end: 3, text: "Hello there" }]);
    runtime(dom).apply([{ start: 1, end: 3, text: "Hello there", translation: "Bonjour" }]);
    expect(dom.window.document.querySelector("[data-openmedia-subtitle]")?.textContent).toBe(
      "Bonjour",
    );
    runtime(dom).stop();
    expect(dom.window.document.querySelector("[data-openmedia-subtitle]")).toBeNull();
    dom.window.close();
  });

  it("collects custom player textTracks lists without a track element", () => {
    const dom = load("<div><video></video></div>");
    const video = dom.window.document.querySelector("video");
    if (!video) throw new Error("expected custom player video fixture");
    Object.defineProperty(video, "textTracks", { value: [{ cues: [cue("Custom caption")] }] });
    Object.defineProperty(video, "currentTime", { value: 2 });
    expect(runtime(dom).collect()).toEqual([{ start: 1, end: 3, text: "Custom caption" }]);
    runtime(dom).apply([{ start: 1, end: 3, text: "Custom caption", translation: "Traduction" }]);
    expect(dom.window.document.querySelector("[data-openmedia-subtitle]")?.textContent).toBe(
      "Traduction",
    );
    dom.window.close();
  });

  it("leaves a page without captions unchanged", () => {
    const dom = load("<main><video></video><button>Play</button></main>");
    const body = dom.window.document.body.innerHTML;
    expect(runtime(dom).collect()).toEqual([]);
    expect(dom.window.document.querySelector("[data-openmedia-subtitle]")).toBeNull();
    runtime(dom).stop();
    expect(dom.window.document.body.innerHTML).toBe(body);
    dom.window.close();
  });
});
