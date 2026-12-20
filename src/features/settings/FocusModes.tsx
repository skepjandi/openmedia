import { useEffect, useMemo, useState } from "react";
import { useApp } from "../../app/store";
import { describeError } from "../../i18n/errors";
import { useT } from "../../i18n/useT";
import {
  library,
  type FocusMode,
  type FocusModeOptions,
  type SiteSettings,
} from "../../shared/ipc";
import { Group, Section, field, primaryButton, quietButton } from "./ui";
import {
  applyFocusMode,
  defaultFocusOptions,
  previewFocusMode,
  snapshotFocusOptions,
  type FocusModePreview,
} from "./focusModeUtils";
import { refusesRelaxing, useUsageLock, usageLock } from "../stats/lock";
import { syncShortcuts } from "../shortcuts/handle";

const keyOf = (recipeId: string, optionId: string) => `${recipeId}\u0000${optionId}`;

function optionKeys(options: FocusModeOptions): Set<string> {
  return new Set(
    Object.entries(options).flatMap(([recipeId, values]) =>
      Object.keys(values).map((optionId) => keyOf(recipeId, optionId)),
    ),
  );
}

function optionsForKeys(sites: SiteSettings[], keys: ReadonlySet<string>): FocusModeOptions {
  const options: FocusModeOptions = {};
  for (const site of sites) {
    for (const option of site.options) {
      if (!keys.has(keyOf(site.recipeId, option.id))) continue;
      (options[site.recipeId] ??= {})[option.id] = option.value;
    }
  }
  return options;
}

