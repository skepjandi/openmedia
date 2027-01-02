// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve(null)) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({
  useT: () => (key: string, values?: Record<string, unknown>) =>
    values ? `${key} ${Object.values(values).join(" ")}` : key,
}));

import { ItemDetailView } from "./ItemDetailView";
import { formatDateValue } from "./logic";
import { Panel } from "./panels/Panel";
import type { ItemDetail, RankRow } from "./types";

let host: HTMLDivElement;

async function render(element: ReturnType<typeof createElement>) {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  Element.prototype.scrollTo = () => undefined;
  host = document.createElement("div");
  document.body.append(host);
  const root = createRoot(host);
  await act(async () => root.render(element));
  return root;
}

afterEach(() => host.remove());

const row: RankRow = {
  key: "a",
  title: "Quake",
  subtitle: null,
  image: null,
  value: "7.1",
  from: null,
  deltaText: null,
  tone: "neutral",
  at: 0,
};

it("shows neither an earlier value nor a change pill when there is none", async () => {
  const root = await render(
    createElement(Panel, {
      result: {
        type: "ranking",
        title: "Strongest",
        rows: [row, { ...row, key: "b", from: "6.0", deltaText: "+18%" }],
      },
      onItem: () => undefined,
      onTableChange: () => undefined,
    }),
  );
  const [first, second] = [...host.querySelectorAll("li button")];
  expect(first.textContent).toBe("1.Quake7.1");
  expect(first.querySelector(".rounded-full")).toBeNull();
  expect(second.textContent).toBe("2.Quake7.1 · collectors.rankingWas 6.0+18%");
  await act(async () => root.unmount());
});

it("shows a date fact and a date change in the reader's format", async () => {
  const time = "2027-01-15T08:00:00Z";
  const item: ItemDetail = {
    collectorId: "c",
    key: "a",
    title: "Quake",
    subtitle: null,
    image: null,
    link: null,
    watched: false,
    firstSeen: 0,
    lastSeen: 0,
    gone: false,
    facts: [{ label: "Time", value: time, date: true }],
    series: [],
    events: [
      {
        key: "a",
        title: "Quake",
        kind: "changed",
        field: "time",
        old: "2027-01-15T07:00:00Z",
        new: time,
        date: true,
        deltaText: null,
        tone: "neutral",
        at: 0,
        image: null,
      },
    ],
  };
  const root = await render(createElement(ItemDetailView, { item, onClose: () => undefined }));
  const shown = formatDateValue(time, "en");
  expect(shown).toContain("2027");
  expect(document.body.textContent).toContain(shown);
  expect(document.body.textContent).toContain(formatDateValue("2027-01-15T07:00:00Z", "en"));
  expect(document.body.textContent).not.toContain(time);
  await act(async () => root.unmount());
});
