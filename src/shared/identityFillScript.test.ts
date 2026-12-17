// @vitest-environment jsdom

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { evaluate, resetDocument, scriptSource } from "../test-support/injectedScript";

const SOURCE = scriptSource("identity_fill.js");
const ORIGIN = "http://localhost:3000";

interface Field {
  index: number;
  kind: string;
  label: string;
}

interface Pick {
  index: number;
  kind: string;
  value: string;
}

type Answer = { fields: Field[] } | { filled: number } | undefined;

type Run = (config: { mode: "detect" | "fill"; origin: string; picks: Pick[] }) => Answer;

function run(mode: "detect" | "fill", picks: Pick[] = [], origin = ORIGIN): Answer {
  return evaluate<Run>(SOURCE, { location: { origin: ORIGIN } })({ mode, origin, picks });
}

function detect(): Field[] {
  const answer = run("detect");
  return answer && "fields" in answer ? answer.fields : [];
}

function input(id: string): HTMLInputElement {
  return document.getElementById(id) as HTMLInputElement;
}

beforeEach(() => {
  // jsdom lays nothing out: every element is 100 x 20 unless the test marks it as collapsed.
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    const collapsed = this.hasAttribute("data-collapsed");
    return { width: collapsed ? 0 : 100, height: collapsed ? 0 : 20 } as DOMRect;
  });
});

afterEach(() => {
  vi.restoreAllMocks();
  resetDocument();
});

describe("identity fill script", () => {
  it("names the fields of a plain sign-up form by their labels and autocomplete tokens", () => {
    resetDocument(`
      <form>
        <label for="a">First name</label><input id="a" name="first">
        <label for="b">Last name</label><input id="b" name="last">
        <input id="c" type="email" name="contact">
        <input id="d" type="tel" name="contact_number">
        <input id="e" autocomplete="street-address" name="street">
        <input id="f" name="zip" placeholder="Postal code">
        <input id="g" autocomplete="country-name" name="ctry">
      </form>`);

    expect(detect().map(({ kind }) => kind)).toEqual([
      "firstName",
      "lastName",
      "email",
      "phone",
      "address1",
      "postal",
      "country",
    ]);
  });

  it("writes only the picked kinds into empty fields and reports how many it wrote", () => {
    resetDocument(`
      <form>
        <input id="first" name="firstName">
        <input id="email" type="email" name="email">
        <input id="prefilled" name="city" value="Keep me">
      </form>`);
    const fields = detect();
    const picks = fields.map(({ index, kind }) => ({ index, kind, value: `${kind}-value` }));

    expect(run("fill", picks)).toEqual({ filled: 2 });
    expect(input("first").value).toBe("firstName-value");
    expect(input("email").value).toBe("email-value");
    expect(input("prefilled").value).toBe("Keep me");
  });

  it("does not write a pick whose kind no longer matches the field", () => {
    resetDocument(`<form><input id="first" name="firstName"></form>`);
    const [field] = detect();

    expect(run("fill", [{ index: field.index, kind: "email", value: "ada@example.com" }])).toEqual({
      filled: 0,
    });
    expect(input("first").value).toBe("");
  });

  it("fills a confirm field with the same kind so it receives the same value", () => {
    resetDocument(`
      <form>
        <input id="email" type="email" name="email">
        <input id="confirm" name="confirm_email" placeholder="Confirm email">
      </form>`);
    const picks = detect().map(({ index, kind }) => ({ index, kind, value: "ada@example.com" }));

    run("fill", picks);
    expect(input("email").value).toBe("ada@example.com");
    expect(input("confirm").value).toBe("ada@example.com");
  });

  it("never classifies password, card, one-time-code, captcha or hidden fields", () => {
    resetDocument(`
      <form>
        <input id="pw" type="password" name="password">
        <input id="card" autocomplete="cc-number" name="number">
        <input id="otp" autocomplete="one-time-code" name="code">
        <input id="cvv" name="cvv">
        <input id="captcha" name="captcha">
        <input id="iban" name="iban">
        <input id="hidden" type="hidden" name="email">
        <input id="off" name="email" disabled>
        <input id="ro" name="postal" readonly>
        <input id="collapsed" name="email" data-collapsed>
      </form>`);

    expect(detect()).toEqual([]);
  });

  it("limits detection to the form that holds the focused field", () => {
    resetDocument(`
      <form id="signup"><input id="signup-first" name="firstName"></form>
      <form id="other"><input id="other-first" name="firstName"></form>`);
    input("signup-first").focus();

    expect(detect().map(({ label }) => label)).toEqual(["firstName"]);
    const answer = run("detect");
    expect(answer && "fields" in answer ? answer.fields : []).toHaveLength(1);
    expect(document.activeElement).toBe(input("signup-first"));
  });

  it("refuses to run for an origin other than the one the page is on", () => {
    resetDocument(`<form><input id="first" name="firstName"></form>`);

    expect(run("detect", [], "https://elsewhere.example")).toBeUndefined();
    expect(
      run("fill", [{ index: 0, kind: "firstName", value: "Ada" }], "https://elsewhere.example"),
    ).toBeUndefined();
    expect(input("first").value).toBe("");
  });

  it("writes through the native setter so a React-controlled field sees the change", () => {
    resetDocument(`<form><input id="first" name="firstName"></form>`);
    const native = Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value",
    ) as PropertyDescriptor;
    const element = input("first");
    // React keeps its own record of the last value it rendered and compares it on each input event.
    let rendered = "";
    Object.defineProperty(element, "value", {
      configurable: true,
      get: () => native.get?.call(element),
      set(value: string) {
        rendered = value;
        native.set?.call(element, value);
      },
    });
    let sawChange = false;
    element.addEventListener("input", () => {
      sawChange = native.get?.call(element) !== rendered;
    });

    run("fill", [{ index: 0, kind: "firstName", value: "Ada" }]);

    expect(native.get?.call(element)).toBe("Ada");
    expect(sawChange).toBe(true);
  });
});