export function FocusModes({ sites }: { sites: SiteSettings[] }) {
  const t = useT();
  const loadSites = useApp((state) => state.loadSites);
  const lock = useUsageLock((state) => state.status);
  const [modes, setModes] = useState<FocusMode[]>([]);
  const [selectedId, setSelectedId] = useState("");
  const [name, setName] = useState("");
  const [included, setIncluded] = useState<Set<string>>(() =>
    optionKeys(snapshotFocusOptions(sites)),
  );
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const selected = modes.find((mode) => mode.id === selectedId);
  const preview = useMemo(
    () => (selected ? previewFocusMode(selected, sites) : null),
    [selected, sites],
  );

  useEffect(() => {
    void library
      .getFocusModes()
      .then(setModes)
      .catch((failure: unknown) => setError(describeError(failure, t)));
    void usageLock.load().catch((failure: unknown) => setError(describeError(failure, t)));
  }, [t]);

  const selectMode = (id: string) => {
    const mode = modes.find((entry) => entry.id === id);
    setSelectedId(id);
    setName(mode?.name ?? "");
    setIncluded(mode ? optionKeys(mode.options) : optionKeys(snapshotFocusOptions(sites)));
    setError(null);
    setResult(null);
  };

  const save = async (id: string | null) => {
    setBusy(true);
    setError(null);
    setResult(null);
    try {
      const next = await library.saveFocusMode(id, name, optionsForKeys(sites, included));
      setModes(next);
      void syncShortcuts();
      const saved = id ? next.find((mode) => mode.id === id) : next.at(-1);
      if (saved) {
        setSelectedId(saved.id);
        setName(saved.name);
        setIncluded(optionKeys(saved.options));
      }
    } catch (failure) {
      setError(describeError(failure, t));
    } finally {
      setBusy(false);
    }
  };

  const apply = async (plan: FocusModePreview) => {
    setBusy(true);
    setError(null);
    setResult(null);
    try {
      const outcome = await applyFocusMode(plan, (recipeId, optionId, value) =>
        library.setSiteOption(recipeId, optionId, value, false),
      );
      await loadSites();
      const skipped = plan.unavailable.length + outcome.refused.length;
      setResult(t("focusModes.applied", { applied: outcome.applied, skipped }));
    } catch (failure) {
      setError(describeError(failure, t));
    } finally {
      setBusy(false);
    }
  };

  const remove = async () => {
    if (!selected) return;
    setBusy(true);
    setError(null);
    try {
      setModes(await library.removeFocusMode(selected.id));
      void syncShortcuts();
      selectMode("");
    } catch (failure) {
      setError(describeError(failure, t));
    } finally {
      setBusy(false);
    }
  };

  const restoreDefaults = async () => {
    const mode: FocusMode = { id: "defaults", name: "", options: defaultFocusOptions(sites) };
    await apply(previewFocusMode(mode, sites));
  };

  const optionCount = sites.reduce((count, site) => count + site.options.length, 0);
  const canSave = name.trim().length > 0 && included.size > 0 && !busy;

  return (
    <Section
      title={t("focusModes.title")}
      note={t("focusModes.note")}
      collapseId="recipes.focusModes"
    >
      <div className="flex flex-col gap-4">
        {modes.length > 0 && (
          <label className="block">
            <span className="mb-1 block text-sm text-paper/65">{t("focusModes.select")}</span>
            <select
              aria-label={t("focusModes.select")}
              className={field}
              value={selectedId}
              onChange={(event) => selectMode(event.currentTarget.value)}
            >
              <option value="">{t("focusModes.newMode")}</option>
              {modes.map((mode) => (
                <option key={mode.id} value={mode.id}>
                  {mode.name}
                </option>
              ))}
            </select>
          </label>
        )}
        <label className="block">
          <span className="mb-1 block text-sm text-paper/65">{t("focusModes.name")}</span>
          <input
            className={field}
            maxLength={40}
            value={name}
            onChange={(event) => setName(event.currentTarget.value)}
            aria-label={t("focusModes.name")}
            placeholder={t("focusModes.namePlaceholder")}
          />
        </label>
        <div>
          <p className="mb-2 text-sm font-medium">{t("focusModes.include")}</p>
          {optionCount === 0 ? (
            <p className="text-sm text-paper/55">{t("focusModes.empty")}</p>
          ) : (
            <Group>
              {sites.flatMap((site) =>
                site.options.map((option) => {
                  const key = keyOf(site.recipeId, option.id);
                  return (
                    <label key={key} className="flex min-h-11 items-center gap-3 px-4 py-2">
                      <input
                        type="checkbox"
                        checked={included.has(key)}
                        onChange={(event) => {
                          const checked = event.currentTarget.checked;
                          setIncluded((current) => {
                            const next = new Set(current);
                            if (checked) next.add(key);
                            else next.delete(key);
                            return next;
                          });
                        }}
                      />
                      <span className="min-w-0 flex-1 text-sm">
                        {site.name} · {option.label}
                      </span>
                      <span className="shrink-0 text-xs text-paper/50">{String(option.value)}</span>
                    </label>
                  );
                }),
              )}
            </Group>
          )}
        </div>
        <div className="flex flex-wrap gap-2">
          {selected ? (
            <>
              <button
                type="button"
                className={primaryButton}
                disabled={!canSave}
                onClick={() => void save(selected.id)}
              >
                {t("common.save")}
              </button>
              <button
                type="button"
                className={quietButton}
                disabled={
                  busy ||
                  !preview ||
                  (preview.changes.length === 0 && preview.unavailable.length === 0)
                }
                onClick={() => preview && void apply(preview)}
              >
                {t("focusModes.apply")}
              </button>
              <button
                type="button"
                className={quietButton}
                disabled={busy}
                onClick={() => void remove()}
              >
                {t("common.delete")}
              </button>
            </>
          ) : (
            <button
              type="button"
              className={primaryButton}
              disabled={!canSave}
              onClick={() => void save(null)}
            >
              {t("common.save")}
            </button>
          )}
          <button
            type="button"
            className={quietButton}
            disabled={busy || optionCount === 0}
            onClick={() => void restoreDefaults()}
          >
            {t("focusModes.defaults")}
          </button>
        </div>
        {selected && preview && (
          <div className="rounded-xl border border-hair bg-paper/[0.03] p-3">
            <p className="mb-2 text-sm font-medium">{t("focusModes.preview")}</p>
            {preview.changes.length === 0 && preview.unavailable.length === 0 ? (
              <p className="text-sm text-paper/55">{t("focusModes.noChanges")}</p>
            ) : (
              <ul className="flex flex-col gap-1 text-sm text-paper/70">
                {preview.changes.map((change) => (
                  <li key={keyOf(change.recipeId, change.optionId)}>
                    {change.label}: {String(change.current)} → {String(change.value)}
                  </li>
                ))}
                {preview.unavailable.map((entry) => (
                  <li key={keyOf(entry.recipeId, entry.optionId)} className="text-warning">
                    {t("focusModes.unavailable", {
                      recipe: entry.recipeId,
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
        )}
        {error && (
          <p role="alert" className="text-sm text-danger">
            {error}
          </p>
        )}
        {result && (
          <p role="status" className="text-sm text-paper/70">
            {result}
          </p>
        )}
      </div>
    </Section>
  );
}
