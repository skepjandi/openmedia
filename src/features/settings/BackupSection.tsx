import { useRef, useState } from "react";
import {
  type BackupCategory,
  type BackupPreview,
  type ConflictAction,
  type ConflictResolution,
  exportBackup,
  previewBackup,
  restoreBackup,
} from "./backup";
import { primaryButton, quietButton } from "./ui";

const CATEGORIES: { id: BackupCategory; label: string }[] = [
  { id: "library", label: "Favorites and settings" },
  { id: "recipes", label: "User recipes" },
  { id: "collectors", label: "Local collectors" },
];

export function BackupSection() {
  const fileInput = useRef<HTMLInputElement>(null);
  const [selected, setSelected] = useState<BackupCategory[]>([]);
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
                label: "Favorites and settings",
              },
            ]
          : []),
        ...preview.recipeConflicts.map((id) => ({
          category: "recipes" as const,
          id,
          label: `Recipe: ${id}`,
        })),
        ...preview.collectorConflicts.map((id) => ({
          category: "collectors" as const,
          id,
          label: `Collector: ${id}`,
        })),
      ]
    : [];
  const complete = conflicts.every(({ category, id }) => resolutions[`${category}:${id}`]);

  async function exportSelected() {
    setBusy(true);
    setMessage("");
    try {
      const text = await exportBackup(selected);
      const url = URL.createObjectURL(new Blob([text], { type: "application/json" }));
      const link = document.createElement("a");
      link.href = url;
      link.download = `openmedia-backup-${new Date().toISOString().slice(0, 10)}.json`;
      link.click();
      URL.revokeObjectURL(url);
      setMessage("Backup exported. It contains only the selected categories.");
    } catch (error) {
      setMessage(String(error));
    } finally {
      setBusy(false);
    }
  }

  async function readArchive(file: File | undefined) {
    if (!file) return;
    if (file.size > 16 * 1024 * 1024) {
      setMessage("Backup file is larger than the 16 MiB limit.");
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
      setMessage("Selected backup data restored to this profile.");
      setArchive(null);
      setPreview(null);
      setResolutions({});
    } catch (error) {
      setMessage(String(error));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="border-b border-paper/10 px-4 py-4">
      <div className="text-base">Backup and restore</div>
      <p className="mt-1 text-sm text-paper/55">
        Local JSON backup for this profile. Passwords, keys, assistant provider settings, cookies,
        site storage, purchases and usage limits are never included.
      </p>
      <div className="mt-3 grid gap-2">
        {CATEGORIES.map(({ id, label }) => (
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
            {label}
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
          Export selected
        </button>
        <button
          type="button"
          className={quietButton}
          disabled={busy}
          onClick={() => fileInput.current?.click()}
        >
          Choose backup
        </button>
        <input
          ref={fileInput}
          className="hidden"
          type="file"
          accept="application/json,.json"
          aria-label="Choose a backup file"
          onChange={(event) => void readArchive(event.currentTarget.files?.[0])}
        />
      </div>
      {preview && (
        <div className="mt-4 grid gap-3 rounded-xl border border-paper/10 p-3">
          <div className="text-sm font-medium">
            Restore preview · {preview.categories.join(", ")}
          </div>
          {conflicts.length > 0 ? (
            conflicts.map(({ category, id, label }) => (
              <label key={`${category}:${id}`} className="grid gap-1 text-sm">
                <span>{label} already exists</span>
                <select
                  className="rounded-lg border border-paper/20 bg-paper/5 px-3 py-2"
                  value={resolutions[`${category}:${id}`] ?? ""}
                  onChange={(event) =>
                    setResolutions((current) => ({
                      ...current,
                      [`${category}:${id}`]: event.target.value as ConflictAction,
                    }))
                  }
                >
                  <option value="">Choose how to resolve</option>
                  <option value="replace">Replace existing</option>
                  {category !== "library" && <option value="keepBoth">Keep both</option>}
                  <option value="skip">Skip this item</option>
                  <option value="abort">Abort restore</option>
                </select>
              </label>
            ))
          ) : (
            <div className="text-sm text-paper/55">No ID conflicts found.</div>
          )}
          <button
            type="button"
            className={primaryButton}
            disabled={busy || !complete}
            onClick={() => void restore()}
          >
            Restore selected data
          </button>
          <button
            type="button"
            className={quietButton}
            onClick={() => {
              setArchive(null);
              setPreview(null);
            }}
          >
            Cancel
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
