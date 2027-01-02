// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve(null)) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));

import { useApp } from "../../app/store";
import { useEntitlementStore } from "../paywall/store";
import { PickerBar } from "./PickerBar";
import { usePicker } from "./pickerStore";

let host: HTMLDivElement;
let root: Root;

const unusable = (canWiden: boolean) => ({
  status: "unusable" as const,
  reason: "noStableSelector" as const,
  tag: "p",
  excerpt: "",
  canWiden,
  canNarrow: false,
  account: null,
});

beforeEach(async () => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  useApp.setState({ sheet: "none" });
  useEntitlementStore.setState({ status: "free" });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  await act(async () => root.render(createElement(PickerBar)));
});

afterEach(async () => {
  await act(async () => root.unmount());
  usePicker.getState().end();
  host.remove();
});

describe("the picker bar", () => {
  it("suggests Larger only when Larger can be pressed", async () => {
    await act(async () => usePicker.setState({ reading: unusable(true) }));
    expect(host.textContent).toContain("picker.noStable");
    await act(async () => usePicker.setState({ reading: unusable(false) }));
    expect(host.textContent).toContain("picker.unpickable");
    expect(host.textContent).not.toContain("picker.noStable");
  });

  it("says before the pick that a new rule needs Pro, and steps aside for the paywall", async () => {
    await act(async () => usePicker.setState({ reading: { status: "waiting" }, recipeLimit: 3 }));
    expect(host.textContent).toContain("picker.needsPro");
    await act(async () => useApp.getState().openSheet("paywall"));
    expect(host.textContent).toBe("");
    await act(async () => useApp.getState().closeSheet());
    expect(host.textContent).toContain("picker.hint");
    await act(async () => useEntitlementStore.setState({ status: "pro" }));
    expect(host.textContent).not.toContain("picker.needsPro");
  });
});
