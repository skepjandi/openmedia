import { useEffect, useState } from "react";
import { useApp } from "../../app/store";
import { describeError } from "../../i18n/errors";
import type { Translate } from "../../i18n/translate";
import { useT } from "../../i18n/useT";
import { Chevron } from "../../shared/Chevron";
import { PlusIcon } from "../../shared/icons";
import { isChoiceOption } from "../../shared/options";
import {
  library,
  type FocusMode,
  type FocusModeOptions,
  type OptionValue,
  type SiteOption,
  type SiteSettings,
} from "../../shared/ipc";
import { confirmDelete } from "../confirm/confirmAction";
import { Group, Section, dangerButton, field, primaryButton, quietButton } from "./ui";
import {
  applyFocusMode,
  defaultFocusOptions,
  previewFocusMode,
  snapshotFocusOptions,
  usableFocusOptions,
  type FocusModePreview,
} from "./focusModeUtils";
import { refusesRelaxing, useUsageLock, usageLock } from "../stats/lock";
import { syncShortcuts } from "../shortcuts/handle";

/** An option's value in the words its recipe card uses: a choice's own label, or On and Off. */
function valueText(option: SiteOption, value: OptionValue, t: Translate): string {
  if (!isChoiceOption(option)) return t(value === true ? "common.on" : "common.off");
  return option.choices.find((choice) => choice.id === value)?.label ?? String(value);
}

/** Named sets of recipe choices: each saved one is a row to apply or edit, and one editor adds more. */
export function FocusModes({ sites }: { sites: SiteSettings[] }) {
  const t = useT();
  const loadSites = useApp((state) => state.loadSites);
  const [modes, setModes] = useState<FocusMode[]>([]);
  /** The mode being edited, `"new"` for one being made. */
  const [editing, setEditing] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    void library
      .getFocusModes()
      .then(setModes)
      .catch((failure: unknown) => setError(describeError(failure, t)));
    void usageLock.load().catch((failure: unknown) => setError(describeError(failure, t)));
  }, [t]);

  const edit = (id: string | null) => {
    setEditing(id);
    setError(null);
    setResult(null);
  };

  const run = async (action: () => Promise<void>) => {
    setBusy(true);
    setError(null);
    setResult(null);
    try {
      await action();
    } catch (failure) {
      setError(describeError(failure, t));
    } finally {
      setBusy(false);
    }
  };

  const save = (id: string | null, name: string, options: FocusModeOptions) =>
    run(async () => {
      setModes(await library.saveFocusMode(id, name, options));
      setEditing(null);
      void syncShortcuts();
    });

  const apply = (plan: FocusModePreview) =>
    run(async () => {
      const outcome = await applyFocusMode(plan, (recipeId, optionId, value) =>
        library.setSiteOption(recipeId, optionId, value, false),
      );
      await loadSites();
      const skipped = plan.unavailable.length + outcome.refused.length;
      setResult(t("focusModes.applied", { applied: outcome.applied, skipped }));
    });

  const remove = async (mode: FocusMode) => {
    if (!(await confirmDelete(mode.name, t("common.delete"), t))) return;
    await run(async () => {
      setModes(await library.removeFocusMode(mode.id));
      setEditing(null);
      void syncShortcuts();
    });
  };

  const restoreDefaults = async () => {
    if (!(await confirmDelete(t("focusModes.defaults"), t("settings.darkResetButton"), t))) return;
    const mode: FocusMode = { id: "defaults", name: "", options: defaultFocusOptions(sites) };
    await apply(previewFocusMode(mode, sites));
  };

  const configurable = sites.filter((site) => site.options.length > 0);

  return (
    <Section
      title={t("focusModes.title")}
      note={t("focusModes.note")}
      collapseId="recipes.focusModes"
      defaultOpen={false}
    >
      <div className="flex flex-col gap-4">
        {modes.length > 0 && (
          <Group>
            {modes.map((mode) => {
              const preview = previewFocusMode(mode, sites);
              return (
                <div key={mode.id}>
                  <div className="flex items-center gap-2 py-2.5 ps-4 pe-2">
                    <span className="min-w-0 flex-1 truncate text-base font-medium">
                      {mode.name}
                    </span>
                    <button
                      type="button"
                      className={primaryButton}
                      aria-label={`${t("focusModes.apply")}: ${mode.name}`}
                      disabled={busy || preview.changes.length + preview.unavailable.length === 0}
                      onClick={() => void apply(preview)}
                    >
                      {t("recipes.muteWordsEnable")}
                    </button>
                    <button
                      type="button"
                      className={quietButton}
                      aria-label={`${t("common.edit")}: ${mode.name}`}
                      aria-expanded={editing === mode.id}
                      onClick={() => edit(editing === mode.id ? null : mode.id)}
                    >
                      {t("common.edit")}
                    </button>
                  </div>
                  {editing === mode.id && (
                    <div className="border-t border-hair px-4 py-4">
                      <ModeEditor
                        mode={mode}
                        sites={configurable}
                        busy={busy}
                        onSave={(name, options) => void save(mode.id, name, options)}
                        onCancel={() => edit(null)}
                        onRemove={() => void remove(mode)}
                      />
                    </div>
                  )}
                </div>
              );
            })}
          </Group>
        )}
        {configurable.length === 0 ? (
          <p className="px-1 text-sm text-paper/55">{t("focusModes.empty")}</p>
        ) : editing === "new" ? (
          <div className="rounded-2xl border border-hair bg-paper/[0.04] p-4">
            <ModeEditor
              sites={configurable}
              busy={busy}
              onSave={(name, options) => void save(null, name, options)}
              onCancel={() => edit(null)}
            />
          </div>
        ) : (
          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              className={`${quietButton} flex items-center gap-2`}
              onClick={() => edit("new")}
            >
              <PlusIcon /> {t("focusModes.newMode")}
            </button>
            <button
              type="button"
              className={quietButton}
              disabled={busy}
              onClick={() => void restoreDefaults()}
            >
              {t("focusModes.defaults")}
            </button>
          </div>
        )}
        {error && (
          <p role="alert" className="px-1 text-sm text-danger">
            {error}
          </p>
        )}
        {result && (
          <p role="status" className="px-1 text-sm text-paper/70">
            {result}
          </p>
        )}
      </div>
    </Section>
  );
}

