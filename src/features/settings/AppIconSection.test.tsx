// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AppIconView } from "./appIcons";

const api = vi.hoisted(() => ({ get: vi.fn(), set: vi.fn() }));
const platform = vi.hoisted(() => ({ phone: true }));

vi.mock("./appIcons", async (original) => ({
  ...(await original<typeof import("./appIcons")>()),
  appIcon: api,
}));
vi.mock("../../shared/platform", async (original) => ({
  ...(await original<typeof import("../../shared/platform")>()),
  isIos: () => platform.phone,
  isAndroid: () => false,
}));

import { useApp } from "../../app/store";
import { useEntitlementStore } from "../paywall/store";
import { AppIconSection } from "./AppIconSection";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const view = (current: string | null, supported = true): AppIconView => ({ supported, current });
const flush = () => act(async () => undefined);

let root: Root;
let host: HTMLDivElement;
let openSheet: ReturnType<typeof vi.fn>;

const icon = (id: string) =>
  host.querySelector<HTMLButtonElement>(`[data-testid="settings.appIcon.${id}"]`);

const render = async () => {
  await act(async () => root.render(<AppIconSection />));
  await flush();
};

beforeEach(() => {
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  platform.phone = true;
  api.get.mockReset().mockResolvedValue(view(null));
  api.set.mockReset().mockImplementation((name: string | null) => Promise.resolve(view(name)));
  openSheet = vi.fn();
  useApp.setState({ openSheet } as never);
  useEntitlementStore.setState({ status: "pro" });
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

describe("AppIconSection", () => {
  it("shows nothing where the system cannot switch icons", async () => {
    api.get.mockResolvedValue(view(null, false));
    await render();
    expect(host.querySelector('[role="radiogroup"]')).toBeNull();
  });

  it("does not ask the system on a desktop", async () => {
    platform.phone = false;
    await render();
    expect(api.get).not.toHaveBeenCalled();
    expect(host.innerHTML).toBe("");
  });

  it("marks the icon in use and switches to another for a Pro user", async () => {
    api.get.mockResolvedValue(view("gold"));
    await render();
    expect(icon("gold")?.getAttribute("aria-checked")).toBe("true");
    expect(icon("default")?.getAttribute("aria-checked")).toBe("false");

    await act(async () => icon("neon")?.click());
    await flush();
    expect(api.set).toHaveBeenCalledWith("neon");
    expect(icon("neon")?.getAttribute("aria-checked")).toBe("true");
    expect(openSheet).not.toHaveBeenCalled();
  });

  it("sends a free user to the paywall instead of switching, but lets them go back to the default", async () => {
    useEntitlementStore.setState({ status: "free" });
    api.get.mockResolvedValue(view("gold"));
    await render();
    expect(icon("neon")?.getAttribute("aria-label")).toContain("(Pro)");

    await act(async () => icon("neon")?.click());
    expect(openSheet).toHaveBeenCalledWith("paywall");
    expect(api.set).not.toHaveBeenCalled();

    await act(async () => icon("default")?.click());
    await flush();
    expect(api.set).toHaveBeenCalledWith(null);
    expect(icon("default")?.getAttribute("aria-checked")).toBe("true");
  });

  it("opens the paywall when Rust refuses a Pro icon, and says so when the change fails", async () => {
    api.set.mockRejectedValueOnce("pro-required");
    await render();
    await act(async () => icon("rose")?.click());
    await flush();
    expect(openSheet).toHaveBeenCalledWith("paywall");
    expect(host.querySelector('[role="alert"]')).toBeNull();

    api.set.mockRejectedValueOnce("could not change the app icon");
    await act(async () => icon("rose")?.click());
    await flush();
    expect(host.querySelector('[role="alert"]')?.textContent).toBeTruthy();
    expect(icon("default")?.getAttribute("aria-checked")).toBe("true");
  });
});
