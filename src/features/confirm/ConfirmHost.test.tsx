// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { ConfirmHost } from "./ConfirmHost";
import { confirmAction, useConfirm } from "./confirmAction";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const labels = { confirmLabel: "Erase", cancelLabel: "Cancel" };

describe("confirmAction", () => {
  let host: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    host = document.createElement("div");
    document.body.append(host);
    root = createRoot(host);
    act(() => root.render(createElement(ConfirmHost)));
  });

  afterEach(() => {
    act(() => root.unmount());
    host.remove();
    useConfirm.setState({ request: null });
  });

  const button = (label: string) =>
    [...host.querySelectorAll("button")].find((item) => item.textContent === label);

  it("resolves true when the reader accepts and removes the dialog", async () => {
    let answer: boolean | undefined;
    const asked = confirmAction("Erase?\nThis cannot be undone.", labels).then((value) => {
      answer = value;
    });
    await act(async () => {});
    expect(host.querySelector("[role=alertdialog]")?.textContent).toContain(
      "This cannot be undone.",
    );
    await act(async () => button("Erase")?.click());
    await asked;
    expect(answer).toBe(true);
    expect(host.querySelector("[role=alertdialog]")).toBeNull();
  });

  it("resolves false when the reader cancels", async () => {
    const asked = confirmAction("Erase?", labels);
    await act(async () => {});
    await act(async () => button("Cancel")?.click());
    await expect(asked).resolves.toBe(false);
  });

  it("answers an earlier question no when a new one replaces it", async () => {
    const first = confirmAction("First?", labels);
    const second = confirmAction("Second?", labels);
    await expect(first).resolves.toBe(false);
    await act(async () => {});
    expect(host.querySelector("[role=alertdialog]")?.textContent).toContain("Second?");
    await act(async () => button("Erase")?.click());
    await expect(second).resolves.toBe(true);
  });
});
