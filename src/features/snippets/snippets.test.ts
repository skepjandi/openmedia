// @vitest-environment jsdom

import { readFileSync } from "node:fs";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

type SnippetScript = (request: Record<string, unknown>) => { inserted: boolean } | undefined;

const SOURCE = readFileSync("src-tauri/src/snippets.js", "utf8");
const run = window.eval(SOURCE) as SnippetScript;

function typed(composing = false): Event {
  const event = new Event("input", { bubbles: true });
  Object.defineProperties(event, {
    inputType: { value: "insertText" },
    isComposing: { value: composing },
  });
  return event;
}

function insertInto(origin: string, text: string) {
  return run({ mode: "insert", origin, text });
}

function field<T extends HTMLElement>(element: T): T {
  document.body.append(element);
  element.focus();
  return element;
}

afterEach(() => {
  document.body.innerHTML = "";
});

describe("snippet insertion from page tools", () => {
  beforeEach(() => {
    document.body.innerHTML = "";
  });

  it("inserts into a text input and places the caret at {cursor}", () => {
    const input = field(document.createElement("input"));
    const answer = insertInto(location.origin, "Hi {cursor}!");
    expect(answer).toEqual({ inserted: true });
    expect(input.value).toBe("Hi !");
    expect(input.selectionStart).toBe(3);
  });

  it("expands {date} to the local calendar date", () => {
    const input = field(document.createElement("input"));
    insertInto(location.origin, "{date}");
    expect(input.value).toMatch(/^\d{4}-\d{2}-\d{2}$/);
  });

  it("inserts into a textarea", () => {
    const area = field(document.createElement("textarea"));
    expect(insertInto(location.origin, "Line")).toEqual({ inserted: true });
    expect(area.value).toBe("Line");
  });

  it("inserts into a contenteditable host", () => {
    const host = document.createElement("div");
    host.setAttribute("contenteditable", "true");
    host.tabIndex = 0;
    host.textContent = "Hi ";
    field(host);
    const text = host.firstChild;
    if (!(text instanceof Text)) throw new Error("expected a text node");
    const range = document.createRange();
    range.setStart(text, 3);
    range.collapse(true);
    const selection = window.getSelection();
    if (!selection) throw new Error("expected a selection");
    selection.removeAllRanges();
    selection.addRange(range);
    expect(insertInto(location.origin, "there")).toEqual({ inserted: true });
    expect(host.textContent).toBe("Hi there");
  });

  it.each([
    [
      "a password field",
      () => field(Object.assign(document.createElement("input"), { type: "password" })),
    ],
    [
      "a one-time-code field",
      () =>
        field(Object.assign(document.createElement("input"), { autocomplete: "one-time-code" })),
    ],
    [
      "a card number field",
      () => field(Object.assign(document.createElement("input"), { name: "cc-card-number" })),
    ],
    [
      "a read-only field",
      () => field(Object.assign(document.createElement("input"), { readOnly: true })),
    ],
  ])("refuses %s", (_label, make) => {
    const input = make();
    expect(insertInto(location.origin, "secret")).toEqual({ inserted: false });
    expect(input.value).toBe("");
  });

  it("refuses when the page origin is not the one the snippet was chosen for", () => {
    const input = field(document.createElement("input"));
    expect(insertInto("https://elsewhere.example", "Hi")).toEqual({ inserted: false });
    expect(input.value).toBe("");
  });
});

describe("typed triggers switched off", () => {
  it("attaches nothing when the global switch and the site override are both off", () => {
    run({
      triggers: [{ trigger: ";off", text: "Off" }],
      sites: {},
      global: false,
    });
    run({
      triggers: [{ trigger: ";off", text: "Off" }],
      sites: { localhost: false },
      global: true,
    });
    const input = field(document.createElement("input"));
    input.value = "hi ;off";
    input.setSelectionRange(7, 7);
    input.dispatchEvent(typed());
    expect(input.value).toBe("hi ;off");
  });
});

