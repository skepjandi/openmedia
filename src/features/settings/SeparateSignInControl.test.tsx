// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { SeparateSignInControl } from "./SeparateSignInControl";

vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));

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
  vi.restoreAllMocks();
});

describe("separate sign-in switch", () => {
  it("enables without asking to erase data", async () => {
    const onChange = vi.fn();
    const confirm = vi.spyOn(window, "confirm");
    await act(async () =>
      root.render(createElement(SeparateSignInControl, { checked: false, onChange })),
    );

    const toggle = host.querySelector('[role="switch"]');
    expect(toggle?.getAttribute("aria-checked")).toBe("false");
    await act(async () => toggle?.dispatchEvent(new MouseEvent("click", { bubbles: true })));
    expect(confirm).not.toHaveBeenCalled();
    expect(onChange).toHaveBeenCalledExactlyOnceWith(true);
  });

  it("keeps the store when erase confirmation is declined", async () => {
    const onChange = vi.fn();
    vi.spyOn(window, "confirm").mockReturnValue(false);
    await act(async () =>
      root.render(createElement(SeparateSignInControl, { checked: true, onChange })),
    );

    const toggle = host.querySelector('[role="switch"]');
    await act(async () => toggle?.dispatchEvent(new MouseEvent("click", { bubbles: true })));
    expect(window.confirm).toHaveBeenCalledExactlyOnceWith("favorites.separateSignInEraseConfirm");
    expect(onChange).not.toHaveBeenCalled();
  });

  it("turns off only after erase confirmation", async () => {
    const onChange = vi.fn();
    vi.spyOn(window, "confirm").mockReturnValue(true);
    await act(async () =>
      root.render(createElement(SeparateSignInControl, { checked: true, onChange })),
    );

    const toggle = host.querySelector('[role="switch"]');
    await act(async () => toggle?.dispatchEvent(new MouseEvent("click", { bubbles: true })));
    expect(window.confirm).toHaveBeenCalledOnce();
    expect(onChange).toHaveBeenCalledExactlyOnceWith(false);
  });
});
