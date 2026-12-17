import { useEffect, useRef, useState } from "react";
import { appError, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { library, type UserFiltersReport } from "../../shared/ipc";
import { Screen } from "../../shared/Screen";
import { filtersTooLong, fitsFiltersLimit, ruleLineCount, withImportedRules } from "./myFilters";
import { NavRow } from "./SiteParts";
import { Group, Section, field, primaryButton, quietButton } from "./ui";

/** The row in Settings that opens the page where the reader writes their own block and hide rules. */
export function MyFiltersLink() {
  const openSheet = useApp((s) => s.openSheet);
  const hasFilters = useApp((s) => s.state?.userFilters ?? false);
  const t = useT();

  return (
    <Group>
      <NavRow
        title={t("settings.myFilters")}
        note={hasFilters ? t("settings.myFiltersOn") : t("settings.myFiltersNote")}
        onClick={() => openSheet("my-filters")}
      />
    </Group>
  );
}

/**
 * The reader's own filter rules: one per line, for example `||ads.example.com^` to block a host or
 * `example.com##.banner` to hide an element. Scripts, redirects, header changes and procedural
 * rules are left out, and the text stays on this device.
 */
export function MyFiltersScreen() {
  const open = useApp((s) => s.sheet === "my-filters");
  const closeSheet = useApp((s) => s.closeSheet);
  const parent = useApp((s) => s.sheetParent);
  const setUserFilters = useApp((s) => s.setUserFilters);
  const reportError = useApp((s) => s.reportError);
  const t = useT();
  const [text, setText] = useState<string | null>(null);
  const [report, setReport] = useState<UserFiltersReport | null>(null);
  const [busy, setBusy] = useState(false);
  const [importFailed, setImportFailed] = useState(false);
  const fileInput = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!open) return;
    let current = true;
    library
      .getUserFilters()
      .then((saved) => {
        if (current) setText(saved);
      })
      .catch((error: unknown) => reportError(appError(error)));
    return () => {
      current = false;
    };
  }, [open, reportError]);

  if (!open || text === null) return null;

  const tooLong = filtersTooLong(text);
  const edit = (next: string) => {
    setText(next);
    setReport(null);
  };
  const importFile = async (file: File | undefined) => {
    if (!file) return;
    if (fileInput.current) fileInput.current.value = "";
    if (!fitsFiltersLimit(file.size)) {
      setImportFailed(true);
      return;
    }
    try {
      edit(withImportedRules(text, await file.text()));
      setImportFailed(false);
    } catch {
      setImportFailed(true);
    }
  };
  const check = async () => {
    setBusy(true);
    try {
      setReport(await library.checkUserFilters(text));
    } catch (error) {
      reportError(appError(error));
    } finally {
      setBusy(false);
    }
  };
  const save = async () => {
    setBusy(true);
    setReport(await setUserFilters(text));
    setBusy(false);
  };

  return (
    <Screen
      title={t("settings.myFilters")}
      subtitle={t("settings.myFiltersSubtitle")}
      closeLabel={t(parent === "settings" ? "common.back" : "settings.close")}
      onClose={closeSheet}
      back={parent === "settings"}
    >
      <Section title={t("settings.myFilters")} note={t("settings.myFiltersRefusedNote")}>
        <textarea
          aria-label={t("settings.myFilters")}
          className={`${field} min-h-56 font-mono text-sm`}
          value={text}
          rows={10}
          placeholder={t("settings.myFiltersPlaceholder")}
          spellCheck={false}
          autoCapitalize="off"
          autoCorrect="off"
          onChange={(event) => edit(event.target.value)}
        />
        {tooLong && (
          <p role="alert" className="mt-2 text-sm text-danger">
            {t("settings.myFiltersTooLong")}
          </p>
        )}
        {report && (
          <p role="status" className="mt-2 text-sm text-paper/75">
            {t("settings.myFiltersReport", {
              accepted: report.accepted,
              refused: report.refused,
              rules: report.rules,
            })}
          </p>
        )}
        {importFailed && (
          <p role="alert" className="mt-2 text-sm text-danger">
            {t("settings.myFiltersImportFailed")}
          </p>
        )}
        <div className="mt-3 flex flex-wrap gap-2">
          <button
            type="button"
            className={quietButton}
            disabled={busy}
            onClick={() => fileInput.current?.click()}
          >
            {t("settings.myFiltersImport")}
          </button>
          <input
            ref={fileInput}
            className="hidden"
            type="file"
            accept="text/plain,.txt,.list"
            aria-label={t("settings.myFiltersImport")}
            onChange={(event) => void importFile(event.currentTarget.files?.[0])}
          />
          <button
            type="button"
            className={quietButton}
            disabled={busy || tooLong || ruleLineCount(text) === 0}
            onClick={() => void check()}
          >
            {t("settings.myFiltersCheck")}
          </button>
          <button
            type="button"
            className={primaryButton}
            disabled={busy || tooLong}
            onClick={() => void save()}
          >
            {t("settings.myFiltersSave")}
          </button>
        </div>
      </Section>
    </Screen>
  );
}
