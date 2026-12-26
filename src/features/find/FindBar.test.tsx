// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));

import { useApp } from "../../app/store";
import { runAction } from "../keybindings/runActions";
import { FindBar } from "./FindBar";
import { useFind } from "./findStore";

let host: HTMLDivElement;
let root: Root;

const keyboardTargets = () =>
  invoke.mock.calls
    .filter(([command]) => command === "focus_keyboard")
    .map(([, args]) => (args as { target: string }).target);

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  invoke.mockReset().mockResolvedValue({});
  vi.spyOn(document, "hasFocus").mockReturnValue(true);
  useApp.setState({
    desktop: true,
    sheet: "none",
    sessions: [{ id: "one", url: "https://example.com/" }] as never,
    activeId: "one",
  });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  act(() => root.render(createElement(FindBar)));
});

afterEach(() => {
  act(() => useFind.getState().closeBar());
  act(() => root.unmount());
  host.remove();
  vi.restoreAllMocks();
});

describe("FindBar", () => {
  it("takes the keyboard from the page for the shortcut, also when it is open, and gives it back", async () => {
    await act(async () => runAction("page.find", 1));
    expect(document.activeElement).toBe(host.querySelector("input"));
    expect(keyboardTargets()).toEqual(["shell"]);

    await act(async () => runAction("page.find", 1));
    expect(keyboardTargets()).toEqual(["shell", "shell"]);

    act(() => useFind.getState().closeBar());
    expect(keyboardTargets()).toEqual(["shell", "shell", "page"]);
  });

  it("takes the keyboard back once when the closing command bar gives it to the page", () => {
    vi.useFakeTimers();
    act(() => useFind.getState().openBar());
    window.dispatchEvent(new Event("blur"));
    window.dispatchEvent(new Event("blur"));
    expect(keyboardTargets()).toEqual(["shell"]);

    act(() => useFind.getState().closeBar());
    invoke.mockClear();
    act(() => useFind.getState().openBar());
    vi.advanceTimersByTime(1000);
    window.dispatchEvent(new Event("blur"));
    expect(keyboardTargets()).toEqual([]);
    vi.useRealTimers();
  });
});
