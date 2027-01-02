// @vitest-environment jsdom
import { afterEach, expect, it, vi } from "vitest";
import { fitScreensAboveKeyboard, keyboardInsets } from "./keyboardFit";

afterEach(() => {
  vi.unstubAllGlobals();
  document.body.replaceChildren();
});

it("ignores a change of height too small to be a keyboard", () => {
  expect(keyboardInsets(874, { height: 840, offsetTop: 0 })).toBeNull();
});

it("keeps to the visible area when iOS has panned to the focused field", () => {
  expect(keyboardInsets(874, { height: 500, offsetTop: 0 })).toEqual({ top: 0, bottom: 374 });
  expect(keyboardInsets(874, { height: 500, offsetTop: 49 })).toEqual({ top: 49, bottom: 325 });
  expect(keyboardInsets(874, { height: 500, offsetTop: 400 })).toEqual({ top: 400, bottom: 0 });
});

it("marks the page while the keyboard is up and shows the field being typed in", () => {
  const viewport = Object.assign(new EventTarget(), { height: 874, offsetTop: 0 });
  vi.stubGlobal("visualViewport", viewport);
  vi.stubGlobal("innerHeight", 874);
  const screen = document.body.appendChild(document.createElement("div"));
  screen.className = "keyboard-fit";
  const field = screen.appendChild(document.createElement("textarea"));
  field.scrollIntoView = vi.fn();
  field.focus();
  const stop = fitScreensAboveKeyboard();
  expect(document.documentElement.hasAttribute("data-keyboard")).toBe(false);

  viewport.height = 500;
  viewport.dispatchEvent(new Event("resize"));
  expect(document.documentElement.style.getPropertyValue("--keyboard-bottom")).toBe("374px");
  expect(field.scrollIntoView).toHaveBeenCalledWith({ block: "nearest" });

  viewport.height = 874;
  viewport.dispatchEvent(new Event("resize"));
  expect(document.documentElement.hasAttribute("data-keyboard")).toBe(false);
  stop();
});