interface ModeEditorProps {
  /** Absent for a new mode, which starts with every current choice in it. */
  mode?: FocusMode;
  sites: SiteSettings[];
  busy: boolean;
  onSave: (name: string, options: FocusModeOptions) => void;
  onCancel: () => void;
  onRemove?: () => void;
}

function ModeEditor({ mode, sites, busy, onSave, onCancel, onRemove }: ModeEditorProps) {
  const t = useT();
  const [name, setName] = useState(mode?.name ?? "");
  const [options, setOptions] = useState<FocusModeOptions>(() =>
    mode ? usableFocusOptions(mode, sites) : snapshotFocusOptions(sites),
  );
  const [openSite, setOpenSite] = useState<string | null>(null);

  /** An option already in the mode keeps the value the mode gives it; an added one takes today's. */
  const include = (site: SiteSettings, picked: SiteOption[], on: boolean) =>
    setOptions(({ [site.recipeId]: before, ...others }) => {
      const ids = new Set(picked.map((option) => option.id));
      const values = Object.fromEntries([
        ...Object.entries(before ?? {}).filter(([id]) => !ids.has(id)),
        ...(on ? picked.map(({ id, value }) => [id, before?.[id] ?? value] as const) : []),
      ]);
      return Object.keys(values).length > 0 ? { ...others, [site.recipeId]: values } : others;
    });

  return (
    <div className="flex flex-col gap-4">
      <label className="block">
        <span className="mb-1 block text-sm text-paper/65">{t("focusModes.name")}</span>
        <input
          className={field}
          maxLength={40}
          value={name}
          onChange={(event) => setName(event.currentTarget.value)}
          placeholder={t("focusModes.namePlaceholder")}
        />
      </label>
      <div>
        <p className="mb-2 text-sm text-paper/65">{t("focusModes.include")}</p>
        <Group>
          {sites.map((site) => (
            <SiteChoices
              key={site.recipeId}
              site={site}
              values={options[site.recipeId] ?? {}}
              open={openSite === site.recipeId}
              onToggleOpen={() => setOpenSite(openSite === site.recipeId ? null : site.recipeId)}
              onInclude={(picked, on) => include(site, picked, on)}
            />
          ))}
        </Group>
      </div>
      <div className="flex flex-wrap gap-2">
        <button
          type="button"
          className={primaryButton}
          disabled={busy || name.trim().length === 0 || Object.keys(options).length === 0}
          onClick={() => onSave(name, options)}
        >
          {t("common.save")}
        </button>
        <button type="button" className={quietButton} onClick={onCancel}>
          {t("common.cancel")}
        </button>
        {onRemove && (
          <button
            type="button"
            className={`${dangerButton} ms-auto`}
            disabled={busy}
            onClick={onRemove}
          >
            {t("common.delete")}
          </button>
        )}
      </div>
      {mode && (
        <ModeChanges
          preview={{
            changes: previewFocusMode({ ...mode, options }, sites).changes,
            unavailable: previewFocusMode(mode, sites).unavailable,
          }}
          sites={sites}
        />
      )}
    </div>
  );
}

