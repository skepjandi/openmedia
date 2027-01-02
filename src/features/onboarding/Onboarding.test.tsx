// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));

import { useApp } from "../../app/store";
import { useEntitlementStore } from "../paywall/store";
import { Onboarding } from "./Onboarding";

const ids = ["a", "b", "c", "d", "e", "f"];
const options = ids.map((id) => ({
  recipeId: id,
  name: `name-${id}`,
  summary: "",
  homepage: `https://${id}.example/`,
  tags: [],
  popularRank: null,
  isNew: false,
}));

let host: HTMLDivElement;
let root: Root;
const finishGuide = vi.fn(async () => undefined);

const click = (text: string) =>
  act(async () => {
    const button = Array.from(host.querySelectorAll("button")).find(
      (entry) => entry.textContent === text,
    );
    if (!button) throw new Error(`no button ${text}`);
    button.click();
  });
const boxes = () => Array.from(host.querySelectorAll<HTMLInputElement>('input[type="checkbox"]'));

/** Walks to the quick access step and ticks the first five sites. */
async function pickFive() {
  await act(async () => root.render(createElement(Onboarding)));
  while (boxes().length === 0) await click("onboarding.next");
  for (const box of boxes().slice(0, 5)) await act(async () => box.click());
}

async function finishWith(result: { needsPro: string[]; failed: string[] }) {
  invoke.mockImplementation(async (command: string) =>
    command === "onboarding_apply" ? { installed: [], ...result } : null,
  );
  await click("onboarding.next");
  await click("onboarding.next");
  await click("onboarding.start");
}

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  finishGuide.mockClear();
  invoke.mockReset();
  invoke.mockImplementation(async (command: string) =>
    command === "onboarding_options" ? { options, freeRecipeLimit: 3 } : null,
  );
  useApp.setState({
    onboardingOpen: true,
    desktop: false,
    finishGuide,
    loadSites: async () => undefined,
    reloadFavorites: async () => undefined,
    setSheetTools: async () => undefined,
  } as never);
  useEntitlementStore.setState({ status: "free" });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
});

describe("picking five sites in the guide", () => {
  it("tells a free reader the limit first, and afterwards which recipes need Pro", async () => {
    await pickFive();
    expect(host.textContent).toContain("onboarding.quickPlan");
    await finishWith({ needsPro: ["d", "e"], failed: [] });
    expect(invoke).toHaveBeenCalledWith("onboarding_apply", { recipeIds: ids.slice(0, 5) });
    expect(host.textContent).toContain("onboarding.needsPro");
    expect(host.textContent).not.toContain("onboarding.partial");
    expect(finishGuide).not.toHaveBeenCalled();
  });

  it("shows Pro no plan text and closes the guide", async () => {
    useEntitlementStore.setState({ status: "pro" });
    await pickFive();
    expect(host.textContent).not.toContain("onboarding.quickPlan");
    await finishWith({ needsPro: [], failed: [] });
    expect(finishGuide).toHaveBeenCalled();
  });

  it("says why a sixth pick is refused, until one is unticked", async () => {
    await pickFive();
    await act(async () => boxes()[5].click());
    expect(boxes()[5].checked).toBe(false);
    expect(host.textContent).toContain("onboarding.quickFull");
    await act(async () => boxes()[0].click());
    expect(host.textContent).not.toContain("onboarding.quickFull");
  });
});
