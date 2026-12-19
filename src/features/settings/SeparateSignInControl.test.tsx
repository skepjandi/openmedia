// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { confirmAction } from "../confirm/confirmAction";
import { SeparateSignInControl } from "./SeparateSignInControl";

vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));
vi.mock("../confirm/confirmAction", () => ({ confirmAction: vi.fn() }));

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
  vi.clearAllMocks();
});

describe("separate sign-in switch", () => {
  it("enables without asking to erase data", async () => {
    const onChange = vi.fn();
    await act(async () =>
      root.render(createElement(SeparateSignInControl, { checked: false, onChange })),
    );

    const toggle = host.querySelector('[role="switch"]');
    expect(toggle?.getAttribute("aria-checked")).toBe("false");
    await act(async () => toggle?.dispatchEvent(new MouseEvent("click", { bubbles: true })));
    expect(confirmAction).not.toHaveBeenCalled();
    expect(onChange).toHaveBeenCalledExactlyOnceWith(true);
  });

  it("keeps the store when erase confirmation is declined", async () => {
    const onChange = vi.fn();
    vi.mocked(confirmAction).mockResolvedValue(false);
    await act(async () =>
      root.render(createElement(SeparateSignInControl, { checked: true, onChange })),
    );

    const toggle = host.querySelector('[role="switch"]');
    await act(async () => toggle?.dispatchEvent(new MouseEvent("click", { bubbles: true })));
    expect(confirmAction).toHaveBeenCalledExactlyOnceWith(
      "favorites.separateSignInEraseConfirm",
      expect.objectContaining({ danger: true }),
    );
    expect(onChange).not.toHaveBeenCalled();
  });

  it("turns off only after erase confirmation", async () => {
    const onChange = vi.fn();
    vi.mocked(confirmAction).mockResolvedValue(true);
    await act(async () =>
      root.render(createElement(SeparateSignInControl, { checked: true, onChange })),
    );

    const toggle = host.querySelector('[role="switch"]');
    await act(async () => toggle?.dispatchEvent(new MouseEvent("click", { bubbles: true })));
    expect(confirmAction).toHaveBeenCalledOnce();
    expect(onChange).toHaveBeenCalledExactlyOnceWith(false);
  });
});
