// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { UserScriptImport } from "./UserScriptImport";

const convert = vi.fn();
const save = vi.fn();
vi.mock("../../shared/ipc", () => ({
  library: {
    userscriptConvert: (...args: unknown[]) => convert(...args),
    usercssSave: (...args: unknown[]) => save(...args),
  },
}));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));
vi.mock("../../app/store", () => ({
  appError: (e: unknown) => e,
  useApp: (selector: (s: object) => unknown) =>
    selector({ reportError: vi.fn(), loadSites: vi.fn() }),
}));

let host: HTMLDivElement;
let root: Root;
beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  convert.mockResolvedValue({
    recipe: { rules: [{ code: "document.body.textContent = 'review me';" }] },
    report: [],
    findings: [],
  });
  save.mockClear();
});
afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
});

describe("userscript import", () => {
  it("shows code and saves only after explicit acceptance", async () => {
    await act(async () => root.render(createElement(UserScriptImport)));
    const input = host.querySelector<HTMLInputElement>("input[type=file]");
    expect(input).not.toBeNull();
    if (!input) throw new Error("file input missing");
    const file = new File(["script source"], "sample.user.js", { type: "text/javascript" });
    Object.defineProperty(file, "text", { value: async () => "script source" });
    await act(async () => {
      Object.defineProperty(input, "files", { value: [file] });
      input.dispatchEvent(new Event("change", { bubbles: true }));
      await Promise.resolve();
    });
    expect(host.textContent).toContain("document.body.textContent = 'review me';");
    expect(save).not.toHaveBeenCalled();
    const button = [...host.querySelectorAll("button")].find((b) =>
      b.textContent?.includes("Accept"),
    );
    await act(async () => button?.click());
    expect(save).toHaveBeenCalledOnce();
  });
});
