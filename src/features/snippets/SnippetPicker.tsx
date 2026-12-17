import { useState } from "react";
import { describeError } from "../../i18n/errors";
import { useT } from "../../i18n/useT";
import { hostOf } from "../../shared/site";
import { Switch } from "../settings/Switch";
import { quietButton } from "../settings/ui";
import { useSnippets } from "./useSnippets";

interface SnippetPickerProps {
  url: string;
  onBack: () => void;
  onInserted: () => void;
}

/** Page tools sub-view: pick a snippet to insert into the page's focused field. */
export function SnippetPicker({ url, onBack, onInserted }: SnippetPickerProps) {
  const t = useT();
  const { settings, error, setTriggerSite, insert } = useSnippets();
  const [notice, setNotice] = useState<string | null>(null);
  const host = hostOf(url) ?? null;
  const override = host ? (settings?.triggerSites[host] ?? null) : null;

  const insertSnippet = async (id: string) => {
    try {
      if (await insert(url, id)) onInserted();
      else setNotice(t("snippets.noField"));
    } catch (failure) {
      setNotice(describeError(failure, t));
    }
  };

  const message = notice ?? (error ? describeError(error, t) : null);

  return (
    <section className="fixed inset-0 z-[100] flex flex-col bg-ink px-4 pt-[calc(var(--safe-top)+1rem)] pb-[calc(var(--safe-bottom)+1rem)] text-paper">
      <header className="flex items-center gap-3 border-b border-hair pb-3">
        <button type="button" className="rounded-full px-3 py-2 text-sm" onClick={onBack}>
          {t("common.back")}
        </button>
        <h1 className="text-lg font-semibold">{t("snippets.title")}</h1>
      </header>
      {settings && host && (
        <div className="flex flex-col gap-2 border-b border-hair py-3">
          <Switch
            label={t("snippets.siteTriggers")}
            description={t("snippets.siteTriggersNote")}
            checked={override ?? settings.triggers}
            onChange={(on) => void setTriggerSite(host, on)}
          />
          {override !== null && (
            <button
              type="button"
              className={`self-start ${quietButton}`}
              onClick={() => void setTriggerSite(host, null)}
            >
              {t("snippets.useGlobal")}
            </button>
          )}
        </div>
      )}
      <p className="py-3 text-sm text-paper/60">{t("snippets.insertHint")}</p>
      {settings && settings.snippets.length === 0 && (
        <p className="py-4 text-sm text-paper/60">{t("snippets.empty")}</p>
      )}
      {settings && settings.snippets.length > 0 && (
        <ul className="min-h-0 flex-1 divide-y divide-hair overflow-y-auto">
          {settings.snippets.map((snippet) => (
            <li key={snippet.id}>
              <button
                type="button"
                className="flex w-full flex-col items-start gap-1 py-3 text-start"
                onClick={() => void insertSnippet(snippet.id)}
              >
                <span className="block max-w-full truncate font-medium">{snippet.name}</span>
                <span className="block max-w-full truncate text-xs text-paper/60">
                  {snippet.text}
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
      {message && (
        <p role="alert" className="pt-2 text-sm text-danger">
          {message}
        </p>
      )}
    </section>
  );
}
