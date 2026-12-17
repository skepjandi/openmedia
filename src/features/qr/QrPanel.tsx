import { useEffect, useMemo, useRef, useState } from "react";
import { useApp } from "../../app/store";
import { describeError } from "../../i18n/errors";
import type { MessageKey } from "../../i18n/messages";
import { useT } from "../../i18n/useT";
import { cleanOrKeep } from "../../shared/clipboard";
import { Segmented } from "../settings/Segmented";
import { quietButton } from "../settings/ui";
import { qrPngBlob, qrSvg, tryEncodeQr, type QrMatrix } from "./qrCode";
import { decodeQrImage } from "./qrReader";
import { describeScan, openScannedAddress, type ScanResult, type ScanWarning } from "./scanResult";

type Mode = "make" | "read";

const WARNING_KEYS: Record<ScanWarning, MessageKey> = {
  plainHttp: "qr.warnPlainHttp",
  shortener: "qr.warnShortener",
  punycode: "qr.warnPunycode",
};

interface QrPanelProps {
  url: string | null;
  onBack: () => void;
  onDone: () => void;
}

/** Page tools sub-view: make a QR code for the page or any text, or read one from an image. */
export function QrPanel({ url, onBack, onDone }: QrPanelProps) {
  const t = useT();
  const [mode, setMode] = useState<Mode>("make");

  return (
    <section className="fixed inset-0 z-[100] flex flex-col bg-ink px-4 pt-[calc(var(--safe-top)+1rem)] pb-[calc(var(--safe-bottom)+1rem)] text-paper">
      <header className="flex items-center gap-3 border-b border-hair pb-3">
        <button type="button" className="rounded-full px-3 py-2 text-sm" onClick={onBack}>
          {t("common.back")}
        </button>
        <h1 className="text-lg font-semibold">{t("qr.title")}</h1>
      </header>
      <div className="py-3">
        <Segmented
          label={t("qr.title")}
          value={mode}
          options={[
            { value: "make", label: t("qr.make") },
            { value: "read", label: t("qr.read") },
          ]}
          onChange={setMode}
        />
      </div>
      {mode === "make" ? <MakeCode url={url} /> : <ReadCode onDone={onDone} />}
    </section>
  );
}

function MakeCode({ url }: { url: string | null }) {
  const t = useT();
  const [text, setText] = useState("");
  const [notice, setNotice] = useState<string | null>(null);
  const matrix = useMemo(() => (text === "" ? null : tryEncodeQr(text)), [text]);
  const src = useMemo(
    () => (matrix ? `data:image/svg+xml;charset=utf-8,${encodeURIComponent(qrSvg(matrix))}` : null),
    [matrix],
  );

  useEffect(() => {
    if (url === null) return;
    let current = true;
    void cleanOrKeep(url).then((clean) => {
      if (current) setText(clean);
    });
    return () => {
      current = false;
    };
  }, [url]);

  const savePng = async (code: QrMatrix) => {
    try {
      const href = URL.createObjectURL(await qrPngBlob(code));
      const link = document.createElement("a");
      link.href = href;
      link.download = "qr-code.png";
      link.click();
      setTimeout(() => URL.revokeObjectURL(href), 1000);
    } catch (failure) {
      setNotice(describeError(failure, t));
    }
  };

  const copyImage = async (code: QrMatrix) => {
    try {
      await navigator.clipboard.write([new ClipboardItem({ "image/png": qrPngBlob(code) })]);
      setNotice(t("qr.imageCopied"));
    } catch (failure) {
      setNotice(describeError(failure, t));
    }
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto py-2">
      <label className="flex flex-col gap-2 text-sm">
        <span className="text-paper/60">{t("qr.textLabel")}</span>
        <textarea
          rows={3}
          value={text}
          onChange={(event) => {
            setText(event.target.value);
            setNotice(null);
          }}
          className="rounded-xl border border-hair bg-transparent p-3 text-paper"
        />
      </label>
      {text === "" && <p className="text-sm text-paper/60">{t("qr.empty")}</p>}
      {text !== "" && matrix === null && <p className="text-sm text-paper/80">{t("qr.tooLong")}</p>}
      {src && (
        <img
          src={src}
          alt={t("qr.preview")}
          className="mx-auto w-64 max-w-full rounded-lg bg-white p-3"
        />
      )}
      {matrix && (
        <div className="flex flex-wrap justify-center gap-2">
          {typeof ClipboardItem !== "undefined" && (
            <button type="button" className={quietButton} onClick={() => void copyImage(matrix)}>
              {t("qr.copyImage")}
            </button>
          )}
          <button type="button" className={quietButton} onClick={() => void savePng(matrix)}>
            {t("qr.savePng")}
          </button>
        </div>
      )}
      {notice && (
        <p role="status" className="text-center text-sm text-paper/70">
          {notice}
        </p>
      )}
    </div>
  );
}