interface SiteChoicesProps {
  site: SiteSettings;
  /** What the mode sets on this site; an option it leaves alone is absent. */
  values: Readonly<Record<string, OptionValue>>;
  open: boolean;
  onToggleOpen: () => void;
  onInclude: (options: SiteOption[], on: boolean) => void;
}

const checkbox = "size-5 shrink-0 accent-[var(--color-accent)]";

/** One site in the editor: a single tick takes all of it or none, and its options are one tap away. */
function SiteChoices({ site, values, open, onToggleOpen, onInclude }: SiteChoicesProps) {
  const t = useT();
  const total = site.options.length;
  const count = site.options.filter((option) => option.id in values).length;

  return (
    <div>
      <div className="flex items-center gap-3 ps-4">
        <input
          type="checkbox"
          aria-label={site.name}
          className={checkbox}
          checked={count === total}
          ref={(input) => {
            if (input) input.indeterminate = count > 0 && count < total;
          }}
          onChange={() => onInclude(site.options, count < total)}
        />
        <button
          type="button"
          aria-expanded={open}
          aria-label={t("recipes.options", { name: site.name })}
          onClick={onToggleOpen}
          className="flex min-h-12 min-w-0 flex-1 items-center gap-3 pe-4 text-start"
        >
          <span className="min-w-0 flex-1 truncate text-base">{site.name}</span>
          <span className="shrink-0 text-sm text-paper/55 tabular-nums">
            {count}/{total}
          </span>
          <Chevron open={open} />
        </button>
      </div>
      {open && (
        <div className="border-t border-hair bg-paper/[0.03] py-1">
          {site.options.map((option) => (
            <label key={option.id} className="flex min-h-11 items-center gap-3 py-2 ps-8 pe-4">
              <input
                type="checkbox"
                className={checkbox}
                checked={option.id in values}
                onChange={(event) => onInclude([option], event.currentTarget.checked)}
              />
              <span className="min-w-0 flex-1 text-sm">{option.label}</span>
              <span className="shrink-0 text-xs text-paper/55">
                {valueText(option, values[option.id] ?? option.value, t)}
              </span>
            </label>
          ))}
        </div>
      )}
    </div>
  );
}

/** What applying the mode, as it stands in the editor, would change right now. */
function ModeChanges({ preview, sites }: { preview: FocusModePreview; sites: SiteSettings[] }) {
  const t = useT();
  const lock = useUsageLock((state) => state.status);

  return (
    <div className="rounded-xl border border-hair p-3">
      <p className="mb-2 text-sm font-medium">{t("focusModes.preview")}</p>
      {preview.changes.length + preview.unavailable.length === 0 ? (
        <p className="text-sm text-paper/55">{t("focusModes.noChanges")}</p>
      ) : (
        <ul className="flex max-h-60 flex-col gap-1.5 overflow-y-auto text-sm text-paper/70">
          {preview.changes.map((change) => {
            const site = sites.find((entry) => entry.recipeId === change.recipeId);
            const option = site?.options.find((entry) => entry.id === change.optionId);
            if (!site || !option) return null;
            return (
              <li key={`${change.recipeId} ${change.optionId}`}>
                {site.name} · {change.label}: {valueText(option, change.current, t)} →{" "}
                {valueText(option, change.value, t)}
              </li>
            );
          })}
          {preview.unavailable.map((entry) => (
            <li key={`${entry.recipeId} ${entry.optionId}`} className="text-warn">
              {t("focusModes.unavailable", {
                recipe:
                  sites.find((site) => site.recipeId === entry.recipeId)?.name ??
                  entry.recipeId.replace(/^.*\./, ""),
                option: entry.optionId,
              })}
            </li>
          ))}
        </ul>
      )}
      {refusesRelaxing(lock.phase) && preview.changes.length > 0 && (
        <p className="mt-2 text-xs text-paper/55">{t("focusModes.lockNote")}</p>
      )}
    </div>
  );
}
