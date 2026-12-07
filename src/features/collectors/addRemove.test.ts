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
import { useIconCache } from "../../shared/siteIcons";
import { CollectorLibraryScreen } from "./CollectorLibraryScreen";
import { CollectorsScreen } from "./CollectorsScreen";

const collector = (id: string, origin: "official" | "local", added: boolean) => ({
  id,
  name: `name-${id}`,
  origin,
  added,
  enabled: false,
  tags: [],
  hosts: [],
  homepage: null,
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

const definition = {
  id: "lib-new",
  name: "name-lib-new",
  meta: { summary: "what it reads" },
  source: { hosts: ["shop.example"], maxRequests: 5, steps: [] },
  schedule: { everyMinutes: 60 },
  record: { fields: [] },
  dashboard: { pages: [] },
  widgets: [],
};

describe("Collector library", () => {
  beforeEach(() => {
    useApp.setState({ sheet: "collector-library" });
    mocks.get.mockResolvedValue({ definition });
  });

  it("lists the official collectors like the recipe library, marking the added ones", async () => {
    await render(createElement(CollectorLibraryScreen));

    expect(host.textContent).toContain("name-lib-added");
    expect(host.textContent).toContain("name-lib-new");
    expect(host.textContent).not.toContain("name-mine");
    expect(host.textContent?.match(/collectors\.added/g)).toHaveLength(1);
    expect(buttons().filter((button) => button.textContent === "collectors.add")).toHaveLength(0);
  });

  it("uses the icon of the one site a collector reads, and a folder of icons for several", async () => {
    useIconCache.setState({ icons: { "shop.example": "data:image/png;base64,AAAA" } });
    mocks.list.mockResolvedValue([
      { ...collector("one", "official", false), hosts: ["www.shop.example"] },
      { ...collector("many", "official", false), hosts: ["alpha.test", "beta.test"] },
    ]);
    await render(createElement(CollectorLibraryScreen));

    const rows = buttons().filter((button) => button.textContent?.includes("name-"));
    const [one, many] = [rows[0], rows[1]];
    expect(one?.querySelector("img")?.getAttribute("src")).toBe("data:image/png;base64,AAAA");
    expect(many?.querySelector(".grid-cols-2")?.textContent).toBe("ab");
  });

  it("shows your own collectors once the source filter allows them", async () => {
    await render(createElement(CollectorLibraryScreen));

    await act(async () => buttonNamed("library.filterButton")?.click());
    await act(async () => buttonNamed("collectors.library.origin.local")?.click());

    expect(host.textContent).toContain("name-mine");
  });

  it("adds from the collector's page, only that collector, then offers its dashboard", async () => {
    await render(createElement(CollectorLibraryScreen));
    await act(async () => buttonNamed("name-lib-new")?.click());
    await act(async () => {});
    mocks.list.mockResolvedValue([
      collector("lib-added", "official", true),
      collector("lib-new", "official", true),
      collector("mine", "local", true),
    ]);

    await act(async () => buttonNamed("collectors.addToMine")?.click());
    await act(async () => {});

    expect(mocks.add).toHaveBeenCalledWith("lib-new");
    expect(mocks.add).toHaveBeenCalledTimes(1);
    expect(buttonNamed("collectors.addToMine")).toBeUndefined();
    expect(buttonNamed("collectors.openDashboard")).toBeDefined();
  });
});
