// @vitest-environment jsdom

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { evaluate, resetDocument, scriptSource } from "../test-support/injectedScript";

const SOURCE = scriptSource("fill.js");

interface Outcome {
  user: boolean;
  password: boolean;
  origin: boolean;
}

type Fill = (origin: string, username: string, password: string) => Outcome;

const ORIGIN = "http://localhost:3000";
const USERNAME = "reader-sentinel";
const PASSWORD = "pw-sentinel";

function fill(username = USERNAME, password = PASSWORD, origin = ORIGIN): Outcome {
  return evaluate<Fill>(SOURCE)(origin, username, password);
}

function field(id: string): HTMLInputElement {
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

describe("fill script: a login form", () => {
  beforeEach(() => {
    resetDocument(`
      <form id="login-form">
        <input id="user" type="email">
        <input id="pass" type="password">
        <button id="go" type="submit">Sign in</button>
      </form>`);
  });

  it("fills the username before the password field and the password, and says only which", () => {
    const outcome = fill();
    expect(outcome).toEqual({ user: true, password: true, origin: true });
    expect(field("user").value).toBe(USERNAME);
    expect(field("pass").value).toBe(PASSWORD);
    expect(JSON.stringify(outcome)).not.toContain("sentinel");
  });

  it("tells the page about the change the way typing does, so frameworks keep their state", () => {
    const seen: string[] = [];
    for (const type of ["input", "change"]) {
      field("pass").addEventListener(type, (event) => {
        seen.push(`${event.type}:${String(event.bubbles)}`);
      });
    }
    fill();
    expect(seen).toEqual(["input:true", "change:true"]);
  });

  it("writes through the browser's own setter, so a page that wraps the field's value cannot observe it first", () => {
    const hooked = vi.fn();
    Object.defineProperty(field("pass"), "value", {
      configurable: true,
      set: hooked,
      get: () => "",
    });
    fill();
    expect(hooked).not.toHaveBeenCalled();
    const native = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.get;
    expect(native?.call(field("pass"))).toBe(PASSWORD);
  });

  it("never clicks, submits or navigates", () => {
    const submitted = vi.fn((event: Event) => event.preventDefault());
    const clicked = vi.fn();
    field("login-form").addEventListener("submit", submitted);
    field("go").addEventListener("click", clicked);
    fill();
    expect(submitted).not.toHaveBeenCalled();
    expect(clicked).not.toHaveBeenCalled();
  });

  it("does nothing unless the page is still on the origin the login was checked against", () => {
    const outcome = fill(USERNAME, PASSWORD, "https://other.example");
    expect(outcome).toEqual({ user: false, password: false, origin: false });
    expect(field("user").value).toBe("");
    expect(field("pass").value).toBe("");
  });

  it("does not write an empty username or password over what the page holds", () => {
    field("user").value = "kept-name";
    field("pass").value = "kept-pass";
    expect(fill("", "")).toEqual({ user: false, password: false, origin: true });
    expect(field("user").value).toBe("kept-name");
    expect(field("pass").value).toBe("kept-pass");
  });
});

describe("fill script: choosing the fields", () => {
  it("ignores hidden, collapsed, disabled and read-only password fields, honeypots included", () => {
    resetDocument(`
      <form id="f">
        <input id="trap-name" type="text" style="display:none">
        <input id="trap-pass-1" type="password" style="visibility:hidden">
        <input id="trap-pass-2" type="password" data-collapsed>
        <input id="trap-pass-3" type="password" disabled>
        <input id="trap-pass-4" type="password" readonly>
        <input id="user" type="text">
        <input id="pass" type="password">
      </form>`);
    expect(fill()).toEqual({ user: true, password: true, origin: true });
    for (const id of ["trap-name", "trap-pass-1", "trap-pass-2", "trap-pass-3", "trap-pass-4"]) {
      expect(field(id).value).toBe("");
    }
    expect(field("user").value).toBe(USERNAME);
  });

  it("takes the username from the password field's own form, not from another form on the page", () => {
    resetDocument(`
      <form id="newsletter"><input id="news-email" type="email"></form>
      <form id="login">
        <input id="search-like" type="search">
        <input id="user" type="text">
        <input id="pass" type="password">
        <input id="after" type="text">
      </form>`);
    fill();
    expect(field("user").value).toBe(USERNAME);
    for (const id of ["news-email", "search-like", "after"]) expect(field(id).value).toBe("");
  });

  it("fills the username alone on the first step of a two-step login, but not when it is ambiguous", () => {
    resetDocument('<form><input id="only" type="email"></form>');
    expect(fill()).toEqual({ user: true, password: false, origin: true });
    expect(field("only").value).toBe(USERNAME);

    resetDocument('<input id="one" type="text"><input id="two" type="text">');
    expect(fill()).toEqual({ user: false, password: false, origin: true });
    expect(field("one").value).toBe("");
    expect(field("two").value).toBe("");
  });

  it("finds nothing on a page without a login", () => {
    resetDocument("<p>Welcome</p>");
    expect(fill()).toEqual({ user: false, password: false, origin: true });
  });
});

describe("fill script: frames", () => {
  function framed(inner: string) {
    resetDocument('<iframe id="widget"></iframe>');
    const frame = document.getElementById("widget") as HTMLIFrameElement;
    const inside = frame.contentDocument;
    if (!inside) throw new Error("jsdom frame has no document");
    inside.body.innerHTML = inner;
    return inside;
  }

  it("leaves a login field inside a frame of another origin alone", () => {
    const inside = framed(
      '<input id="inner-user" type="text"><input id="inner-pass" type="password">',
    );
    expect(fill()).toEqual({ user: false, password: false, origin: true });
    expect((inside.getElementById("inner-pass") as HTMLInputElement).value).toBe("");
  });

  it("skips a frame it is not allowed to read and still fills the page itself", () => {
    resetDocument(`
      <iframe id="foreign"></iframe>
      <form><input id="user" type="text"><input id="pass" type="password"></form>`);
    Object.defineProperty(document.getElementById("foreign"), "contentDocument", {
      get() {
        throw new DOMException("Blocked a frame", "SecurityError");
      },
    });
    expect(fill()).toEqual({ user: true, password: true, origin: true });
  });
});
