import { useEffect, useRef, useState } from "react";
import { getDocument, GlobalWorkerOptions, type PDFDocumentProxy } from "pdfjs-dist";
import workerUrl from "pdfjs-dist/build/pdf.worker.min.mjs?url";
import pdfJsLicenseUrl from "pdfjs-dist/LICENSE?url";
import {
  EventBus,
  PDFFindController,
  PDFLinkService,
  PDFViewer as PdfJsViewer,
} from "pdfjs-dist/web/pdf_viewer.mjs";
import "pdfjs-dist/web/pdf_viewer.css";
import { useT } from "../../i18n/useT";

GlobalWorkerOptions.workerSrc = workerUrl;

export function PdfViewer({ data, title }: { data: string; title: string }) {
  const t = useT();
  const container = useRef<HTMLDivElement>(null);
  const eventBus = useRef<EventBus | null>(null);
  const viewer = useRef<PdfJsViewer | null>(null);
  const [page, setPage] = useState(1);
  const [pages, setPages] = useState(0);
  const [query, setQuery] = useState("");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const element = container.current;
    if (!element) return;
    let active = true;
    const bus = new EventBus();
    const linkService = new PDFLinkService({ eventBus: bus });
    linkService.externalLinkEnabled = false;
    const findController = new PDFFindController({ eventBus: bus, linkService });
    const pdfViewer = new PdfJsViewer({
      container: element,
      viewer: element.firstElementChild as HTMLDivElement,
      eventBus: bus,
      linkService,
      findController,
      textLayerMode: 1,
      removePageBorders: true,
    });
    linkService.setViewer(pdfViewer);
    const onPageChanging = ({ pageNumber }: { pageNumber: number }) => setPage(pageNumber);
    const onPagesInit = () => {
      pdfViewer.currentScaleValue = "page-width";
      setPage(pdfViewer.currentPageNumber);
    };
    bus.on("pagechanging", onPageChanging);
    bus.on("pagesinit", onPagesInit);
    eventBus.current = bus;
    viewer.current = pdfViewer;
    const loading = getDocument({
      data: Uint8Array.from(atob(data), (char) => char.charCodeAt(0)),
    });
    loading.promise.then(
      (pdf) => {
        if (!active) return;
        linkService.setDocument(pdf);
        pdfViewer.setDocument(pdf);
        setPages(pdf.numPages);
      },
      (reason: unknown) => {
        if (active) setError(reason instanceof Error ? reason.message : "");
      },
    );
    return () => {
      active = false;
      bus.off("pagechanging", onPageChanging);
      bus.off("pagesinit", onPagesInit);
      pdfViewer.setDocument(null as unknown as PDFDocumentProxy);
      eventBus.current = null;
      viewer.current = null;
      void loading.destroy();
    };
  }, [data]);

  useEffect(() => {
    eventBus.current?.dispatch("find", {
      query,
      type: "",
      phraseSearch: true,
      caseSensitive: false,
      entireWord: false,
      highlightAll: true,
      findPrevious: false,
    });
  }, [query]);

  const changePage = (next: number) => {
    if (viewer.current && next >= 1 && next <= pages) viewer.current.currentPageNumber = next;
  };

  return (
    <section
      aria-label={title}
      className="overflow-hidden rounded-xl border border-hair bg-paper/[0.04]"
    >
      <div className="flex flex-wrap items-center gap-2 border-b border-hair p-2">
        <button
          type="button"
          aria-label={t("collectors.pagePrevious")}
          disabled={page <= 1}
          onClick={() => changePage(page - 1)}
          className="rounded-md px-2 py-1 disabled:opacity-40"
        >
          ‹
        </button>
        <span className="text-xs tabular-nums">{pages ? `${page} / ${pages}` : "— / —"}</span>
        <button
          type="button"
          aria-label={t("collectors.pageNext")}
          disabled={page >= pages}
          onClick={() => changePage(page + 1)}
          className="rounded-md px-2 py-1 disabled:opacity-40"
        >
          ›
        </button>
        <button
          type="button"
          aria-label={t("pageTools.zoomOut")}
          onClick={() => {
            if (viewer.current) {
              viewer.current.currentScale = Math.max(0.5, viewer.current.currentScale - 0.1);
            }
          }}
          className="rounded-md px-2 py-1"
        >
          −
        </button>
        <button
          type="button"
          aria-label={t("pageTools.zoomIn")}
          onClick={() => {
            if (viewer.current) {
              viewer.current.currentScale = Math.min(3, viewer.current.currentScale + 0.1);
            }
          }}
          className="rounded-md px-2 py-1"
        >
          +
        </button>
        <input
          aria-label={t("find.placeholder")}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder={t("find.placeholder")}
          className="ml-auto min-w-24 flex-1 rounded-md border border-hair bg-paper/10 px-2 py-1 text-sm"
        />
        <a
          href={pdfJsLicenseUrl}
          target="_blank"
          rel="noreferrer"
          className="text-xs text-paper/55 underline"
        >
          {t("downloads.pdfLicense")}
        </a>
      </div>
      {error !== null ? (
        <p role="alert" className="p-4 text-sm text-danger">
          {error || t("downloads.pdfOpenFailed")}
        </p>
      ) : (
        <div className="relative h-[65vh] overflow-hidden">
          <div ref={container} className="pdfViewerContainer absolute inset-0 overflow-auto">
            <div className="pdfViewer select-text" />
          </div>
        </div>
      )}
      <span className="sr-only">
        {pages ? t("downloads.pdfLoaded", { count: pages }) : t("downloads.pdfLoading")}
      </span>
    </section>
  );
}
