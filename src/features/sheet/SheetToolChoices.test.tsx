// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve({})) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));

import type { SheetTool } from "../../shared/sheetTools";
import { SheetToolChoices } from "./SheetToolChoices";

let host: HTMLDivElement;
let root: Root;

const renderChoices = async (selected: SheetTool[], limit: number, onToggle = vi.fn()) => {
  await act(async () =>
    root.render(createElement(SheetToolChoices, { selected, limit, onToggle })),
  );
  return onToggle;
};

const boxFor = (label: string) => {
  const row = [...host.querySelectorAll("label")].find((el) => el.textContent === label);
  const box = row?.querySelector("input");
  if (!box) throw new Error(`no tool row labelled ${label}`);
  return box;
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

describe("the command sheet tool picker", () => {
  it("says what each tool does under its name", async () => {
    await renderChoices([], 2);

    const note = host.querySelector("#sheet-tool-help-rewrite");
    expect(note?.textContent).toBe("help.tool.rewrite");
    expect(boxFor("pageTools.rewrite").getAttribute("aria-describedby")).toBe(
      "sheet-tool-help-rewrite",
    );
  });

  it("lets the user tick another tool while under the limit", async () => {
    const onToggle = await renderChoices(["find"], 2);

    expect(boxFor("pageTools.reader").disabled).toBe(false);
    act(() => boxFor("pageTools.reader").click());

    expect(onToggle).toHaveBeenCalledWith("reader");
  });

  it("disables unticked tools once the limit is reached, and keeps ticked ones usable", async () => {
    await renderChoices(["find", "share"], 2);

    expect(boxFor("pageTools.reader").disabled).toBe(true);
    expect(boxFor("pageTools.find").disabled).toBe(false);
  });
});
