import { useRef, useState } from "react";
import { appError } from "../../app/store";
import {
  type BackupCategory,
  type BackupPreview,
  type ConflictAction,
  type ConflictResolution,
  exportBackup,
  previewBackup,
  restoreBackup,
} from "./backup";
import { useT } from "../../i18n/useT";
import { saveExportFile } from "../../shared/ipc";
import type { MessageKey } from "../../i18n/messages";
import { field, primaryButton, quietButton } from "./ui";

const CATEGORIES: { id: BackupCategory; labelKey: MessageKey }[] = [
  { id: "library", labelKey: "settings.backup.favoritesAndSettings" },
  { id: "recipes", labelKey: "settings.backup.userRecipes" },
  { id: "collectors", labelKey: "settings.backup.localCollectors" },
];
const CATEGORY_LABELS: Record<BackupCategory, MessageKey> = {
  library: "settings.backup.favoritesAndSettings",
  recipes: "settings.backup.userRecipes",
  collectors: "settings.backup.localCollectors",
};

export function BackupSection() {
  const t = useT();
  const fileInput = useRef<HTMLInputElement>(null);
  const [selected, setSelected] = useState<BackupCategory[]>(() => CATEGORIES.map(({ id }) => id));
  const [archive, setArchive] = useState<string | null>(null);
  const [preview, setPreview] = useState<BackupPreview | null>(null);
  const [resolutions, setResolutions] = useState<Record<string, ConflictAction>>({});
  const [message, setMessage] = useState("");
  const [busy, setBusy] = useState(false);

  const conflicts = preview
    ? [
        ...(preview.librarySettingsConflict
          ? [
              {
                category: "library" as const,
                id: "library-settings",
                label: t("settings.backup.favoritesAndSettings"),
              },
            ]
          : []),
        ...preview.recipeConflicts.map((id) => ({
          category: "recipes" as const,
          id,
          label: t("settings.backup.recipe", { id }),
        })),
        ...preview.collectorConflicts.map((id) => ({
          category: "collectors" as const,
          id,
          label: t("settings.backup.collector", { id }),
        })),
      ]
    : [];
  const complete = conflicts.every(({ category, id }) => resolutions[`${category}:${id}`]);

  async function exportSelected() {
    setBusy(true);
    setMessage("");
    try {
      const text = await exportBackup(selected);
      const outcome = await saveExportFile(
        `openmedia-backup-${new Date().toISOString().slice(0, 10)}.json`,
        new Blob([text], { type: "application/json" }),
      );
      if (outcome === "cancelled") return;
      setMessage(t("settings.backup.exported"));
    } catch (error) {
      setMessage(String(error));
    } finally {
      setBusy(false);
    }
  }

  async function readArchive(file: File | undefined) {
    if (!file) return;
    if (file.size > 16 * 1024 * 1024) {
      setMessage(t("settings.backup.tooLarge"));
      return;
    }
    setBusy(true);
    setMessage("");
    setArchive(null);
    setPreview(null);
    setResolutions({});
    try {
      const text = await file.text();
      const result = await previewBackup(text);
      setArchive(text);
      setPreview(result);
    } catch (error) {
      setMessage(String(error));
    } finally {
      setBusy(false);
      if (fileInput.current) fileInput.current.value = "";
    }
  }

  async function restore() {
    if (!archive || !preview || !complete) return;
    const choices: ConflictResolution[] = conflicts.map(({ category, id }) => ({
      category,
      id,
      action: resolutions[`${category}:${id}`],
    }));
    setBusy(true);
    setMessage("");
    try {
      await restoreBackup(archive, choices);
      setMessage(t("settings.backup.restored"));
      setArchive(null);
      setPreview(null);
      setResolutions({});
    } catch (error) {
      setMessage(appError(error));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="px-4 py-4">
      <div className="text-base">{t("settings.backup.title")}</div>
      <p className="mt-1 text-sm text-paper/55">{t("settings.backup.intro")}</p>
      <div className="mt-3 grid gap-2">
        {CATEGORIES.map(({ id, labelKey }) => (
          <label key={id} className="flex items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={selected.includes(id)}
              onChange={(event) =>
                setSelected((current) =>
                  event.target.checked
                    ? [...current, id]
                    : current.filter((category) => category !== id),
                )
              }
            />
            {t(labelKey)}
          </label>
        ))}
      </div>
      <div className="mt-3 flex flex-wrap gap-2">
        <button
          type="button"
          className={primaryButton}
          disabled={busy || selected.length === 0}
          onClick={() => void exportSelected()}
        >
          {t("settings.backup.exportSelected")}
        </button>
        <button
          type="button"
          className={quietButton}
          disabled={busy}
          onClick={() => fileInput.current?.click()}
        >
          {t("settings.backup.chooseBackup")}
        </button>
        <input
          ref={fileInput}
          className="hidden"
          type="file"
          accept="application/json,.json"
          aria-label={t("settings.backup.chooseFile")}
          onChange={(event) => void readArchive(event.currentTarget.files?.[0])}
        />
      </div>
      {preview && (
        <div className="mt-4 grid gap-3 rounded-xl border border-paper/10 p-3">
          <div className="text-sm font-medium">
            {t("settings.backup.restorePreview", {
              categories: preview.categories
                .map((category) => t(CATEGORY_LABELS[category]))
                .join(", "),
            })}
          </div>
          {conflicts.length > 0 ? (
            conflicts.map(({ category, id, label }) => (
              <label key={`${category}:${id}`} className="grid gap-1 text-sm">
                <span>{t("settings.backup.alreadyExists", { label })}</span>
                <select
                  className={field}
                  value={resolutions[`${category}:${id}`] ?? ""}
                  onChange={(event) =>
                    setResolutions((current) => ({
                      ...current,
                      [`${category}:${id}`]: event.target.value as ConflictAction,
                    }))
                  }
                >
                  <option value="">{t("settings.backup.chooseResolve")}</option>
                  <option value="replace">{t("settings.backup.replace")}</option>
                  {category !== "library" && (
                    <option value="keepBoth">{t("settings.backup.keepBoth")}</option>
                  )}
                  <option value="skip">{t("settings.backup.skip")}</option>
                  <option value="abort">{t("settings.backup.abort")}</option>
                </select>
              </label>
            ))
          ) : (
            <div className="text-sm text-paper/55">{t("settings.backup.noConflicts")}</div>
          )}
          <button
            type="button"
            className={primaryButton}
            disabled={busy || !complete}
            onClick={() => void restore()}
          >
            {t("settings.backup.restoreSelected")}
          </button>
          <button
            type="button"
            className={quietButton}
            onClick={() => {
              setArchive(null);
              setPreview(null);
            }}
          >
            {t("common.cancel")}
          </button>
        </div>
      )}
      {message && (
        <div role="status" className="mt-3 break-words text-sm text-paper/65">
          {message}
        </div>
      )}
    </div>
  );
}
