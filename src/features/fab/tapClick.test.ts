// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { onTapClick } from "./tapClick";

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

it("acts within the tap's click, once", () => {
  const button = document.createElement("button");
  const act = vi.fn<() => void>();
  onTapClick(button, act);
  expect(act).not.toHaveBeenCalled();

  button.click();
  expect(act).toHaveBeenCalledOnce();

  button.click();
  vi.runAllTimers();
  expect(act).toHaveBeenCalledOnce();
});

it("still acts when the tap brings no click, once", () => {
  const button = document.createElement("button");
  const act = vi.fn<() => void>();
  onTapClick(button, act);

  vi.runAllTimers();
  button.click();
  expect(act).toHaveBeenCalledOnce();
});