describe("typed triggers switched on for this site", () => {
  beforeEach(() => {
    run({
      triggers: [
        { trigger: ";sig", text: "Thanks, Ana" },
        { trigger: ";s", text: "short" },
      ],
      sites: { localhost: true },
      global: false,
    });
  });

  it("expands a trigger at the start of a field or after whitespace", () => {
    const input = field(document.createElement("input"));
    input.value = "hi ;sig";
    input.setSelectionRange(7, 7);
    input.dispatchEvent(typed());
    expect(input.value).toBe("hi Thanks, Ana");
  });

  it("prefers the longest matching trigger", () => {
    const input = field(document.createElement("input"));
    input.value = ";sig";
    input.setSelectionRange(4, 4);
    input.dispatchEvent(typed());
    expect(input.value).toBe("Thanks, Ana");
  });

  it("does not expand inside a word", () => {
    const input = field(document.createElement("input"));
    input.value = "abc;sig";
    input.setSelectionRange(7, 7);
    input.dispatchEvent(typed());
    expect(input.value).toBe("abc;sig");
  });

  it("waits for IME composition to finish", () => {
    const input = field(document.createElement("input"));
    input.value = ";sig";
    input.setSelectionRange(4, 4);
    input.dispatchEvent(typed(true));
    expect(input.value).toBe(";sig");
  });

  it("never expands in a password field", () => {
    const input = field(Object.assign(document.createElement("input"), { type: "password" }));
    input.value = ";sig";
    input.setSelectionRange(4, 4);
    input.dispatchEvent(typed());
    expect(input.value).toBe(";sig");
  });
});

describe("insertion after the reader left the field", () => {
  beforeEach(() => {
    // No triggers at all: remembering the field does not depend on them.
    run({ triggers: [], sites: {}, global: false });
  });

  afterEach(() => {
    window.history.replaceState(null, "", "/");
  });

  function left<T extends HTMLElement>(element: T): T {
    field(element);
    element.blur();
    return element;
  }

  it("inserts into the field focused last, at its caret", () => {
    const input = field(document.createElement("input"));
    input.value = "ab";
    input.setSelectionRange(1, 1);
    input.blur();
    expect(insertInto(location.origin, "X")).toEqual({ inserted: true });
    expect(input.value).toBe("aXb");
    expect(input.selectionStart).toBe(2);
  });

  it("keeps the caret of a rich field", () => {
    const host = document.createElement("div");
    host.setAttribute("contenteditable", "true");
    host.tabIndex = 0;
    host.textContent = "Hi !";
    field(host);
    window.getSelection()?.collapse(host.firstChild, 3);
    host.blur();
    window.getSelection()?.removeAllRanges();
    expect(insertInto(location.origin, "there")).toEqual({ inserted: true });
    expect(host.textContent).toBe("Hi there!");
  });

  it("still serves after the reader pressed a button", () => {
    const input = left(document.createElement("input"));
    field(document.createElement("button"));
    expect(insertInto(location.origin, "Hi")).toEqual({ inserted: true });
    expect(input.value).toBe("Hi");
  });

  it("does not write elsewhere while the reader is in a password field", () => {
    const input = left(document.createElement("input"));
    const password = field(Object.assign(document.createElement("input"), { type: "password" }));
    expect(insertInto(location.origin, "Hi")).toEqual({ inserted: false });
    expect([input.value, password.value]).toEqual(["", ""]);
  });

  it.each<[string, (input: HTMLInputElement) => void]>([
    ["was removed", (input) => input.remove()],
    ["became a password field", (input) => (input.type = "password")],
    ["became read-only", (input) => (input.readOnly = true)],
    ["was disabled", (input) => (input.disabled = true)],
    ["became a card field", (input) => (input.autocomplete = "cc-number")],
    ["was hidden", (input) => (input.style.display = "none")],
    ["is inside a hidden part", () => (document.body.hidden = true)],
    ["belongs to a page left behind", () => window.history.pushState(null, "", "/next")],
    ["was remembered before the page was left", () => window.dispatchEvent(new Event("pagehide"))],
  ])("inserts nothing once the field %s", (_label, change) => {
    const input = left(document.createElement("input"));
    change(input);
    expect(insertInto(location.origin, "Hi")).toEqual({ inserted: false });
    expect(input.value).toBe("");
    document.body.hidden = false;
  });
});
