import { useRef, useState } from "react";
import { appError, useApp } from "../../app/store";
import type { MessageKey } from "../../i18n/messages";
import { useT } from "../../i18n/useT";
import { library, type UserCssConversion, type UserCssStatus } from "../../shared/ipc";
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
  const [conversion, setConversion] = useState<UserCssConversion | null>(null);
  const [tooLarge, setTooLarge] = useState(false);
  const [saved, setSaved] = useState(false);
  const [busy, setBusy] = useState(false);

  const chooseFile = async (file: File | undefined) => {
    if (!file) return;
    if (fileInput.current) fileInput.current.value = "";
    setSaved(false);
    setConversion(null);
    if (!usercssFileFits(file.size)) {
      setTooLarge(true);
      return;
    }
    setTooLarge(false);
    setBusy(true);
    try {
      setConversion(await library.usercssConvert(await file.text()));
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

  return (
    <Section title={t("usercss.title")} note={t("usercss.note")}>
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
        <ul className="mt-3 flex flex-col gap-1.5 text-sm text-paper/75">
          {conversion.report.map((line, index) => (
            <li key={index}>
              <span className="text-paper/50">{t(STATUS_KEYS[line.status])}: </span>
              {line.text}
            </li>
          ))}
        </ul>
      )}
      {conversion && !conversion.recipe && (
        <p role="alert" className="mt-2 text-sm text-danger">
          {t("usercss.nothing")}
        </p>
      )}
      {conversion?.recipe && !saved && (
        <button
          type="button"
          className={`${primaryButton} mt-3`}
          disabled={busy}
          onClick={() => void save()}
        >
          {t("usercss.save")}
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
