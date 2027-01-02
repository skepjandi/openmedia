import { useState } from "react";
import { describeError } from "../../i18n/errors";
import { useT } from "../../i18n/useT";
import { hostOf } from "../../shared/site";
import { Switch } from "../settings/Switch";
import { Group, quietButton } from "../settings/ui";
import { PanelScreen } from "../sheet/PanelScreen";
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
  const [busy, setBusy] = useState(false);
  const host = hostOf(url) ?? null;
  const override = host ? (settings?.triggerSites[host] ?? null) : null;

  const insertSnippet = async (id: string) => {
    setBusy(true);
    try {
      const result = await insert(url, id);
      if (result === "inserted") onInserted();
      else setNotice(t(result === "noField" ? "snippets.noField" : "snippets.unsupportedPage"));
    } catch (failure) {
      setNotice(describeError(failure, t));
    } finally {
      setBusy(false);
    }
  };

  const message = notice ?? (error ? describeError(error, t) : null);

  return (
    <PanelScreen title={t("snippets.title")} help={t("help.tool.snippets")} onBack={onBack}>
      <div className="space-y-4">
        {settings && host && (
          <div className="space-y-2">
            <Group>
              <Switch
                label={t("snippets.siteTriggers")}
                description={t("snippets.siteTriggersNote")}
                checked={override ?? settings.triggers}
                onChange={(on) => void setTriggerSite(host, on)}
              />
            </Group>
            {override !== null && (
              <button
                type="button"
                className={quietButton}
                onClick={() => void setTriggerSite(host, null)}
              >
                {t("snippets.useGlobal")}
              </button>
            )}
          </div>
        )}
        <p className="px-1 text-sm text-paper/60">{t("snippets.insertHint")}</p>
        {settings && settings.snippets.length === 0 && (
          <p className="px-1 py-2 text-sm text-paper/60">
            {t("snippets.emptyPicker", {
              settings: t("settings.title"),
              controls: t("settings.navControls"),
              snippets: t("snippets.title"),
            })}
          </p>
        )}
        {settings && settings.snippets.length > 0 && (
          <Group>
            {settings.snippets.map((snippet) => (
              <button
                key={snippet.id}
                type="button"
                disabled={busy}
                className="flex min-h-11 w-full flex-col items-start gap-0.5 px-4 py-3 text-start active:bg-paper/[0.05]"
                onClick={() => void insertSnippet(snippet.id)}
              >
                <span className="block max-w-full truncate text-base font-medium">
                  {snippet.name}
                </span>
                <span className="block max-w-full truncate text-sm text-paper/55">
                  {snippet.text}
                </span>
              </button>
            ))}
          </Group>
        )}
        {message && (
          <p role="alert" className="px-1 text-sm text-danger">
            {message}
          </p>
        )}
      </div>
    </PanelScreen>
  );
}
