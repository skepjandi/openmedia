import { useEffect, useRef, useState } from "react";
import { appError, useApp } from "../../app/store";
import type { MessageKey } from "../../i18n/messages";
import { useT } from "../../i18n/useT";
import {
  library,
  type PreparedUserCss,
  type UserCssConversion,
  type UserCssProposal,
  type UserCssStatus,
} from "../../shared/ipc";
import { Section, primaryButton, quietButton } from "./ui";
import { usercssFileFits } from "./usercssLimit";

const STATUS_KEYS: Record<UserCssStatus, MessageKey> = {
  converted: "usercss.kept",
  skipped: "usercss.skipped",
  note: "usercss.notice",
};

/**
 * Turns a Stylus `.user.css` style into one of the reader's own recipes. The file is read on this
 * device and only converted until the reader chooses Save, which validates it again before saving.
 */
export function UserCssImport() {
  const t = useT();
  const reportError = useApp((s) => s.reportError);
  const loadSites = useApp((s) => s.loadSites);
  const fileInput = useRef<HTMLInputElement>(null);
  const source = useRef<string | null>(null);
  const [conversion, setConversion] = useState<UserCssConversion | null>(null);
  const [prepared, setPrepared] = useState<PreparedUserCss | null>(null);
  const [proposal, setProposal] = useState<UserCssProposal | null>(null);
  const [assistantOpen, setAssistantOpen] = useState(false);
  const [consent, setConsent] = useState(false);
  const [tooLarge, setTooLarge] = useState(false);
  const [saved, setSaved] = useState(false);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!prepared) return;
    return () => {
      void library.usercssAiCancel(prepared.id);
    };
  }, [prepared]);

  const chooseFile = async (file: File | undefined) => {
    if (!file) return;
    if (fileInput.current) fileInput.current.value = "";
    source.current = null;
    setPrepared(null);
    setProposal(null);
    setAssistantOpen(false);
    setSaved(false);
    setConversion(null);
    if (!usercssFileFits(file.size)) {
      setTooLarge(true);
      return;
    }
    setTooLarge(false);
    setBusy(true);
    try {
      const text = await file.text();
      source.current = text;
      setConversion(await library.usercssConvert(text));
    } catch (error) {
      reportError(appError(error));
    } finally {
      setBusy(false);
    }
  };

  const prepareAssistant = async () => {
    if (!source.current) return;
    setBusy(true);
    setProposal(null);
    try {
      setPrepared(await library.usercssAiPrepare(source.current));
      setAssistantOpen(true);
      setConsent(sessionStorage.getItem("openmedia.usercssAssistantConsent") === "true");
    } catch (error) {
      reportError(appError(error));
    } finally {
      setBusy(false);
    }
  };

  const sendAssistant = async () => {
    if (
      !prepared ||
      (!consent && sessionStorage.getItem("openmedia.usercssAssistantConsent") !== "true")
    )
      return;
    setBusy(true);
    try {
      if (consent) sessionStorage.setItem("openmedia.usercssAssistantConsent", "true");
      setProposal(await library.usercssAiSend(prepared.id));
      setPrepared(null);
    } catch (error) {
      setPrepared(null);
      setAssistantOpen(false);
      reportError(appError(error));
    } finally {
      setBusy(false);
    }
  };

  const cancelAssistant = () => {
    setPrepared(null);
    setAssistantOpen(false);
  };

  const save = async () => {
    const recipe = proposal?.recipe ?? conversion?.recipe;
    if (!recipe) return;
    setBusy(true);
    try {
      await library.usercssSave(recipe);
      setSaved(true);
      await loadSites();
    } catch (error) {
      reportError(appError(error));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Section
      title={t("usercss.title")}
      note={t("usercss.note")}
      collapseId="recipes.usercss"
      defaultOpen={false}
    >
      <div className="flex flex-wrap gap-2">
        <button
          type="button"
          className={quietButton}
          disabled={busy}
          onClick={() => fileInput.current?.click()}
        >
          {t("usercss.import")}
        </button>
        <input
          ref={fileInput}
          className="hidden"
          type="file"
          accept=".css,text/css"
          aria-label={t("usercss.import")}
          onChange={(event) => void chooseFile(event.currentTarget.files?.[0])}
        />
      </div>
      {tooLarge && (
        <p role="alert" className="mt-2 text-sm text-danger">
          {t("usercss.tooLarge")}
        </p>
      )}
      {conversion && (
        <>
          <ul className="mt-3 flex flex-col gap-1.5 text-sm text-paper/75">
            {conversion.report.map((line, index) => (
              <li key={index}>
                <span className="text-paper/50">{t(STATUS_KEYS[line.status])}: </span>
                {line.text}
              </li>
            ))}
          </ul>
          {conversion.report.some((line) => line.status === "skipped") && (
            <div className="mt-3">
              {!assistantOpen ? (
                <button
                  type="button"
                  className={quietButton}
                  disabled={busy}
                  onClick={() => void prepareAssistant()}
                >
                  {t("usercss.assistant")}
                </button>
              ) : prepared ? (
                <UserCssAssistantPanel
                  prepared={prepared}
                  consent={consent}
                  busy={busy}
                  onConsentChange={setConsent}
                  onSend={() => void sendAssistant()}
                  onCancel={cancelAssistant}
                />
              ) : null}
            </div>
          )}
          {proposal && (
            <pre className="mt-3 max-h-64 overflow-auto whitespace-pre-wrap break-all rounded-lg border border-paper/15 bg-black/20 p-3 text-xs">
              {JSON.stringify(proposal.recipe, null, 2)}
            </pre>
          )}
        </>
      )}
      {conversion && !conversion.recipe && !proposal && (
        <p role="alert" className="mt-2 text-sm text-danger">
          {t("usercss.nothing")}
        </p>
      )}
      {(proposal || conversion?.recipe) && !saved && (
        <button
          type="button"
          className={`${primaryButton} mt-3`}
          disabled={busy}
          onClick={() => void save()}
        >
          {proposal ? t("usercss.accept") : t("usercss.save")}
        </button>
      )}
      {saved && (
        <p role="status" className="mt-2 text-sm text-paper/75">
          {t("usercss.saved")}
        </p>
      )}
    </Section>
  );
}

