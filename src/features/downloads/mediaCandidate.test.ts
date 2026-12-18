// @vitest-environment jsdom
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { beforeEach, describe, expect, it } from "vitest";

const source = readFileSync(resolve("src-tauri/src/downloads/media_candidate.js"), "utf8");

function candidate(markup: string) {
  document.body.innerHTML = markup;
  for (const element of document.querySelectorAll("video, audio, img")) {
    Object.defineProperty(element, "getBoundingClientRect", {
      value: () => ({ width: 320, height: 180 }),
    });
  }
  return new Function(`return ${source}`)() as { url: string; kind: string } | null;
}

describe("save-media candidate selector", () => {
  beforeEach(() => {
    Object.defineProperty(window, "getComputedStyle", {
      configurable: true,
      value: () => ({ display: "block", visibility: "visible", opacity: "1" }),
    });
  });

  it("selects a plain video src", () => {
    expect(candidate('<video src="https://cdn.example/movie.mp4"></video>')).toMatchObject({
      url: "https://cdn.example/movie.mp4",
      kind: "video",
    });
  });

  it("falls back to the first video source", () => {
    expect(
      candidate(
        '<video><source src="https://cdn.example/a.webm"><source src="https://cdn.example/b.mp4"></video>',
      ),
    ).toMatchObject({ url: "https://cdn.example/a.webm", kind: "video" });
  });

  it("returns a blob candidate so Rust can explain it cannot be fetched", () => {
    expect(candidate('<video src="blob:https://site.example/id"></video>')?.url).toContain("blob:");
  });

  it("returns no candidate when the page has no media", () => {
    expect(candidate("<main>Nothing to save</main>")).toBeNull();
  });
});
