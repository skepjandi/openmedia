// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));

import type { DesktopTabLayout } from "../desktop/tabLayout";
import { LayoutChoiceStep } from "./LayoutChoiceStep";

let host: HTMLDivElement;
let root: Root;

const renderStep = async (value: DesktopTabLayout, onChange = vi.fn()) => {
  await act(async () => root.render(createElement(LayoutChoiceStep, { value, onChange })));
  return onChange;
};

const radio = (label: string) => {
  const found = [...host.querySelectorAll<HTMLElement>('[role="radio"]')].find((el) =>
    el.textContent?.includes(label),
  );
  if (!found) throw new Error(`no layout labelled ${label}`);
  return found;
};

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

describe("the desktop layout choice", () => {
  it("offers the floating button, top bar and sidebar, with the current one checked", async () => {
    await renderStep("top");

    expect(radio("desktop.tabsOff").getAttribute("aria-checked")).toBe("false");
    expect(radio("desktop.tabsTop").getAttribute("aria-checked")).toBe("true");
    expect(radio("desktop.tabsSide").getAttribute("aria-checked")).toBe("false");
  });

  it("reports the layout the user picks", async () => {
    const onChange = await renderStep("off");

    act(() => radio("desktop.tabsSide").click());

    expect(onChange).toHaveBeenCalledWith("side");
  });
});
