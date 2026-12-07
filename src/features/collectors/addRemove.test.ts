// @vitest-environment jsdom
import { createElement, act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  list: vi.fn(),
  get: vi.fn(),
  add: vi.fn(),
  remove: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve(null)) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({
  useT: () => (key: string, values?: Record<string, unknown>) =>
    values?.name ? `${key} ${String(values.name)}` : key,
}));
vi.mock("./ipc", () => ({
  collectors: {
    list: mocks.list,
    get: mocks.get,
    add: mocks.add,
    remove: mocks.remove,
    onChanged: () => Promise.resolve(() => undefined),
    onProgress: () => Promise.resolve(() => undefined),
  },
}));

import { useApp } from "../../app/store";
import { CollectorLibraryScreen } from "./CollectorLibraryScreen";
import { CollectorsScreen } from "./CollectorsScreen";

const collector = (id: string, origin: "official" | "local", added: boolean) => ({
  id,
  name: `name-${id}`,
  origin,
  added,
  enabled: false,
  tags: [],
  summary: "",
  intervalMinutes: 1440,
  lastRun: null,
  itemCount: 0,
  running: false,
  paused: false,
  failures: 0,
  lastError: null,
  lastStatus: null,
  maxRequests: 10,
});

let host: HTMLDivElement;
let root: Root;

const render = async (element: ReturnType<typeof createElement>) => {
  await act(async () => root.render(element));
  await act(async () => {});
};
const buttons = () => Array.from(host.querySelectorAll<HTMLButtonElement>("button"));
const buttonNamed = (text: string) =>
  buttons().find((button) => button.textContent?.includes(text));

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  (Element.prototype as { scrollTo?: () => void }).scrollTo = () => undefined;
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  mocks.list.mockResolvedValue([
    collector("lib-added", "official", true),
    collector("lib-new", "official", false),
    collector("mine", "local", true),
  ]);
  mocks.add.mockResolvedValue(null);
  mocks.remove.mockResolvedValue(null);
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
  document.body.replaceChildren();
  vi.clearAllMocks();
});

describe("My collectors", () => {
  beforeEach(() => useApp.setState({ sheet: "collectors" }));

  it("lists only the collectors that were added", async () => {
    await render(createElement(CollectorsScreen));

    expect(host.textContent).toContain("name-lib-added");
    expect(host.textContent).toContain("name-mine");
    expect(host.textContent).not.toContain("name-lib-new");
  });

  it("asks before removing, says the data stays for a library collector, and removes it", async () => {
    await render(createElement(CollectorsScreen));

    await act(async () => buttonNamed("collectors.remove")?.click());
    expect(document.body.textContent).toContain("collectors.removeFromPage name-lib-added");

    const confirm = Array.from(document.querySelectorAll("button")).filter(
      (button) => button.textContent === "collectors.remove",
    );
    await act(async () => confirm[confirm.length - 1]?.click());
    expect(mocks.remove).toHaveBeenCalledWith("lib-added");
  });

  it("warns that your own collector is deleted with its data", async () => {
    await render(createElement(CollectorsScreen));

    const removes = buttons().filter((button) => button.textContent === "collectors.remove");
    await act(async () => removes[removes.length - 1]?.click());
    expect(document.body.textContent).toContain("collectors.removeConfirm name-mine");
  });
});

describe("Collector library", () => {
  beforeEach(() => useApp.setState({ sheet: "collector-library" }));

  it("offers Add for a collector that is not on the page and Added for the rest", async () => {
    await render(createElement(CollectorLibraryScreen));

    expect(buttons().filter((button) => button.textContent === "collectors.add")).toHaveLength(1);
    expect(host.textContent?.match(/collectors\.added/g)).toHaveLength(2);
  });

  it("adds only that collector, then shows it as added", async () => {
    await render(createElement(CollectorLibraryScreen));
    mocks.list.mockResolvedValue([
      collector("lib-added", "official", true),
      collector("lib-new", "official", true),
      collector("mine", "local", true),
    ]);

    await act(async () => buttonNamed("collectors.add")?.click());
    await act(async () => {});

    expect(mocks.add).toHaveBeenCalledWith("lib-new");
    expect(mocks.add).toHaveBeenCalledTimes(1);
    expect(buttons().filter((button) => button.textContent === "collectors.add")).toHaveLength(0);
  });
});
