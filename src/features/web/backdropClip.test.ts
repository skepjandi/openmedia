import { expect, it } from "vitest";
import type { Rect } from "../../shared/ipc";
import { backdropClip } from "./backdropClip";

const page: Rect = { x: 0, y: 40, width: 1100, height: 750 };
const button: Rect = { x: 1016, y: 355, width: 72, height: 72 };

it("cuts the control's hole out of the picture", () => {
  expect(backdropClip(page, [button])).toBe(
    'path(evenodd, "M0 0H1100V750H0ZM1016 315H1088V387H1016Z")',
  );
});

it("leaves the picture whole when no control lies on the page", () => {
  const titleBar: Rect = { x: 0, y: 0, width: 1100, height: 40 };
  expect(backdropClip(page, [titleBar])).toBeUndefined();
});

it("keeps only the part of a control that lies on the page", () => {
  const peek: Rect = { x: 1090, y: 355, width: 30, height: 72 };
  expect(backdropClip(page, [peek])).toBe(
    'path(evenodd, "M0 0H1100V750H0ZM1090 315H1100V387H1090Z")',
  );
});

it("merges controls that overlap, so the overlap is not shown again", () => {
  const near: Rect = { x: 1060, y: 380, width: 72, height: 72 };
  expect(backdropClip(page, [button, near])).toBe(
    'path(evenodd, "M0 0H1100V750H0ZM1016 315H1100V412H1016Z")',
  );
});
