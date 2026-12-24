// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { swallowRestOfTap } from "./restOfTap";

let button: HTMLButtonElement;
let other: HTMLButtonElement;
let pressed: ReturnType<typeof vi.fn<() => void>>;

const fire = (target: Element, type: string) =>
  target.dispatchEvent(new MouseEvent(type, { bubbles: true, cancelable: true }));

beforeEach(() => {
  button = document.body.appendChild(document.createElement("button"));
  other = document.body.appendChild(document.createElement("button"));
  pressed = vi.fn<() => void>();
  other.addEventListener("click", pressed);
});

afterEach(() => {
  fire(other, "pointerdown");
  document.body.replaceChildren();
});

it("drops the tap's own press and click on what opened under the finger", () => {
  swallowRestOfTap(button);
  expect(fire(other, "mousedown")).toBe(false);
  fire(other, "mouseup");
  expect(fire(other, "click")).toBe(false);
  expect(pressed).not.toHaveBeenCalled();
});

it("lets the next tap through, whether or not the first one had anything left", () => {
  swallowRestOfTap(button);
  fire(other, "pointerdown");
  expect(fire(other, "mousedown")).toBe(true);
  fire(other, "click");
  expect(pressed).toHaveBeenCalledOnce();

  swallowRestOfTap(button);
  fire(other, "click");
  fire(other, "click");
  expect(pressed).toHaveBeenCalledTimes(2);
});

it("leaves the button's own events alone", () => {
  swallowRestOfTap(button);
  expect(fire(button, "mousedown")).toBe(true);
  expect(fire(button, "click")).toBe(true);
});
