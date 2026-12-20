// @vitest-environment jsdom
import { act, useState } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { Section } from "./ui";

let host: HTMLDivElement;
let root: Root;

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
});

function Draft() {
  const [text, setText] = useState("");
  return (
    <input aria-label="draft" value={text} onChange={(event) => setText(event.target.value)} />
  );
}

const render = (props: { collapseId?: string; defaultOpen?: boolean }) =>
  act(async () =>
    root.render(
      <Section title="Lists" note="About lists" {...props}>
        list rows
      </Section>,
    ),
  );

const contentHidden = () => host.querySelector("section > div")?.hasAttribute("hidden") ?? false;

const toggle = () => host.querySelector<HTMLButtonElement>("button");

describe("collapsible section", () => {
  it("hides its rows and note when the title is pressed, and shows them again", async () => {
    await render({ collapseId: "test.toggle" });
    expect(toggle()?.getAttribute("aria-expanded")).toBe("true");
    expect(host.textContent).toContain("list rows");

    await act(async () => toggle()?.click());
    expect(toggle()?.getAttribute("aria-expanded")).toBe("false");
    expect(contentHidden()).toBe(true);

    await act(async () => toggle()?.click());
    expect(host.textContent).toContain("list rows");
  });

  it("starts closed when asked and keeps its state across remounts", async () => {
    await render({ collapseId: "test.closed", defaultOpen: false });
    expect(contentHidden()).toBe(true);
    await act(async () => toggle()?.click());

    await act(async () => root.render(null));
    await render({ collapseId: "test.closed", defaultOpen: false });
    expect(host.textContent).toContain("list rows");
  });

  it("is a plain block without a collapse id", async () => {
    await render({ defaultOpen: false });
    expect(toggle()).toBeNull();
    expect(host.textContent).toContain("list rows");
  });

  it("keeps what was typed inside while folded", async () => {
    await act(async () =>
      root.render(
        <Section title="Lists" collapseId="test.draft">
          <Draft />
        </Section>,
      ),
    );
    const input = () => host.querySelector<HTMLInputElement>("input");
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
    await act(async () => {
      setter?.call(input(), "half-made");
      input()?.dispatchEvent(new Event("input", { bubbles: true }));
    });

    await act(async () => toggle()?.click());
    expect(contentHidden()).toBe(true);
    await act(async () => toggle()?.click());
    expect(contentHidden()).toBe(false);
    expect(input()?.value).toBe("half-made");
  });
});
