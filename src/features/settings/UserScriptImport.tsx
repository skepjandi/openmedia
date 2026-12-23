import { useEffect, useState } from "react";
import { appError, useApp } from "../../app/store";
import type { MessageKey } from "../../i18n/messages";
import { useT } from "../../i18n/useT";
import {
  library,
  type PreparedUserscriptReview,
  type UserScriptConversion,
  type UserScriptStatus,
} from "../../shared/ipc";
import { Section, primaryButton, quietButton } from "./ui";

const STATUS_KEYS: Record<UserScriptStatus, MessageKey> = {
  kept: "usercss.kept",
  dropped: "usercss.skipped",
  warning: "usercss.notice",
};

export function UserScriptImport() {
  const t = useT();
  const [prepared, setPrepared] = useState<PreparedUserscriptReview | null>(null);
  const [consent, setConsent] = useState(false);
  const [review, setReview] = useState("");
  const [conversion, setConversion] = useState<UserScriptConversion | null>(null);
  const reportError = useApp((s) => s.reportError);
  const loadSites = useApp((s) => s.loadSites);
  const [busy, setBusy] = useState(false);
  const [saved, setSaved] = useState(false);
  useEffect(() => {
    if (!prepared) return;
    return () => {
      void library.userscriptReviewCancel(prepared.id);
    };
  }, [prepared]);
  const choose = async (file?: File) => {
    if (!file) return;
    setConversion(null);
    setSaved(false);
    setPrepared(null);
    setConsent(false);
    setReview("");
    setBusy(true);
    try {
      setConversion(await library.userscriptConvert(await file.text()));
    } catch (error) {
      reportError(appError(error));
    } finally {
      setBusy(false);
    }
  };
  const save = async () => {
    if (!conversion?.recipe) return;
    setBusy(true);
    try {
      await library.usercssSave(conversion.recipe);
      setSaved(true);
      await loadSites();
    } catch (error) {
      reportError(appError(error));
    } finally {
      setBusy(false);
    }
  };
  const prepareReview = async () => {
    if (!conversion) return;
    setBusy(true);
    setReview("");
    try {
      setPrepared(await library.userscriptReviewPrepare(conversion.importId));
    } catch (error) {
      reportError(appError(error));
    } finally {
      setBusy(false);
    }
  };
  const sendReview = async () => {
    if (!prepared || !consent) return;
    setBusy(true);
    try {
      setReview(await library.userscriptReviewSend(prepared.id));
      setPrepared(null);
    } catch (error) {
      setPrepared(null);
      reportError(appError(error));
    } finally {
      setBusy(false);
    }
  };
  const cancelReview = () => {
    setPrepared(null);
    setConsent(false);
  };
  const rules = conversion?.recipe?.rules;
  const firstRule = Array.isArray(rules) ? rules[0] : null;
  const code =
    firstRule &&
    typeof firstRule === "object" &&
    "code" in firstRule &&
    typeof firstRule.code === "string"
      ? firstRule.code
      : "";
  return (
    <Section
      title={t("userscript.title")}
      collapseId="recipes.userscripts"
      defaultOpen={false}
      note={t("userscript.note")}
    >
      <label className={quietButton}>
        {t(busy ? "import.reading" : "userscript.choose")}
        <input
          className="hidden"
          type="file"
          accept=".js,text/javascript,application/javascript"
          disabled={busy}
          onChange={(e) => {
            void choose(e.currentTarget.files?.[0]);
            e.currentTarget.value = "";
          }}
        />
      </label>
      {conversion && (
        <>
          <ul className="mt-3 flex flex-col gap-1.5 text-sm text-paper/75">
            {conversion.report.map((line, i) => (
              <li key={i}>
                {t(STATUS_KEYS[line.status])}: {line.text}
              </li>
            ))}
          </ul>
          {conversion.findings.length > 0 && (
            <ul className="mt-2 text-sm text-danger">
              {conversion.findings.map((finding, i) => (
                <li key={i}>
                  {t("userscript.findingLine", { message: finding.message, line: finding.line })}
                </li>
              ))}
            </ul>
          )}
          {code && (
            <pre className="mt-3 max-h-64 overflow-auto whitespace-pre-wrap break-all rounded-lg border border-paper/15 bg-black/20 p-3 text-xs">
              {code}
            </pre>
          )}
          {conversion.recipe && !saved && (
            <button
              type="button"
              className={`${quietButton} mt-3`}
              disabled={busy}
              onClick={() => void prepareReview()}
            >
              {t("userscript.review")}
            </button>
          )}
          {prepared && (
            <div className="mt-3 rounded-lg border border-paper/15 p-3">
              <p className="text-sm text-paper/75">
                {t("userscript.reviewPayload", {
                  provider: prepared.providerName,
                  model: prepared.model ?? t("pageActions.defaultModel"),
                  chars: prepared.chars,
                  count: prepared.tokenEstimate,
                })}
              </p>
              <pre className="mt-2 max-h-64 overflow-auto whitespace-pre-wrap break-all rounded-lg bg-black/20 p-3 text-xs">
                {prepared.payload}
              </pre>
              <p className="mt-2 text-sm text-paper/75">{t("userscript.reviewNote")}</p>
              <label className="mt-2 flex items-start gap-2 text-sm">
                <input
                  type="checkbox"
                  checked={consent}
                  onChange={(event) => setConsent(event.currentTarget.checked)}
                />
                {t("userscript.reviewConsent")}
              </label>
              <div className="mt-3 flex gap-2">
                <button
                  type="button"
                  className={primaryButton}
                  disabled={busy || !consent}
                  onClick={() => void sendReview()}
                >
                  {t("userscript.reviewSend")}
                </button>
                <button
                  type="button"
                  className={quietButton}
                  disabled={busy}
                  onClick={cancelReview}
                >
                  {t("userscript.reviewCancel")}
                </button>
              </div>
            </div>
          )}
          {review && (
            <div className="mt-3 rounded-lg border border-paper/15 p-3">
              <h3 className="text-sm font-semibold">{t("userscript.reviewResult")}</h3>
              <pre className="mt-2 whitespace-pre-wrap break-words text-sm">{review}</pre>
              <p className="mt-2 text-xs text-paper/60">{t("userscript.reviewPending")}</p>
            </div>
          )}
          {conversion.recipe && !saved && (
            <button
              type="button"
              className={`${primaryButton} mt-3`}
              disabled={busy}
              onClick={() => void save()}
            >
              {t("userscript.accept")}
            </button>
          )}
          {saved && (
            <p role="status" className="mt-2 text-sm">
              {t("userscript.saved")}
            </p>
          )}
        </>
      )}
    </Section>
  );
}