export function UserCssAssistantPanel({
  prepared,
  consent,
  busy,
  onConsentChange,
  onSend,
  onCancel,
}: {
  prepared: PreparedUserCss;
  consent: boolean;
  busy: boolean;
  onConsentChange: (consent: boolean) => void;
  onSend: () => void;
  onCancel: () => void;
}) {
  const t = useT();
  return (
    <div className="rounded-lg border border-paper/15 p-3">
      <p className="text-sm">
        {t("usercss.assistantPreview", {
          provider: prepared.providerName,
          model: prepared.model ?? "",
        })}
      </p>
      <pre className="mt-2 max-h-48 overflow-auto whitespace-pre-wrap break-all rounded bg-black/20 p-2 text-xs">
        {prepared.payload}
      </pre>
      <p className="mt-2 text-xs text-paper/60">
        {t("usercss.assistantChars", { count: prepared.chars })}
      </p>
      <label className="mt-2 flex items-start gap-2 text-sm">
        <input
          type="checkbox"
          checked={consent}
          onChange={(event) => onConsentChange(event.currentTarget.checked)}
        />
        {t("usercss.assistantConsent")}
      </label>
      <div className="mt-3 flex flex-wrap gap-2">
        <button
          type="button"
          className={primaryButton}
          disabled={!consent || busy}
          onClick={onSend}
        >
          {t("usercss.assistantSend")}
        </button>
        <button type="button" className={quietButton} disabled={busy} onClick={onCancel}>
          {t("usercss.cancel")}
        </button>
      </div>
    </div>
  );
}
