import { useState } from "react";
import { selectLocale, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import type { Translate } from "../../i18n/translate";
import {
  downloads,
  type Download,
  type DownloadPreview,
  type PdfAiAction,
  type PdfAiPreview,
} from "../../shared/ipc";
import { isAndroid, isIos, supportsPdfViewer } from "../../shared/platform";
import { DownIcon } from "../../shared/icons";
import { quietButton } from "../settings/ui";
import { PdfViewer } from "./PdfViewer";
import { formatBytes, formatEta, formatSpeed } from "./format";
import { fraction, isActive, isFinished, newestFirst } from "./list";
import { forget, refresh, useDownloadsStore } from "./store";

const pdfField = "rounded-xl border border-hair bg-ink/40 px-3 py-2 text-sm";
const pdfLabel = "flex flex-col gap-1 text-xs text-paper/65";

const rowButton =
  "rounded-full px-3 py-1.5 text-sm font-medium text-paper/80 active:bg-paper/[0.08]";
const accentButton =
  "rounded-full px-3 py-1.5 text-sm font-medium text-accent active:bg-paper/[0.08]";

export function FilesTab({ onError }: { onError: (message: string) => void }) {
  const items = useDownloadsStore((s) => s.items);
  const t = useT();
  const list = newestFirst(items);
  const anyFinished = items.some(isFinished);
  const pdfs = items.filter((item) => item.status === "done" && /\.pdf$/i.test(item.fileName));

  if (list.length === 0) {
    return (
      <div className="flex flex-col items-center gap-2 px-8 pt-12 text-center">
        <p className="text-base font-medium">{t("downloads.empty")}</p>
        <p className="max-w-xs text-sm leading-relaxed text-paper/55">{t("downloads.emptyBody")}</p>
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-3">
      {anyFinished && (
        <div className="flex justify-end">
          <button
            type="button"
            className={quietButton}
            onClick={() => {
              downloads.clearFinished().then(refresh, (error: unknown) => onError(String(error)));
            }}
          >
            {t("downloads.clearFinished")}
          </button>
        </div>
      )}
      <ul className="divide-y divide-hair overflow-hidden rounded-2xl border border-hair bg-paper/[0.04]">
        {list.map((download) => (
          <FileRow key={download.id} download={download} onError={onError} />
        ))}
      </ul>
      {pdfs.length > 0 && <PdfToolsPanel pdfs={pdfs} onError={onError} />}
    </div>
  );
}

function PdfToolsPanel({
  pdfs,
  onError,
}: {
  pdfs: Download[];
  onError: (message: string) => void;
}) {
  const t = useT();
  const [selected, setSelected] = useState<string[]>([]);
  const [pageText, setPageText] = useState("");
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<string | null>(null);
  const [aiAction, setAiAction] = useState<PdfAiAction>("ask");
  const [aiRequest, setAiRequest] = useState("");
  const [aiPreview, setAiPreview] = useState<PdfAiPreview | null>(null);
  const [aiAnswer, setAiAnswer] = useState<string | null>(null);
  const [signature, setSignature] = useState("");
  const [signaturePage, setSignaturePage] = useState("1");
  const [signatureX, setSignatureX] = useState("0.1");
  const [signatureY, setSignatureY] = useState("0.1");
  const [signatureWidth, setSignatureWidth] = useState("0.5");
  const run = (action: () => Promise<string[] | string>) => {
    setBusy(true);
    setResult(null);
    void action()
      .then(
        (names) => setResult(Array.isArray(names) ? names.join(", ") : names),
        (error: unknown) => onError(String(error)),
      )
      .finally(() => setBusy(false));
  };
  const prepareAi = async () => {
    if (selected.length !== 1) return;
    setBusy(true);
    setAiAnswer(null);
    try {
      if (aiPreview) await downloads.pdfAiCancel(aiPreview.id);
      setAiPreview(await downloads.pdfAiPrepare(selected[0], aiAction, aiRequest));
    } catch (error) {
      onError(String(error));
    } finally {
      setBusy(false);
    }
  };
  const sendAi = async () => {
    if (!aiPreview) return;
    setBusy(true);
    try {
      setAiAnswer(await downloads.pdfAiSend(aiPreview.id));
      setAiPreview(null);
    } catch (error) {
      onError(String(error));
    } finally {
      setAiPreview(null);
      setBusy(false);
    }
  };
  const cancelAi = async () => {
    if (!aiPreview) return;
    try {
      await downloads.pdfAiCancel(aiPreview.id);
      setAiPreview(null);
    } catch (error) {
      onError(String(error));
    }
  };
  const changeSelected = (id: string) => {
    if (aiPreview) {
      void downloads
        .pdfAiCancel(aiPreview.id)
        .then(undefined, (error: unknown) => onError(String(error)));
      setAiPreview(null);
    }
    setAiAnswer(null);
    setSelected((current) =>
      current.includes(id) ? current.filter((item) => item !== id) : [...current, id],
    );
  };
  const extractPages = parsePages(pageText);
  const signaturePosition = [signatureX, signatureY, signatureWidth].map(Number);
  const signaturePositionValid =
    signaturePosition.every(Number.isFinite) &&
    signaturePosition[0] >= 0 &&
    signaturePosition[0] + signaturePosition[2] <= 1 &&
    signaturePosition[1] >= 0 &&
    signaturePosition[1] <= 0.95 &&
    signaturePosition[2] >= 0.1 &&
    signaturePosition[2] <= 1;

  return (
    <section aria-label={t("downloads.pdfTools")}>
      <details className="group rounded-2xl border border-hair bg-paper/[0.04]">
        <summary className="flex cursor-pointer list-none items-center gap-3 px-4 py-3.5">
          <span className="min-w-0 flex-1">
            <span className="block text-base font-medium">{t("downloads.pdfTools")}</span>
            <span className="mt-0.5 block text-sm leading-snug text-paper/55">
              {t("downloads.pdfToolsNote")}
            </span>
          </span>
          <span
            aria-hidden="true"
            className="shrink-0 text-paper/45 transition-transform duration-200 group-open:rotate-180"
          >
            <DownIcon />
          </span>
        </summary>
        <div className="flex flex-col gap-3 border-t border-hair p-4">
          <fieldset className="flex max-h-32 flex-col gap-2 overflow-y-auto">
            <legend className="mb-2 text-xs text-paper/65">{t("downloads.pdfChoose")}</legend>
            {pdfs.map((pdf) => (
              <label key={pdf.id} className="flex min-w-0 items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  checked={selected.includes(pdf.id)}
                  disabled={busy}
                  onChange={() => changeSelected(pdf.id)}
                  className="accent-accent"
                />
                <span className="truncate">{pdf.fileName}</span>
              </label>
            ))}
          </fieldset>
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              className={accentButton}
              disabled={busy || selected.length < 2 || selected.length > 10}
              onClick={() => run(() => downloads.pdfMerge(selected))}
            >
              {t("downloads.pdfMerge")}
            </button>
            {selected.length === 1 && (
              <>
                <input
                  aria-label={t("downloads.pdfPages")}
                  value={pageText}
                  onChange={(event) => setPageText(event.currentTarget.value)}
                  placeholder={t("downloads.pdfPagesHint")}
                  className="min-w-0 flex-1 rounded-xl border border-hair bg-ink/40 px-3 py-2 text-sm"
                />
                <button
                  type="button"
                  className={accentButton}
                  disabled={busy || extractPages === null}
                  onClick={() =>
                    extractPages && run(() => downloads.pdfExtract(selected[0], extractPages))
                  }
                >
                  {t("downloads.pdfExtract")}
                </button>
                <button
                  type="button"
                  className={rowButton}
                  disabled={busy}
                  onClick={() => run(() => downloads.pdfSplit(selected[0]))}
                >
                  {t("downloads.pdfSplit")}
                </button>
              </>
            )}
            {selected.length === 1 && (
              <>
                <div className="flex flex-col gap-2 border-t border-hair pt-3">
                  <h3 className="text-sm font-semibold">{t("downloads.pdfAiTitle")}</h3>
                  <p className="text-xs text-paper/55">{t("downloads.pdfAiNote")}</p>
                  <div className="flex flex-wrap gap-2">
                    <select
                      aria-label={t("downloads.pdfAiAction")}
                      value={aiAction}
                      disabled={busy || aiPreview !== null}
                      onChange={(event) => setAiAction(event.currentTarget.value as PdfAiAction)}
                      className="rounded-xl border border-hair bg-ink/40 px-3 py-2 text-sm"
                    >
                      <option value="ask">{t("downloads.pdfAiAsk")}</option>
                      <option value="summarise">{t("downloads.pdfAiSummarise")}</option>
                      <option value="translate">{t("downloads.pdfAiTranslate")}</option>
                    </select>
                    <input
                      aria-label={t("downloads.pdfAiRequest")}
                      value={aiRequest}
                      disabled={busy || aiPreview !== null}
                      onChange={(event) => setAiRequest(event.currentTarget.value)}
                      placeholder={t(
                        aiAction === "translate"
                          ? "downloads.pdfAiLanguage"
                          : "downloads.pdfAiQuestion",
                      )}
                      className="min-w-0 flex-1 rounded-xl border border-hair bg-ink/40 px-3 py-2 text-sm"
                    />
                    <button
                      type="button"
                      className={accentButton}
                      disabled={busy || (aiAction !== "summarise" && !aiRequest.trim())}
                      onClick={() => void prepareAi()}
                    >
                      {t("downloads.pdfAiPrepare")}
                    </button>
                  </div>
                  {aiPreview && (
                    <div className="flex flex-col gap-2 rounded-xl border border-hair p-3">
                      <p className="text-xs text-paper/65">
                        {t("downloads.pdfAiPreviewInfo", {
                          provider: aiPreview.providerName,
                          model: aiPreview.model ?? "",
                          pages: aiPreview.pages,
                          chars: aiPreview.chars,
                          tokens: aiPreview.tokenEstimate,
                        })}
                      </p>
                      <pre className="max-h-48 overflow-auto whitespace-pre-wrap break-words rounded-lg bg-ink/40 p-2 text-xs">
                        {aiPreview.payload}
                      </pre>
                      <div className="flex gap-2">
                        <button
                          type="button"
                          className={accentButton}
                          disabled={busy}
                          onClick={() => void sendAi()}
                        >
                          {t("downloads.pdfAiSend")}
                        </button>
                        <button
                          type="button"
                          className={rowButton}
                          disabled={busy}
                          onClick={() => void cancelAi()}
                        >
                          {t("downloads.pdfAiCancel")}
                        </button>
                      </div>
                    </div>
                  )}
                  {aiAnswer && (
                    <pre
                      role="status"
                      className="max-h-64 overflow-auto whitespace-pre-wrap break-words text-sm"
                    >
                      {aiAnswer}
                    </pre>
                  )}
                </div>
                <div className="flex flex-col gap-2 border-t border-hair pt-3">
                  <h3 className="text-sm font-semibold">{t("downloads.pdfSign")}</h3>
                  <p className="text-xs text-paper/55">{t("downloads.pdfSignNote")}</p>
                  <div className="flex flex-wrap gap-2">
                    <label className={pdfLabel}>
                      {t("downloads.pdfSignPage")}
                      <input
                        aria-label={t("downloads.pdfSignPage")}
                        inputMode="numeric"
                        value={signaturePage}
                        onChange={(event) => setSignaturePage(event.currentTarget.value)}
                        className={`w-20 ${pdfField}`}
                      />
                    </label>
                    <label className={`min-w-40 flex-1 ${pdfLabel}`}>
                      {t("downloads.pdfSignText")}
                      <input
                        aria-label={t("downloads.pdfSignText")}
                        value={signature}
                        onChange={(event) => setSignature(event.currentTarget.value)}
                        className={pdfField}
                      />
                    </label>
                    {(
                      [
                        ["downloads.pdfSignX", signatureX, setSignatureX],
                        ["downloads.pdfSignY", signatureY, setSignatureY],
                        ["downloads.pdfSignWidth", signatureWidth, setSignatureWidth],
                      ] as const
                    ).map(([label, value, setValue]) => (
                      <label key={label} className={pdfLabel}>
                        {t(label)}
                        <input
                          aria-label={t(label)}
                          inputMode="decimal"
                          value={value}
                          onChange={(event) => setValue(event.currentTarget.value)}
                          className={`w-24 ${pdfField}`}
                        />
                      </label>
                    ))}
                    <button
                      type="button"
                      className={accentButton}
                      disabled={
                        busy ||
                        !signature.trim() ||
                        !Number.isInteger(Number(signaturePage)) ||
                        Number(signaturePage) < 1 ||
                        !signaturePositionValid
                      }
                      onClick={() =>
                        run(() =>
                          downloads.pdfSign(
                            selected[0],
                            Number(signaturePage),
                            Number(signatureX),
                            Number(signatureY),
                            Number(signatureWidth),
                            signature,
                          ),
                        )
                      }
                    >
                      {t("downloads.pdfSignApply")}
                    </button>
                  </div>
                </div>
              </>
            )}
          </div>
          {result && (
            <p role="status" className="text-xs text-paper/65">
              {t("downloads.pdfSaved", { names: result })}
            </p>
          )}
        </div>
      </details>
    </section>
  );
}

function parsePages(input: string): number[] | null {
  if (!input.trim()) return null;
  const pages: number[] = [];
  for (const part of input.split(",")) {
    const range = part.trim().match(/^(\d+)(?:\s*-\s*(\d+))?$/);
    if (!range) return null;
    const first = Number(range[1]);
    const last = Number(range[2] ?? range[1]);
    if (!Number.isSafeInteger(first) || !Number.isSafeInteger(last) || first < 1 || last < first) {
      return null;
    }
    for (let page = first; page <= last; page += 1) {
      pages.push(page);
      if (pages.length > 200) return null;
    }
  }
  return pages;
}

function statusLine(download: Download, t: Translate, locale: string): string {
  const { status, received, total, speed } = download;
  if (status === "queued") return t("downloads.statusQueued");
  if (status === "failed") return download.error ?? t("downloads.statusFailed");
  if (status === "cancelled") return t("downloads.statusCancelled");
  if (status === "done") return formatBytes(total ?? received, locale);
  const size = total
    ? `${formatBytes(received, locale)} / ${formatBytes(total, locale)}`
    : formatBytes(received, locale);
  if (status === "paused") return `${t("downloads.statusPaused")} · ${size}`;
  const eta = total ? formatEta(total - received, speed, locale) : null;
  return [size, speed > 0 ? formatSpeed(speed, locale) : null, eta].filter(Boolean).join(" · ");
}

function FileRow({
  download,
  onError,
}: {
  download: Download;
  onError: (message: string) => void;
}) {
  const t = useT();
  const locale = useApp(selectLocale);
  const [preview, setPreview] = useState<DownloadPreview | null>(null);
  const [previewing, setPreviewing] = useState(false);
  const done = download.status === "done";
  const progress = fraction(download);
  const canReveal = !isAndroid() && !isIos();
  const inlinePdf = supportsPdfViewer() && /\.pdf$/i.test(download.fileName);

  const run = (action: Promise<void>, after?: () => Promise<void>) => {
    action.then(after ?? (() => undefined), (error: unknown) => onError(String(error)));
  };
  const togglePreview = () => {
    if (previewing) {
      setPreviewing(false);
      return;
    }
    downloads.preview(download.id).then(
      (result) => {
        setPreview(result);
        setPreviewing(true);
      },
      (error: unknown) => onError(String(error)),
    );
  };

  return (
    <li className="flex flex-col gap-2 px-4 py-3">
      <div className="flex items-start gap-3">
        <span className="mt-0.5 shrink-0 rounded-md border border-hair px-1.5 py-0.5 text-[10px] font-medium text-paper/60 uppercase">
          {t(`downloads.kind.${download.kind}`)}
        </span>
        <div className="min-w-0 flex-1">
          <div className="truncate text-base font-medium">{download.fileName}</div>
          <div
            className={`text-sm tabular-nums ${
              download.status === "failed" ? "break-words text-danger" : "truncate text-paper/55"
            }`}
          >
            {statusLine(download, t, locale)}
            {download.private && ` · ${t("downloads.private")}`}
          </div>
        </div>
      </div>
      {isActive(download) && progress !== null && (
        <div
          role="progressbar"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={Math.round(progress * 100)}
          className="h-1.5 overflow-hidden rounded-full bg-paper/10"
        >
          <div className="h-full bg-accent" style={{ width: `${progress * 100}%` }} />
        </div>
      )}
      <div className="flex flex-wrap items-center justify-end gap-1">
        {isActive(download) && download.resumable && (
          <button
            type="button"
            className={rowButton}
            onClick={() => run(downloads.pause(download.id))}
          >
            {t("downloads.pause")}
          </button>
        )}
        {download.status === "paused" && (
          <button
            type="button"
            className={accentButton}
            onClick={() => run(downloads.resume(download.id))}
          >
            {t("downloads.resume")}
          </button>
        )}
        {(isActive(download) || download.status === "paused") && (
          <button
            type="button"
            className={rowButton}
            onClick={() => run(downloads.cancel(download.id))}
          >
            {t("common.cancel")}
          </button>
        )}
        {(download.status === "failed" || download.status === "cancelled") && (
          <button
            type="button"
            className={accentButton}
            onClick={() => run(downloads.resume(download.id))}
          >
            {t("downloads.retry")}
          </button>
        )}
        {done && (
          <>
            <button
              type="button"
              className={accentButton}
              onClick={() => (inlinePdf ? togglePreview() : run(downloads.open(download.id)))}
            >
              {inlinePdf && previewing ? t("downloads.hidePreview") : t("downloads.open")}
            </button>
            {canReveal && (
              <button
                type="button"
                className={rowButton}
                onClick={() => run(downloads.reveal(download.id))}
              >
                {t("downloads.reveal")}
              </button>
            )}
            {!inlinePdf && (
              <button type="button" className={rowButton} onClick={togglePreview}>
                {t(previewing ? "downloads.hidePreview" : "downloads.preview")}
              </button>
            )}
          </>
        )}
        {isFinished(download) && (
          <button
            type="button"
            className={rowButton}
            onClick={() =>
              run(downloads.remove(download.id), () => {
                forget(download.id);
                return Promise.resolve();
              })
            }
          >
            {t("downloads.remove")}
          </button>
        )}
      </div>
      {previewing && preview && (
        <PreviewBody preview={preview} title={download.fileName} pdfViewer={supportsPdfViewer()} />
      )}
    </li>
  );
}

function PreviewBody({
  preview,
  title,
  pdfViewer,
}: {
  preview: DownloadPreview;
  title: string;
  pdfViewer: boolean;
}) {
  const t = useT();
  if (preview.kind === "image") {
    return (
      <img src={preview.dataUri} alt="" className="max-h-72 w-full rounded-xl object-contain" />
    );
  }
  if (preview.kind === "text") {
    return (
      <pre className="max-h-60 overflow-auto rounded-xl bg-paper/[0.06] p-3 text-xs whitespace-pre-wrap">
        {preview.text}
      </pre>
    );
  }
  if (preview.kind === "pdf" && pdfViewer) {
    return <PdfViewer data={preview.data} title={title} />;
  }
  return <p className="text-sm text-paper/55">{t("downloads.previewNone")}</p>;
}
