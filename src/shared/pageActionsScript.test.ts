// @vitest-environment jsdom

import { beforeEach, describe, expect, it, vi } from "vitest";
import { evaluate, resetDocument, scriptSource } from "../test-support/injectedScript";

const SCRIPT = scriptSource("ai/page_actions.js");

interface ActionResult {
  ok: boolean;
  reason: string | null;
}

function run(request: Record<string, unknown>): ActionResult {
  return JSON.parse(evaluate<string>(`(${SCRIPT})(${JSON.stringify(request)})`)) as ActionResult;
}

function expectedTarget(id: string): Record<string, unknown> {
  const el =
    document.getElementById(id) ??
    Array.from(document.body.children).find((child) => child.textContent?.trim() === id);
  if (!(el instanceof HTMLElement)) throw new Error(`missing target ${id}`);
  const tag = el.localName;
  const inputType =
    tag === "button"
      ? (el as HTMLButtonElement).type
      : tag === "input"
        ? (el as HTMLInputElement).type
        : ["textarea", "select"].includes(tag)
          ? tag
          : null;
  const href =
    el instanceof HTMLAnchorElement
      ? new URL(el.href).origin === location.origin
        ? new URL(el.href).pathname.slice(0, 80)
        : `//${new URL(el.href).hostname.slice(0, 80)}`
      : null;
  return {
    tag,
    selectorRef: `om-${Array.from(document.body.children).indexOf(el) + 1}`,
    role: el.getAttribute("role"),
    label: el.getAttribute("aria-label"),
    id: el.id || null,
    text: el.textContent?.trim() || null,
    href,
    inputType,
    autocomplete: el.getAttribute("autocomplete"),
    disabled: Boolean((el as HTMLInputElement).disabled || (el as HTMLInputElement).readOnly),
    editable: Boolean(el.isContentEditable),
  };
}

beforeEach(() => {
  resetDocument(
    '<button id="safe" type="button">Continue</button><button id="submit">Send</button><input id="ordinary"><input id="otp" autocomplete="one-time-code"><a href="https://outside.test/path">Offsite</a>',
  );
  vi.spyOn(Element.prototype, "getClientRects").mockReturnValue([{}] as unknown as DOMRectList);
});

describe("approved page action runner", () => {
  it("runs only the exact clicked target and types into a non-sensitive field", () => {
    const click = vi.fn();
    document.querySelector("#safe")?.addEventListener("click", click);
    const origin = location.origin;
    expect(
      run({ kind: "click", selectorRef: "om-1", origin, expectedTarget: expectedTarget("safe") })
        .ok,
    ).toBe(true);
    expect(click).toHaveBeenCalledTimes(1);
    expect(
      run({
        kind: "type",
        selectorRef: "om-3",
        text: "hello",
        origin,
        expectedTarget: expectedTarget("ordinary"),
      }).ok,
    ).toBe(true);
    expect((document.querySelector("#ordinary") as HTMLInputElement).value).toBe("hello");
  });

  it("refuses sensitive fields, submit controls, off-site navigation and stale origins", () => {
    const origin = location.origin;
    expect(
      run({
        kind: "type",
        selectorRef: "om-4",
        text: "123456",
        origin,
        expectedTarget: expectedTarget("otp"),
      }).ok,
    ).toBe(false);
    expect(
      run({ kind: "click", selectorRef: "om-2", origin, expectedTarget: expectedTarget("submit") })
        .ok,
    ).toBe(false);
    expect(
      run({ kind: "click", selectorRef: "om-5", origin, expectedTarget: expectedTarget("Offsite") })
        .ok,
    ).toBe(false);
    expect(
      run({
        kind: "click",
        selectorRef: "om-1",
        origin: "https://other.test",
        expectedTarget: expectedTarget("safe"),
      }).ok,
    ).toBe(false);
  });

  it("bounds scrolling to one viewport-sized step", () => {
    vi.spyOn(window, "scrollBy").mockImplementation(() => undefined);
    expect(run({ kind: "scroll", direction: "down", origin: location.origin }).ok).toBe(true);
    expect(window.scrollBy).toHaveBeenCalledWith({ top: 600, behavior: "instant" });
    expect(run({ kind: "scroll", direction: "left", origin: location.origin }).ok).toBe(false);
  });
});
