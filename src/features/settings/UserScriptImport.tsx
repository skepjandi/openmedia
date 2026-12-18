import { useState } from "react";
import { appError, useApp } from "../../app/store";
import { library, type UserScriptConversion } from "../../shared/ipc";
import { Section, primaryButton, quietButton } from "./ui";

export function UserScriptImport() {
  const [conversion, setConversion] = useState<UserScriptConversion | null>(null);
  const reportError = useApp((s) => s.reportError);
  const loadSites = useApp((s) => s.loadSites);
  const [busy, setBusy] = useState(false);
  const [saved, setSaved] = useState(false);
  const choose = async (file?: File) => {
    if (!file) return;
    setConversion(null);
    setSaved(false);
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
      title="Userscripts"
      note="Import a .user.js as your personal script. Review the code and reported powers before saving; it runs only after you accept."
    >
      <label className={quietButton}>
        {busy ? "Reading…" : "Choose .user.js"}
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
                {line.status}: {line.text}
              </li>
            ))}
          </ul>
          {conversion.findings.length > 0 && (
            <ul className="mt-2 text-sm text-danger">
              {conversion.findings.map((finding, i) => (
                <li key={i}>
                  {finding.message} (line {finding.line})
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
              className={`${primaryButton} mt-3`}
              disabled={busy}
              onClick={() => void save()}
            >
              Accept and save personal script
            </button>
          )}
          {saved && (
            <p role="status" className="mt-2 text-sm">
              Saved. The script is now active for its matching pages.
            </p>
          )}
        </>
      )}
    </Section>
  );
}
