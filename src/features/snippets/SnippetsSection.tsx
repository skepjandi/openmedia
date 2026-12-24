import { useState } from "react";
import { describeError } from "../../i18n/errors";
import { useT } from "../../i18n/useT";
import type { Snippet } from "../../shared/ipc";
import { confirmDelete } from "../confirm/confirmAction";
import { Switch } from "../settings/Switch";
import { Group, Section, dangerButton, field, primaryButton, quietButton } from "../settings/ui";
import { useSnippets } from "./useSnippets";

const blankSnippet: Snippet = { id: "", name: "", text: "" };

/** Settings section: the global typed-trigger switch and the snippet list with its editor. */
export function SnippetsSection() {
  const t = useT();
  const { settings, error, save, remove, setTriggers } = useSnippets();
  const [draft, setDraft] = useState<Snippet | null>(null);

  return (
    <Section
      title={t("snippets.title")}
      note={t("snippets.note")}
      collapseId="settings.snippets"
      defaultOpen={false}
    >
      <div className="flex flex-col gap-3">
        {settings && (
          <Group>
            <Switch
              label={t("snippets.triggersOn")}
              description={t("snippets.triggersOnNote")}
              checked={settings.triggers}
              onChange={(on) => void setTriggers(on)}
            />
          </Group>
        )}
        {settings && (
          <Group>
            {settings.snippets.length === 0 && (
              <p className="px-4 py-3 text-sm opacity-70">{t("snippets.empty")}</p>
            )}
            {settings.snippets.map((snippet) => (
              <button
                key={snippet.id}
                type="button"
                className="flex w-full items-center justify-between gap-3 px-4 py-3 text-start"
                onClick={() => setDraft(snippet)}
              >
                <span className="min-w-0 truncate">{snippet.name}</span>
                {snippet.trigger && (
                  <span className="shrink-0 font-mono text-xs opacity-70">{snippet.trigger}</span>
                )}
              </button>
            ))}
          </Group>
        )}
        {draft ? (
          <SnippetEditor
            key={draft.id || "new"}
            draft={draft}
            onSave={async (snippet) => {
              if (await save(snippet)) setDraft(null);
            }}
            onDelete={
              draft.id
                ? async () => {
                    if (!(await confirmDelete(draft.name, t("common.delete"), t))) return;
                    if (await remove(draft.id)) setDraft(null);
                  }
                : undefined
            }
            onCancel={() => setDraft(null)}
          />
        ) : (
          settings && (
            <button
              type="button"
              className={`${primaryButton} self-start`}
              onClick={() => setDraft(blankSnippet)}
            >
              {t("snippets.new")}
            </button>
          )
        )}
        {error != null && (
          <p role="alert" className="text-sm text-danger">
            {describeError(error, t)}
          </p>
        )}
      </div>
    </Section>
  );
}

interface SnippetEditorProps {
  draft: Snippet;
  onSave: (snippet: Snippet) => Promise<void>;
  onDelete?: () => Promise<void>;
  onCancel: () => void;
}

function SnippetEditor({ draft, onSave, onDelete, onCancel }: SnippetEditorProps) {
  const t = useT();
  const [name, setName] = useState(draft.name);
  const [text, setText] = useState(draft.text);
  const [trigger, setTrigger] = useState(draft.trigger ?? "");
  const [busy, setBusy] = useState(false);

  return (
    <form
      className="flex flex-col gap-3 py-3"
      onSubmit={(event) => {
        event.preventDefault();
        setBusy(true);
        void onSave({ id: draft.id, name, text, trigger: trigger.trim() || undefined }).finally(
          () => setBusy(false),
        );
      }}
    >
      <label className="flex flex-col gap-1 text-sm">
        {t("snippets.name")}
        <input
          className={field}
          value={name}
          maxLength={80}
          required
          onChange={(event) => setName(event.target.value)}
        />
      </label>
      <label className="flex flex-col gap-1 text-sm">
        {t("snippets.text")}
        <textarea
          className={field}
          value={text}
          rows={5}
          maxLength={4000}
          required
          onChange={(event) => setText(event.target.value)}
        />
      </label>
      <label className="flex flex-col gap-1 text-sm">
        {t("snippets.trigger")}
        <input
          className={field}
          value={trigger}
          maxLength={32}
          placeholder=";sig"
          onChange={(event) => setTrigger(event.target.value)}
        />
        <span className="text-xs opacity-70">{t("snippets.triggerNote")}</span>
      </label>
      <div className="flex flex-wrap gap-2">
        <button type="submit" disabled={busy} className={primaryButton}>
          {t("common.save")}
        </button>
        <button type="button" className={quietButton} onClick={onCancel}>
          {t("common.cancel")}
        </button>
        {onDelete && (
          <button type="button" className={dangerButton} onClick={() => void onDelete()}>
            {t("common.delete")}
          </button>
        )}
      </div>
    </form>
  );
}
