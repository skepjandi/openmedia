// @vitest-environment jsdom

import { readFileSync } from "node:fs";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

const SOURCE = readFileSync("src-tauri/src/rewrite.js", "utf8");

interface Reading {
  origin: string;
  scope: "selection" | "field";
  editable: boolean;
  sensitive: boolean;
  text: string;
}
interface Plan {
  origin: string;
  scope: "selection" | "field";
  original: string;
  result: string;
}
type Script = (
  request: { mode: "read" } | { mode: "write"; plan: Plan },
) => Reading | null | { outcome: string };

const script = window.eval(SOURCE) as Script;
const read = (): Reading | null => script({ mode: "read" }) as Reading | null;
const write = (plan: Plan) => script({ mode: "write", plan }) as { outcome: string };

/** jsdom has no contenteditable or innerText support, so the test marks the element itself. */
function contentEditable(html: string): HTMLDivElement {
  document.body.innerHTML = `<div id="ce" contenteditable="true" tabindex="0">${html}</div>`;
  const div = document.getElementById("ce") as HTMLDivElement;
  Object.defineProperty(div, "isContentEditable", { configurable: true, value: true });
  return div;
}

function selectText(node: Node, start: number, end: number) {
  const range = document.createRange();
  range.setStart(node, start);
  range.setEnd(node, end);
  const selection = window.getSelection();
  selection?.removeAllRanges();
  selection?.addRange(range);
}

afterEach(() => {
  window.getSelection()?.removeAllRanges();
  document.body.innerHTML = "";
});

beforeEach(() => {
  document.body.innerHTML = "";
});

describe("reading the focused field or page selection", () => {
  it("reads the selected range of a text input", () => {
    document.body.innerHTML = `<input id="a" value="hello world">`;
    const input = document.getElementById("a") as HTMLInputElement;
    input.focus();
    input.setSelectionRange(6, 11);

    expect(read()).toEqual({
      origin: location.origin,
      scope: "selection",
      editable: true,
      sensitive: false,
      text: "world",
    });
  });

  it("reads the whole textarea when nothing is selected", () => {
    document.body.innerHTML = `<textarea id="t">one\ntwo</textarea>`;
    const area = document.getElementById("t") as HTMLTextAreaElement;
    area.focus();
    area.setSelectionRange(0, 0);

    expect(read()).toMatchObject({ scope: "field", editable: true, text: "one\ntwo" });
  });

  it("returns nothing for a blank field with no selection", () => {
    document.body.innerHTML = `<input id="a" value="   ">`;
    (document.getElementById("a") as HTMLInputElement).focus();

    expect(read()).toBeNull();
  });

  it("flags password fields as sensitive so they can be refused", () => {
    document.body.innerHTML = `<input id="p" type="password" value="secret">`;
    (document.getElementById("p") as HTMLInputElement).focus();

    expect(read()).toMatchObject({ editable: true, sensitive: true });
  });

  it("reads a contenteditable selection and marks it editable", () => {
    const div = contentEditable("draft text");
    div.focus();
    selectText(div.firstChild as Node, 0, 5);

    expect(read()).toMatchObject({ scope: "selection", editable: true, text: "draft" });
  });

  it("reads a page selection outside any field as read-only", () => {
    document.body.innerHTML = `<p id="p">Some article text</p>`;
    selectText(document.getElementById("p")?.firstChild as Node, 0, 4);

    expect(read()).toEqual({
      origin: location.origin,
      scope: "selection",
      editable: false,
      sensitive: false,
      text: "Some",
    });
  });
});

describe("writing the result back", () => {
  it("replaces only the selected range of a text input", () => {
    document.body.innerHTML = `<input id="a" value="hello world">`;
    const input = document.getElementById("a") as HTMLInputElement;
    input.focus();
    input.setSelectionRange(6, 11);

    const outcome = write({
      origin: location.origin,
      scope: "selection",
      original: "world",
      result: "there",
    });

    expect(outcome).toEqual({ outcome: "written" });
    expect(input.value).toBe("hello there");
  });

  it("replaces the whole textarea for a field-scope plan", () => {
    document.body.innerHTML = `<textarea id="t">one\ntwo</textarea>`;
    const area = document.getElementById("t") as HTMLTextAreaElement;
    area.focus();

    const outcome = write({
      origin: location.origin,
      scope: "field",
      original: "one\ntwo",
      result: "uno\ndos",
    });

    expect(outcome).toEqual({ outcome: "written" });
    expect(area.value).toBe("uno\ndos");
  });

  it("keeps a single-line input single-line", () => {
    document.body.innerHTML = `<input id="a" value="x">`;
    const input = document.getElementById("a") as HTMLInputElement;
    input.focus();

    write({ origin: location.origin, scope: "field", original: "x", result: "a\nb" });

    expect(input.value).toBe("a b");
  });

  it("replaces the text of a contenteditable field", () => {
    const div = contentEditable("draft");
    div.focus();

    const outcome = write({
      origin: location.origin,
      scope: "field",
      original: "draft",
      result: "final",
    });

    expect(outcome).toEqual({ outcome: "written" });
    expect(div.textContent).toBe("final");
  });

  it("refuses to overwrite text that changed since the read", () => {
    document.body.innerHTML = `<input id="a" value="hello world">`;
    const input = document.getElementById("a") as HTMLInputElement;
    input.focus();

    const outcome = write({
      origin: location.origin,
      scope: "field",
      original: "hello",
      result: "hi",
    });

    expect(outcome).toEqual({ outcome: "changed" });
    expect(input.value).toBe("hello world");
  });

  it("reports moved when the origin differs from the read", () => {
    document.body.innerHTML = `<input id="a" value="x">`;
    (document.getElementById("a") as HTMLInputElement).focus();

    expect(
      write({ origin: "https://elsewhere.example", scope: "field", original: "x", result: "y" }),
    ).toEqual({ outcome: "moved" });
  });

  it("reports moved when no editable field has focus", () => {
    document.body.innerHTML = `<p>No field here</p>`;

    expect(write({ origin: location.origin, scope: "field", original: "x", result: "y" })).toEqual({
      outcome: "moved",
    });
  });

  it("never writes into a sensitive field", () => {
    document.body.innerHTML = `<input id="p" type="password" value="secret">`;
    const input = document.getElementById("p") as HTMLInputElement;
    input.focus();

    const outcome = write({
      origin: location.origin,
      scope: "field",
      original: "secret",
      result: "changed",
    });

    expect(outcome).toEqual({ outcome: "unsupported" });
    expect(input.value).toBe("secret");
  });
});
