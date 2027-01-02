// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const api = vi.hoisted(() => ({
  settings: vi.fn(),
  insert: vi.fn(),
  setTriggerSite: vi.fn(),
}));

vi.mock("../../shared/ipc", () => ({
  snippets: {
    settings: api.settings,
    save: vi.fn(),
    remove: vi.fn(),
    setTriggers: vi.fn(),
    setTriggerSite: api.setTriggerSite,
    insert: api.insert,
  },
}));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));

import { SnippetPicker } from "./SnippetPicker";

const URL = "https://example.com/form";
const SETTINGS = {
  snippets: [{ id: "sig", name: "Signature", text: "Thanks" }],
  triggers: false,
  triggerSites: {},
};

let host: HTMLDivElement;
let root: Root;
const onBack = vi.fn();
const onInserted = vi.fn();

const render = async () => {
  await act(async () => {
    root.render(createElement(SnippetPicker, { url: URL, onBack, onInserted }));
  });
};

const snippetButton = () => {
  const button = [...document.body.querySelectorAll("button")].find((b) =>
    b.textContent?.includes("Signature"),
  );
  if (!button) throw new Error("the snippet is not listed");
  return button;
};

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  (Element.prototype as { scrollTo?: () => void }).scrollTo = () => undefined;
  api.settings.mockResolvedValue(SETTINGS);
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  onBack.mockClear();
  onInserted.mockClear();
  api.insert.mockReset();
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

describe("snippet picker insertion result", () => {
  it("closes the sheet when the page accepted the insert", async () => {
    api.insert.mockResolvedValue("inserted");
    await render();

    await act(async () => snippetButton().click());

    expect(api.insert).toHaveBeenCalledWith(URL, "sig");
    expect(onInserted).toHaveBeenCalledOnce();
    expect(document.body.querySelector('[role="alert"]')).toBeNull();
  });

  it("explains how to target a field when no eligible field has focus", async () => {
    api.insert.mockResolvedValue("noField");
    await render();

    await act(async () => snippetButton().click());

    expect(onInserted).not.toHaveBeenCalled();
    expect(document.body.querySelector('[role="alert"]')?.textContent).toBe("snippets.noField");
  });

  it("says so when snippets cannot go into this kind of page", async () => {
    api.insert.mockResolvedValue("unsupportedPage");
    await render();

    await act(async () => snippetButton().click());

    expect(onInserted).not.toHaveBeenCalled();
    expect(document.body.querySelector('[role="alert"]')?.textContent).toBe(
      "snippets.unsupportedPage",
    );
  });

  it("reports a failed insert instead of closing", async () => {
    api.insert.mockRejectedValue(new Error("page unavailable"));
    await render();

    await act(async () => snippetButton().click());

    expect(onInserted).not.toHaveBeenCalled();
    expect(document.body.querySelector('[role="alert"]')?.textContent).toBe("page unavailable");
  });
});