function ReadCode({ onDone }: { onDone: () => void }) {
  const t = useT();
  const openAddress = useApp((state) => state.openAddress);
  const fileRef = useRef<HTMLInputElement>(null);
  const [scan, setScan] = useState<ScanResult | null>(null);
  const [asking, setAsking] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  const readFile = async (file: Blob) => {
    setAsking(false);
    setScan(null);
    try {
      const payload = await decodeQrImage(file);
      if (payload === null) {
        setNotice(t("qr.noCode"));
        return;
      }
      setNotice(null);
      setScan(describeScan(payload));
    } catch {
      setNotice(t("qr.unreadable"));
    }
  };

  const copyText = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setNotice(t("qr.copied"));
    } catch (failure) {
      setNotice(describeError(failure, t));
    }
  };

  const openConfirmed = (result: ScanResult) => {
    openScannedAddress(result, true, (address) => void openAddress(address));
    onDone();
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto py-2">
      <input
        ref={fileRef}
        type="file"
        accept="image/*"
        className="hidden"
        onChange={(event) => {
          const file = event.target.files?.[0];
          event.target.value = "";
          if (file) void readFile(file);
        }}
      />
      <button
        type="button"
        className={`self-center ${quietButton}`}
        onClick={() => fileRef.current?.click()}
      >
        {t("qr.chooseImage")}
      </button>
      {notice && (
        <p role="status" className="text-center text-sm text-paper/70">
          {notice}
        </p>
      )}
      {scan?.kind === "address" && (
        <div className="flex flex-col gap-3 rounded-xl border border-hair p-4 text-sm">
          <p className="font-medium">{t("qr.foundAddress")}</p>
          <p className="break-all text-paper/80">{scan.address}</p>
          <p className="text-paper/60">{t("qr.host", { host: scan.host })}</p>
          {scan.warnings.map((warning) => (
            <p key={warning} className="text-paper/80">
              {t(WARNING_KEYS[warning])}
            </p>
          ))}
          {asking ? (
            <div className="flex flex-col gap-2">
              <p>{t("qr.confirmOpen", { host: scan.host })}</p>
              <div className="flex gap-2">
                <button type="button" className={quietButton} onClick={() => openConfirmed(scan)}>
                  {t("qr.open")}
                </button>
                <button type="button" className={quietButton} onClick={() => setAsking(false)}>
                  {t("common.cancel")}
                </button>
              </div>
            </div>
          ) : (
            <button
              type="button"
              className={`self-start ${quietButton}`}
              onClick={() => setAsking(true)}
            >
              {t("qr.openAddress")}
            </button>
          )}
        </div>
      )}
      {scan?.kind === "text" && (
        <div className="flex flex-col gap-3 rounded-xl border border-hair p-4 text-sm">
          <p className="font-medium">{t("qr.foundText")}</p>
          <p className="break-all text-paper/80">{scan.text}</p>
          <button
            type="button"
            className={`self-start ${quietButton}`}
            onClick={() => void copyText(scan.text)}
          >
            {t("qr.copyText")}
          </button>
        </div>
      )}
    </div>
  );
}
