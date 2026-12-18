// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const pdfViewerOptions = vi.hoisted(() => vi.fn());
const findEvent = vi.hoisted(() => vi.fn());
const loadingTask = vi.hoisted(() => ({
  promise: Promise.resolve({ numPages: 2, destroy: vi.fn() }),
  destroy: vi.fn(),
}));

vi.mock("pdfjs-dist", () => ({
  getDocument: () => loadingTask,
  GlobalWorkerOptions: { workerSrc: "" },
}));
vi.mock("pdfjs-dist/build/pdf.worker.min.mjs?url", () => ({ default: "worker.js" }));
vi.mock("pdfjs-dist/web/pdf_viewer.css", () => ({}));
vi.mock("pdfjs-dist/LICENSE?url", () => ({ default: "pdfjs-license.txt" }));
vi.mock("../../i18n/useT", () => ({ useT: () => (key: string) => key }));
vi.mock("pdfjs-dist/web/pdf_viewer.mjs", () => {
  class EventBus {
    on = vi.fn();
    off = vi.fn();
    dispatch = findEvent;
  }
  class PDFLinkService {
    setViewer = vi.fn();
    setDocument = vi.fn();
  }
  class PDFViewer {
    currentPageNumber = 1;
    currentScale = 1;
    linkService: InstanceType<typeof PDFLinkService>;
    setDocument = vi.fn();
    constructor(options: Record<string, unknown>) {
      pdfViewerOptions(options);
      this.linkService = options.linkService as InstanceType<typeof PDFLinkService>;
    }
  }
  return { EventBus, PDFLinkService, PDFFindController: vi.fn(), PDFViewer };
});

import { PdfViewer } from "./PdfViewer";

let host: HTMLDivElement;
let root: Root;

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  pdfViewerOptions.mockClear();
  findEvent.mockClear();
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

describe("PdfViewer", () => {
  it("loads bytes into the bundled viewer with selectable text and search controls", async () => {
    await act(async () =>
      root.render(createElement(PdfViewer, { data: "JVBERi0=", title: "report.pdf" })),
    );

    expect(host.querySelector('[aria-label="report.pdf"] .pdfViewer')).not.toBeNull();
    const viewerContainer = host.querySelector(".pdfViewerContainer");
    expect(viewerContainer?.classList.contains("absolute")).toBe(true);
    expect(viewerContainer?.parentElement?.classList.contains("relative")).toBe(true);
    expect(host.querySelector(".pdfViewer")?.classList.contains("select-text")).toBe(true);
    expect(host.querySelector('input[aria-label="find.placeholder"]')).not.toBeNull();
    expect(host.querySelector('button[aria-label="collectors.pagePrevious"]')).not.toBeNull();
    const search = host.querySelector<HTMLInputElement>('input[aria-label="find.placeholder"]');
    expect(search).not.toBeNull();
    await act(async () => {
      if (!search) return;
      const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
      setter?.call(search, "selected text");
      search.dispatchEvent(new Event("input", { bubbles: true }));
    });
    expect(findEvent).toHaveBeenCalledWith(
      "find",
      expect.objectContaining({ query: "selected text", highlightAll: true }),
    );
    expect(pdfViewerOptions).toHaveBeenCalledWith(expect.objectContaining({ textLayerMode: 1 }));
  });
});
