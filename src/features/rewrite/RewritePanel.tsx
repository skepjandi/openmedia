import { useState } from "react";
import { describeError } from "../../i18n/errors";
import type { MessageKey } from "../../i18n/messages";
import { useT } from "../../i18n/useT";
import {
  assistantRewrite,
  type PreparedRewrite,
  type RewriteAction,
  type RewriteOutcome,
  type RewriteResult,
} from "../../shared/ipc";
import { isStorelessDesktop } from "../../shared/platform";
import { ProRow } from "../paywall/ProRow";
import { useEntitlementStore } from "../paywall/store";
import { field, primaryButton, quietButton } from "../settings/ui";
import { PanelScreen } from "../sheet/PanelScreen";

const ACTIONS: RewriteAction[] = ["rewrite", "shorten", "fixGrammar", "translate"];

const ACTION_KEYS = {
  rewrite: "rewrite.action.rewrite",
  shorten: "rewrite.action.shorten",
  fixGrammar: "rewrite.action.fixGrammar",
  translate: "rewrite.action.translate",
} as const satisfies Record<RewriteAction, MessageKey>;

const OUTCOME_KEYS = {
  written: "rewrite.written",
  moved: "rewrite.moved",
  changed: "rewrite.changed",
  unsupported: "rewrite.unsupported",
} as const satisfies Record<RewriteOutcome, MessageKey>;

/** A sent rewrite. `editable` says whether the source can be replaced on the page. */
interface Rewritten extends RewriteResult {
  editable: boolean;
}

/**
 * Page tools sub-view: rewrite, shorten, fix, or translate the page's selection or focused field.
 * Nothing leaves the device until the preview is shown and the user confirms.
 */
export function RewritePanel({ onBack }: { onBack: () => void }) {
  const t = useT();
  const hasPro = useEntitlementStore((state) => state.status === "pro");
  const isPro = isStorelessDesktop() || hasPro;
  const [action, setAction] = useState<RewriteAction>("rewrite");
  const [targetLanguage, setTargetLanguage] = useState("");
  const [customInstruction, setCustomInstruction] = useState("");
  const [preview, setPreview] = useState<PreparedRewrite | null>(null);
  const [consent, setConsent] = useState(false);
  const [rewritten, setRewritten] = useState<Rewritten | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const prepare = async () => {
    setError(null);
    setNotice(null);
    setConsent(false);
    setRewritten(null);
    try {
      const language = action === "translate" ? targetLanguage.trim() : null;
      setPreview(await assistantRewrite.prepare(action, language, customInstruction));
    } catch (failure) {
      setError(describeError(failure, t));
    }
  };

  const send = async () => {
    if (!preview || !consent) return;
    setError(null);
    setBusy(true);
    try {
      const result = await assistantRewrite.send(preview.id);
      setRewritten({ ...result, editable: preview.editable });
      setPreview(null);
      setConsent(false);
    } catch (failure) {
      setError(describeError(failure, t));
    } finally {
      setBusy(false);
    }
  };

  const accept = async () => {
    if (!rewritten) return;
    setError(null);
    setBusy(true);
    try {
      const outcome = await assistantRewrite.apply(rewritten.id);
      setNotice(t(OUTCOME_KEYS[outcome]));
      if (outcome === "written") setRewritten(null);
    } catch (failure) {
      setError(describeError(failure, t));
    } finally {
      setBusy(false);
    }
  };

  const copy = async () => {
    if (!rewritten) return;
    setError(null);
    try {
      await navigator.clipboard.writeText(rewritten.text);
      setNotice(t("rewrite.copied"));
    } catch (failure) {
      setError(describeError(failure, t));
    }
  };

  const back = () => {
    const pending = preview?.id ?? rewritten?.id;
    if (pending) void assistantRewrite.cancel(pending).catch(() => {});
    onBack();
  };

  return (
    <PanelScreen title={t("rewrite.title")} help={t("help.tool.rewrite")} onBack={back}>
      <div className="space-y-4">
        {!isPro && <ProRow />}
        <p className="text-sm text-paper/60">{t("rewrite.hint")}</p>
        <div role="group" className="flex flex-wrap gap-2">
          {ACTIONS.map((option) => (
            <button
              key={option}
              type="button"
              aria-pressed={action === option}
              disabled={!isPro}
              onClick={() => setAction(option)}
              className={`rounded-full border px-4 py-2 text-sm font-medium disabled:opacity-40 ${
                action === option
                  ? "border-accent bg-accent/15 text-paper"
                  : "border-hair text-paper/80"
              }`}
            >
              {t(ACTION_KEYS[option])}
            </button>
          ))}
        </div>
        {action === "translate" && (
          <label className="flex flex-col gap-1 text-sm">
            {t("pageTools.translateTo")}
            <input
              value={targetLanguage}
              onChange={(event) => setTargetLanguage(event.target.value)}
              maxLength={60}
              className={field}
            />
          </label>
        )}
        <label className="flex flex-col gap-1 text-sm">
          {t("rewrite.customInstruction")}
          <textarea
            value={customInstruction}
            onChange={(event) => setCustomInstruction(event.target.value)}
            maxLength={500}
            rows={3}
            className={field}
          />
        </label>
        <button
          type="button"
          disabled={!isPro || (action === "translate" && !targetLanguage.trim())}
          onClick={() => void prepare()}
          className={quietButton}
        >
          {t("pageTools.previewRequest")}
        </button>
        {preview && (
          <div className="space-y-2">
            <p className="text-sm text-paper/60">
              {t(preview.scope === "selection" ? "rewrite.scopeSelection" : "rewrite.scopeField")}
            </p>
            <p className="text-sm">
              {preview.model
                ? t("pageTools.previewSentToModel", {
                    provider: preview.providerName,
                    model: preview.model,
                  })
                : t("pageTools.previewSentTo", { provider: preview.providerName })}
            </p>
            <pre className="max-h-48 overflow-auto whitespace-pre-wrap rounded-lg bg-paper/10 p-2 text-xs">
              {preview.payload}
            </pre>
            <p className="text-xs text-paper/60">
              {t("rewrite.tokens", { tokens: preview.tokenEstimate })}
            </p>
            <label className="flex items-start gap-2 text-sm">
              <input
                type="checkbox"
                checked={consent}
                onChange={(event) => setConsent(event.target.checked)}
              />
              {t("pageTools.sendPreview")}
            </label>
            <button
              type="button"
              disabled={!consent || busy}
              onClick={() => void send()}
              className={primaryButton}
            >
              {t("rewrite.getResult")}
            </button>
          </div>
        )}
        {rewritten && (
          <div className="space-y-2">
            <h2 className="text-sm font-semibold">{t("rewrite.result")}</h2>
            <p className="whitespace-pre-wrap rounded-lg bg-paper/10 p-3 text-sm">
              {rewritten.text}
            </p>
            {!rewritten.editable && (
              <p className="text-sm text-paper/60">{t("rewrite.readOnly")}</p>
            )}
            <div className="flex flex-wrap gap-2">
              {rewritten.editable && (
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void accept()}
                  className={quietButton}
                >
                  {t("rewrite.accept")}
                </button>
              )}
              <button type="button" onClick={() => void copy()} className={quietButton}>
                {t("rewrite.copy")}
              </button>
            </div>
          </div>
        )}
        {notice && <p className="text-sm text-paper/60">{notice}</p>}
        {error && (
          <p role="alert" className="text-sm text-danger">
            {error}
          </p>
        )}
      </div>
    </PanelScreen>
  );
}
