// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ProviderForm, type Draft } from "./AiSection";

const { saveProvider, testConnection } = vi.hoisted(() => ({
  saveProvider: vi.fn(),
  testConnection: vi.fn(),
}));

vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));
vi.mock("../../shared/ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../shared/ipc")>()),
  ai: { saveProvider, test: testConnection },
}));
const MODELS = ["openai/gpt-4o", "google/gemma-3-27b-it:free", "meta-llama/llama-3.3-70b:free"];
const initial = (baseUrl: string): Draft => ({
  presetId: "custom",
  name: "Provider",
  kind: "openAiCompatible",
  baseUrl,
  model: "",
  hasKey: true,
});

let host: HTMLDivElement;
let root: Root;

const labelled = (label: string) =>
  document.querySelector<HTMLElement>(`[aria-label="${label}"]`) ??
  (() => {
    throw new Error(`no element labelled ${label}`);
  })();
const options = () =>
  [...document.querySelectorAll('[role="option"]')].map((o) => o.textContent ?? "");

async function render(baseUrl: string) {
  const onChanged = vi.fn().mockResolvedValue(undefined);
  await act(async () =>
    root.render(
      createElement(ProviderForm, {
        initial: initial(baseUrl),
        presets: [],
        onClose: vi.fn(),
        onChanged,
      }),
    ),
  );
  const testButton = [...host.querySelectorAll("button")].find(
    (b) => b.textContent === "ai.testConnection",
  );
  await act(async () => testButton?.click());
}

async function type(input: HTMLElement, text: string) {
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
  await act(async () => {
    setter?.call(input, text);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
}

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  saveProvider.mockResolvedValue({ id: "p1" });
  testConnection.mockResolvedValue(MODELS);
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
});

describe("provider form model picker", () => {
  it("searches the listed models, badges OpenRouter's free ones and picks a filtered one", async () => {
    await render("https://openrouter.ai/api/v1");
    await act(async () => labelled("ai.model").click());

    expect(options()).toHaveLength(MODELS.length + 1);
    expect(options().filter((o) => o.endsWith("ai.modelFree"))).toEqual([
      "google/gemma-3-27b-it:freeai.modelFree",
      "meta-llama/llama-3.3-70b:freeai.modelFree",
    ]);

    await type(labelled("ai.searchModels"), "llama");
    expect(options()).toEqual(["meta-llama/llama-3.3-70b:freeai.modelFree"]);

    await type(labelled("ai.searchModels"), "nothing like this");
    expect(options()).toEqual([]);
    expect(document.body.textContent).toContain("ai.noModelMatch");

    await type(labelled("ai.searchModels"), "gemma");
    await act(async () => document.querySelector<HTMLElement>('[role="option"]')?.click());

    expect(document.querySelector('[role="dialog"]')).toBeNull();
    expect(labelled("ai.model").textContent).toContain("google/gemma-3-27b-it:free");
    expect(labelled("ai.model").textContent).toContain("ai.modelFree");
  });

  it("does not badge :free ids on other providers", async () => {
    await render("https://api.openai.com/v1");
    await act(async () => labelled("ai.model").click());
    expect(options().some((o) => o.includes("ai.modelFree"))).toBe(false);
  });
});
