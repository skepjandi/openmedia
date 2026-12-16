import { useState, type FormEvent } from "react";
import { useApp } from "../../app/store";
import { describeError } from "../../i18n/errors";
import { useT } from "../../i18n/useT";
import { ruleEditor, type RuleDraft, type RulePreview } from "../library/ipc";
import { primaryButton, quietButton } from "./ui";

/** Where a hand-written rule goes: a new one for a site, or a change to one already in the recipe. */
export type RuleEditorTarget =
  | { kind: "new"; siteUrl: string }
  | { kind: "edit"; recipeId: string; rule: RulePreview };

type Row = { key: string; property: string; value: string };

/// The properties a rule may set. Mirrors `CSS_PROPERTIES` in `src-tauri/src/recipes/selector.rs`, which refuses any other name.
const PROPERTIES = [
  "display",
  "visibility",
  "opacity",
  "overflow",
  "overflow-x",
  "overflow-y",
  "position",
  "pointer-events",
  "filter",
  "height",
  "max-height",
  "min-height",
  "touch-action",
  "backdrop-filter",
];

const fieldClass =
  "w-full rounded-lg border border-hair bg-transparent px-3 py-2 text-sm text-paper outline-none focus:border-accent";

const blankRow = (): Row => ({ key: crypto.randomUUID(), property: "", value: "" });

/**
 * Writes or edits one selector-and-declarations rule. Rust checks every field and sends back a code
 * for each refusal, so this form only collects the text and shows what Rust says.
 */
export function RuleEditor({
  target,
  onDone,
}: {
  target: RuleEditorTarget;
  onDone: (saved: boolean) => void;
}) {
  const t = useT();
  const loadSites = useApp((state) => state.loadSites);
  const initial = target.kind === "edit" ? target.rule : null;
  const [label, setLabel] = useState(initial?.label ?? "");
  const [selector, setSelector] = useState(initial?.selector ?? "");
  const [rows, setRows] = useState<Row[]>(() => {
    const entries = initial ? Object.entries(initial.declarations) : [];
    return entries.length > 0
      ? entries.map(([property, value]) => ({ key: crypto.randomUUID(), property, value }))
      : [blankRow()];
  });
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const editRow = (key: string, patch: Partial<Omit<Row, "key">>) =>
    setRows((current) => current.map((row) => (row.key === key ? { ...row, ...patch } : row)));

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const draft: RuleDraft = {
      label: label.trim(),
      selector: selector.trim(),
      declarations: rows.map(({ property, value }) => ({
        property: property.trim(),
        value: value.trim(),
      })),
    };
    setSaving(true);
    try {
      if (target.kind === "edit") await ruleEditor.update(target.recipeId, target.rule.id, draft);
      else await ruleEditor.add(target.siteUrl, draft);
      await loadSites();
      onDone(true);
    } catch (failure) {
      setError(describeError(failure, t));
      setSaving(false);
    }
  };

  return (
    <form onSubmit={(event) => void submit(event)} className="flex flex-col gap-4 px-1">
      <h3 className="text-base font-semibold">
        {target.kind === "edit" ? t("rules.editor.edit") : t("rules.editor.write")}
      </h3>
      <p className="text-sm text-paper/55">{t("rules.editor.note")}</p>
      <label className="flex flex-col gap-1.5 text-sm">
        <span className="text-paper/70">{t("rules.editor.name")}</span>
        <input
          value={label}
          onChange={(event) => setLabel(event.target.value)}
          className={fieldClass}
          required
        />
      </label>
      <label className="flex flex-col gap-1.5 text-sm">
        <span className="text-paper/70">{t("rules.editor.selector")}</span>
        <input
          value={selector}
          onChange={(event) => setSelector(event.target.value)}
          className={`${fieldClass} font-mono text-[13px]`}
          required
        />
        <span className="text-[13px] text-paper/50">{t("rules.editor.selectorHelp")}</span>
      </label>
      <span className="text-sm text-paper/70">{t("rules.editor.styles")}</span>
      <datalist id="rule-editor-properties">
        {PROPERTIES.map((property) => (
          <option key={property} value={property} />
        ))}
      </datalist>
      {rows.map((row) => (
        <div key={row.key} className="flex gap-2">
          <input
            list="rule-editor-properties"
            aria-label={t("rules.editor.property")}
            placeholder={t("rules.editor.property")}
            value={row.property}
            onChange={(event) => editRow(row.key, { property: event.target.value })}
            className={fieldClass}
          />
          <input
            aria-label={t("rules.editor.value")}
            placeholder={t("rules.editor.value")}
            value={row.value}
            onChange={(event) => editRow(row.key, { value: event.target.value })}
            className={fieldClass}
          />
          <button
            type="button"
            aria-label={t("rules.editor.removeStyle")}
            disabled={rows.length === 1}
            onClick={() => setRows((current) => current.filter((item) => item.key !== row.key))}
            className={quietButton}
          >
            ×
          </button>
        </div>
      ))}
      <button
        type="button"
        onClick={() => setRows((current) => [...current, blankRow()])}
        className="self-start text-sm font-medium text-accent"
      >
        {t("rules.editor.addStyle")}
      </button>
      {error && <p className="text-sm text-paper/70">{error}</p>}
      <div className="flex gap-3">
        <button type="submit" disabled={saving} className={primaryButton}>
          {t("rules.editor.save")}
        </button>
        <button type="button" onClick={() => onDone(false)} className={quietButton}>
          {t("rules.editor.cancel")}
        </button>
      </div>
    </form>
  );
}
