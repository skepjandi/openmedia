// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const pdfMerge = vi.hoisted(() => vi.fn());
const pdfExtract = vi.hoisted(() => vi.fn());
const pdfSplit = vi.hoisted(() => vi.fn());
const preview = vi.hoisted(() => vi.fn());
const open = vi.hoisted(() => vi.fn());
const remove = vi.hoisted(() => vi.fn());
const reveal = vi.hoisted(() => vi.fn());
const clearFinished = vi.hoisted(() => vi.fn());
const pdfAiPrepare = vi.hoisted(() => vi.fn());
const pdfAiSend = vi.hoisted(() => vi.fn());
const pdfAiCancel = vi.hoisted(() => vi.fn());
const pdfSign = vi.hoisted(() => vi.fn());

vi.mock("../../shared/ipc", () => ({
  downloads: {
    preview,
    open,
    remove,
    reveal,
    clearFinished,
    pdfMerge,
    pdfExtract,
    pdfSplit,
    pdfAiPrepare,
    pdfAiSend,
    pdfAiCancel,
    pdfSign,
  },
}));
vi.mock("../../shared/platform", () => ({
  isAndroid: () => false,
  isIos: () => false,
  supportsPdfViewer: () => true,
}));
vi.mock("../../app/store", () => ({ selectLocale: () => "en", useApp: () => "en" }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));
vi.mock("../settings/ui", () => ({ quietButton: "quiet" }));
vi.mock("./PdfViewer", () => ({
  PdfViewer: ({ title }: { title: string }) => createElement("div", { "data-pdf-title": title }),
}));

import { useDownloadsStore } from "./store";
import { FilesTab } from "./FilesTab";

let host: HTMLDivElement;
let root: Root;

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  preview.mockResolvedValue({ kind: "pdf", data: "JVBERi0=" });
  open.mockReset();
  remove.mockReset();
  reveal.mockReset();
  clearFinished.mockReset();
  pdfMerge.mockReset();
  pdfExtract.mockReset();
  pdfSplit.mockReset().mockResolvedValue(["guide - page-001.pdf"]);
  pdfAiPrepare.mockReset();
  pdfAiSend.mockReset();
  pdfAiCancel.mockReset();
  pdfSign.mockReset();
  useDownloadsStore.setState({
    items: [
      {
        id: "pdf-id",
        url: "https://example.com/guide.pdf",
        fileName: "guide.pdf",
        path: null,
        kind: "document",
        status: "done",
        received: 8,
        total: 8,
        speed: 0,
        resumable: false,
        error: null,
        site: "example.com",
        addedAt: 1,
        finishedAt: 2,
        private: false,
      },
    ],
  });
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

describe("FilesTab PDF opening", () => {
  it("loads a chosen PDF into the in-app viewer from Open on supported platforms", async () => {
    await act(async () => root.render(createElement(FilesTab, { onError: vi.fn() })));

    const openButton = [...host.querySelectorAll("button")].find(
      (button) => button.textContent === "downloads.open",
    );
    expect(openButton).toBeDefined();
    await act(async () => openButton?.click());

    expect(preview).toHaveBeenCalledWith("pdf-id");
    expect(open).not.toHaveBeenCalled();
    expect(host.querySelector('[data-pdf-title="guide.pdf"]')).not.toBeNull();
  });

  it("offers local tools for a finished PDF and splits it by download ID", async () => {
    await act(async () => root.render(createElement(FilesTab, { onError: vi.fn() })));

    expect(host.querySelector('section[aria-label="downloads.pdfTools"]')).not.toBeNull();
    const checkbox = host.querySelector<HTMLInputElement>('input[type="checkbox"]');
    await act(async () => checkbox?.click());
    const splitButton = [...host.querySelectorAll("button")].find(
      (button) => button.textContent === "downloads.pdfSplit",
    );
    await act(async () => splitButton?.click());

    expect(pdfSplit).toHaveBeenCalledWith("pdf-id");
    expect(host.textContent).toContain("downloads.pdfSignNote");
    expect(host.querySelector('input[aria-label="downloads.pdfSignPage"]')).not.toBeNull();
  });

  it("previews PDF text and sends only after the reader taps send", async () => {
    pdfAiPrepare.mockResolvedValue({
      id: "preview-id",
      providerName: "Reader provider",
      model: "local-model",
      pages: 2,
      chars: 12,
      tokenEstimate: 20,
      payload: "Redacted preview text",
    });
    pdfAiSend.mockResolvedValue("PDF answer");
    await act(async () => root.render(createElement(FilesTab, { onError: vi.fn() })));
    await act(async () => host.querySelector<HTMLInputElement>('input[type="checkbox"]')?.click());
    const action = host.querySelector<HTMLSelectElement>(
      'select[aria-label="downloads.pdfAiAction"]',
    );
    await act(async () => {
      if (action) {
        action.value = "summarise";
        action.dispatchEvent(new Event("change", { bubbles: true }));
      }
    });
    const prepare = [...host.querySelectorAll("button")].find(
      (button) => button.textContent === "downloads.pdfAiPrepare",
    );
    await act(async () => prepare?.click());
    expect(pdfAiPrepare).toHaveBeenCalledWith("pdf-id", "summarise", "");
    expect(pdfAiSend).not.toHaveBeenCalled();
    expect(host.textContent).toContain("Redacted preview text");
    const send = [...host.querySelectorAll("button")].find(
      (button) => button.textContent === "downloads.pdfAiSend",
    );
    await act(async () => send?.click());
    expect(pdfAiSend).toHaveBeenCalledWith("preview-id");
    expect(host.textContent).toContain("PDF answer");
  });
});
