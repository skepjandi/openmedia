// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useApp } from "../../app/store";
import type { LocalWidget, WidgetEntry, WidgetSnapshot } from "./types";
import { WidgetsScreen } from "./WidgetsScreen";

const { widgetsList, widgetsLocalList, get } = vi.hoisted(() => ({
  widgetsList: vi.fn(),
  widgetsLocalList: vi.fn(),
  get: vi.fn(),
}));

vi.mock("../../i18n/useT", () => ({
  useT: () => (key: string, values?: Record<string, unknown>) =>
    values ? `${key} ${JSON.stringify(values)}` : key,
}));
vi.mock("./ipc", () => ({
  collectors: { widgetsList, widgetsLocalList, get, onChanged: () => Promise.resolve(() => {}) },
}));
vi.mock("./WidgetAssistant", () => ({ WidgetAssistant: () => null }));
vi.mock("./BackgroundRefreshSection", () => ({ BackgroundRefreshSection: () => null }));
vi.mock("./ui/WidgetPreview", () => ({ WidgetPreview: () => null }));

function entry(collectorId: string, widgetId: string, status: WidgetEntry["status"]): WidgetEntry {
  return {
    collectorId,
    collectorName: collectorId,
    widgetId,
    name: widgetId,
    template: "stat",
    status,
    updatedAt: null,
    nextRunAt: null,
    headline: null,
    spark: [],
    tiles: [],
    rows: [],
  };
}

const snapshot: WidgetSnapshot = {
  schema: 1,
  generatedAt: 0,
  default: null,
  widgets: [
    entry("weather", "forecast", "off"),
    entry("quakes", "latest", "ok"),
    entry("quakes", "strength", "stale"),
    entry("prices", "board", "off"),
  ],
};
const local: LocalWidget[] = [
  {
    kind: "countdown",
    schema: 1,
    id: "c1",
    name: "Launch day",
    label: "",
    target: "2027-01-14",
    showDays: true,
    showTime: false,
  },
];

let host: HTMLDivElement;
let root: Root;

const headers = () => [...host.querySelectorAll<HTMLButtonElement>("h2 > button")];
const titles = () => headers().map((button) => button.querySelector(".truncate")?.textContent);
const header = (title: string) =>
  headers().find((b) => b.querySelector(".truncate")?.textContent?.startsWith(title));
const labelled = (label: string) => host.querySelector<HTMLElement>(`[aria-label="${label}"]`);
async function type(input: HTMLElement | null, text: string) {
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
  await act(async () => {
    setter?.call(input, text);
    input?.dispatchEvent(new Event("input", { bubbles: true }));
  });
}

beforeEach(async () => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  Element.prototype.scrollTo = vi.fn();
  widgetsList.mockResolvedValue(snapshot);
  widgetsLocalList.mockResolvedValue(local);
  get.mockRejectedValue(new Error("no collector"));
  useApp.setState({ sheet: "collector-widgets" });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  await act(async () => root.render(createElement(WidgetsScreen)));
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
  useApp.setState({ sheet: "none" });
});

const press = (name: string) =>
  [...host.querySelectorAll<HTMLButtonElement>("button")].find((b) =>
    b.textContent?.startsWith(name),
  ) as HTMLButtonElement;

async function chooseFilters(...chips: string[]) {
  await act(async () => press("library.filterButton").click());
  for (const name of chips) await act(async () => press(name).click());
  await act(async () => press("library.filterShow").click());
}

describe("widgets screen", () => {
  it("lists added widgets first, then collectors that are on, then the ones that are off", () => {
    expect(titles()).toEqual(["collectors.widgets.title", "quakes", "weather", "prices"]);
  });

  it("opens collectors that are on and folds the ones that are off", () => {
    expect(header("quakes")?.getAttribute("aria-expanded")).toBe("true");
    expect(header("weather")?.getAttribute("aria-expanded")).toBe("false");
    expect(host.textContent).toContain("collectors.widgets.onCount");
  });

  it("folds and unfolds a section without losing it", async () => {
    const quakes = header("quakes") as HTMLButtonElement;
    const body = document.getElementById(quakes.getAttribute("aria-controls") ?? "");
    await act(async () => quakes.click());
    expect(quakes.getAttribute("aria-expanded")).toBe("false");
    expect(body?.hidden).toBe(true);
    await act(async () => quakes.click());
    expect(body?.hidden).toBe(false);
  });

  it("searches across widgets, opens what matches and offers to clear", async () => {
    await type(labelled("collectors.widgets.search"), "board");
    expect(titles()).toEqual(["prices"]);
    expect(header("prices")?.getAttribute("aria-expanded")).toBe("true");

    await type(labelled("collectors.widgets.search"), "zzz");
    expect(titles()).toEqual([]);
    expect(host.textContent).toContain("collectors.widgets.noMatches");

    await act(async () => press("library.filterClear").click());
    expect(titles()).toHaveLength(4);
  });

  it("lets the reader fold a section that a search opened", async () => {
    await type(labelled("collectors.widgets.search"), "board");
    const prices = header("prices") as HTMLButtonElement;
    await act(async () => prices.click());
    expect(prices.getAttribute("aria-expanded")).toBe("false");
    expect(titles()).toEqual(["prices"]);
  });

  it("filters by status chips from the Filters sheet, keeping added widgets among those on", async () => {
    await chooseFilters("collectors.widgets.filter.on");
    expect(titles()).toEqual(["collectors.widgets.title", "quakes"]);

    await chooseFilters("collectors.widgets.filter.on", "collectors.widgets.filter.off");
    expect(titles()).toEqual(["weather", "prices"]);
  });

  it("removes a filter from its chip under the search field", async () => {
    await chooseFilters("collectors.widgets.filter.attention");
    expect(titles()).toEqual(["quakes"]);
    const remove = host.querySelector<HTMLElement>('[role="group"] button');
    expect(remove?.getAttribute("aria-label")).toContain("collectors.widgets.filter.attention");
    await act(async () => remove?.click());
    expect(titles()).toHaveLength(4);
  });
});
