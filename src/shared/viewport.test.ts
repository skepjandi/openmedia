// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { useInsets, useViewport } from "./viewport";

let laidOut: () => void;
let height = 0;
let root: Root;
let host: HTMLElement;

function Probe() {
  return `${useViewport().width}x${useViewport().height} ${useInsets().bottom}`;
}

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true);
  host = document.body.appendChild(document.createElement("div"));
  root = createRoot(host);
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(callback: () => void) {
        laidOut = callback;
      }
      observe() {
        laidOut();
      }
      disconnect() {
        laidOut = () => undefined;
      }
    },
  );
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(() => height);
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(402);
});
afterEach(() => {
  document.body.replaceChildren();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it("takes the screen's real height although no resize event told of it", () => {
  height = 778;
  act(() => root.render(createElement(Probe)));
  expect(host.textContent).toBe("402x778 0");

  height = 874;
  act(() => laidOut());
  expect(host.textContent).toBe("402x874 0");

  act(() => root.unmount());
  expect(document.body.childElementCount).toBe(1);
});
