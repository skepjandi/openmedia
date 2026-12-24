// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve({})) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));

import { useApp } from "../../app/store";
import { ProfilesScreen } from "./ProfilesScreen";

let host: HTMLDivElement;
let root: Root;
const createProfile = vi.fn();

const button = (label: string) =>
  [...document.querySelectorAll("button")].find((item) => item.textContent?.trim() === label);

beforeEach(async () => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  Element.prototype.scrollTo = () => undefined;
  window.matchMedia = vi.fn().mockReturnValue({
    matches: false,
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
  });
  useApp.setState({
    sheet: "profiles",
    profiles: { active: "p1", profiles: [{ id: "p1", name: "Home" }], proxySupported: false },
    createProfile,
  });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  await act(async () => root.render(createElement(ProfilesScreen)));
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
  useApp.setState({ sheet: "none", profiles: null });
});

it("makes one profile when Create is tapped twice", async () => {
  createProfile.mockImplementation(() => new Promise(() => undefined));
  act(() => button("profiles.new")?.click());
  const name = document.querySelector<HTMLInputElement>('input[aria-label="profiles.nameLabel"]');
  act(() => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(name, "Work");
    name?.dispatchEvent(new Event("input", { bubbles: true }));
  });
  act(() => button("profiles.create")?.click());
  act(() => button("profiles.create")?.click());
  expect(createProfile).toHaveBeenCalledTimes(1);
});
