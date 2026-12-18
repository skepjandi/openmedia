import { readFileSync } from "node:fs";
import vm from "node:vm";
import { JSDOM } from "jsdom";
import { describe, expect, it } from "vitest";

const source = readFileSync(
  new URL("../../src-tauri/src/volume_boost.js", import.meta.url),
  "utf8",
);

function videoIn(document: Document): HTMLVideoElement {
  const video = document.querySelector("video");
  if (!video) throw new Error("expected video fixture");
  return video;
}

function lastGraph<T>(graphs: T[]): T {
  const graph = graphs.at(-1);
  if (!graph) throw new Error("expected Web Audio graph");
  return graph;
}

function page(markup = "<video></video>") {
  const dom = new JSDOM(markup, {
    url: "https://player.example/watch",
    runScripts: "outside-only",
  });
  const { window } = dom;
  const graphs: Array<{
    video: HTMLVideoElement;
    gain: { gain: { value: number } };
    limiter: Record<string, { value: number }>;
    connections: unknown[];
  }> = [];
  let contexts = 0;

  class FakeAudioContext {
    state = "running";
    destination = {};

    constructor() {
      contexts += 1;
    }

    createMediaElementSource(video: HTMLVideoElement) {
      const graph = {
        video,
        gain: { gain: { value: 1 } },
        limiter: Object.fromEntries(
          ["threshold", "knee", "ratio", "attack", "release"].map((key) => [key, { value: 0 }]),
        ),
        connections: [] as unknown[],
      };
      graphs.push(graph);
      return {
        connect: (destination: unknown) => graph.connections.push(destination),
        disconnect: () => graph.connections.splice(0),
      };
    }

    createGain() {
      const graph = lastGraph(graphs);
      return {
        ...graph.gain,
        connect: (destination: unknown) => graph.connections.push(destination),
      };
    }

    createDynamicsCompressor() {
      const graph = lastGraph(graphs);
      return {
        ...graph.limiter,
        connect: (destination: unknown) => graph.connections.push(destination),
      };
    }

    createAnalyser() {
      return {
        fftSize: 32,
        connect: () => undefined,
        getFloatTimeDomainData: (samples: Float32Array) => samples.fill(0.25),
      };
    }
  }

  Object.assign(window, { AudioContext: FakeAudioContext });
  vm.runInNewContext(
    `${source}\nwindow.__boost = { boostStart, boostSet, boostGain, boostLimiterParameters, boostRoutable };`,
    { window, location: window.location, URL: window.URL, setInterval: () => 1 },
  );
  return {
    dom,
    window,
    graphs,
    get contexts() {
      return contexts;
    },
  };
}

describe("volume boost page spike", () => {
  it.each([
    ["same-origin progressive media", '<video src="/media/clip.mp4"></video>'],
    [
      "cross-origin media with CORS mode",
      '<video crossorigin="anonymous" src="https://cdn.example/clip.mp4"></video>',
    ],
    ["MSE blob media", '<video src="blob:https://player.example/stream-id"></video>'],
  ])("routes %s through a gain and limiter", (_shape, markup) => {
    const pageState = page(markup);
    const video = videoIn(pageState.window.document);
    video.volume = 0.4;
    pageState.window.__boost.boostStart();

    expect(pageState.window.__boost.boostSet(video, 2)).toBe(true);
    expect(pageState.graphs).toHaveLength(1);
    expect(pageState.graphs[0].video).toBe(video);
    expect(pageState.graphs[0].gain.gain.value).toBe(0.8);
    expect(pageState.graphs[0].limiter).toMatchObject({
      threshold: { value: -3 },
      knee: { value: 0 },
      ratio: { value: 20 },
      attack: { value: 0.003 },
      release: { value: 0.25 },
    });
    pageState.dom.window.close();
  });

  it("leaves cross-origin media without CORS and pages without video untouched", () => {
    const crossOrigin = page('<video src="https://cdn.example/clip.mp4"></video>');
    const video = videoIn(crossOrigin.window.document);
    video.volume = 0.35;
    crossOrigin.window.__boost.boostStart();

    expect(crossOrigin.window.__boost.boostSet(video, 2)).toBe(false);
    expect(crossOrigin.graphs).toHaveLength(0);
    expect(video.volume).toBe(0.35);

    const empty = page("<main>no media</main>");
    expect(empty.contexts).toBe(0);
    expect(empty.window.document.body.innerHTML).toBe("<main>no media</main>");
    crossOrigin.dom.window.close();
    empty.dom.window.close();
  });

  it("keeps gain and limiter parameters pure and caps gain at 300%", () => {
    const state = page('<video src="/media/clip.mp4"></video>');
    const video = videoIn(state.window.document);
    state.window.__boost.boostStart();
    expect(state.window.__boost.boostSet(video, 99)).toBe(true);
    expect(state.graphs[0].gain.gain.value).toBe(3);
    expect(state.window.__boost.boostGain(0.5, 99, false, false)).toBe(1.5);
    expect(state.window.__boost.boostGain(0.5, 2, true, false)).toBe(0);
    expect(state.window.__boost.boostGain(0.5, 3, false, true)).toBe(0.5);
    expect(state.window.__boost.boostLimiterParameters()).toEqual({
      threshold: -3,
      knee: 0,
      ratio: 20,
      attack: 0.003,
      release: 0.25,
    });
    state.dom.window.close();
  });
});

declare global {
  interface Window {
    __boost: {
      boostStart: () => void;
      boostSet: (video: HTMLVideoElement, ratio: number) => boolean;
      boostGain: (level: number, ratio: number, muted: boolean, off: boolean) => number;
      boostLimiterParameters: () => Record<string, number>;
      boostRoutable: (video: HTMLVideoElement) => boolean;
    };
  }
}
