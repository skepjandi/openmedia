import { useRef, useState, type FormEvent } from "react";
import { useModalFocus } from "../../shared/useModalFocus";
import { selectQuickFavorites, selectQuickFolders, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import {
  MAX_FAVORITE_NAME_CHARS,
  fileInFolder,
  folderChoices,
  folderKey,
  newFolderName,
  type FolderSource,
} from "../../shared/favorites";
import { FolderTile } from "../../shared/FolderTile";
import { useBackHandler } from "../back/useBackHandler";
import { field } from "../settings/ui";

const OPTION =
  "flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-start text-sm active:bg-paper/[0.06]";

/**
 * Files a favorite, or an open page, in a folder: an existing one, a new one, or (for a favorite
 * already in one) none. A page that is not a favorite yet becomes one.
 */
export function AddToFolderDialog({
  source,
  name,
  onClose,
}: {
  source: FolderSource;
  name: string;
  onClose: () => void;
}) {
  const t = useT();
  const favorites = useApp(selectQuickFavorites);
  const folders = useApp(selectQuickFolders);
  const incognito = useApp((s) => s.incognito.active);
  const saveFavorites = useApp((s) => s.saveFavorites);
  const saveIncognitoFavorites = useApp((s) => s.saveIncognitoFavorites);
  const choices = folderChoices(favorites, folders);
  const current =
    source.kind === "favorite"
      ? folderKey(favorites.find((favorite) => favorite.id === source.id)?.folder)
      : null;
  const [fresh, setFresh] = useState(() =>
    newFolderName(favorites, folders, t("folders.defaultName")),
  );
  const [busy, setBusy] = useState(false);
  useBackHandler(true, onClose);

  const file = async (folder: string | null) => {
    if (busy) return;
    const next = fileInFolder(favorites, source, folder);
    if (next === null) {
      onClose();
      return;
    }
    setBusy(true);
    const saved = await (incognito ? saveIncognitoFavorites : saveFavorites)(next);
    setBusy(false);
    if (saved) onClose();
  };

  const overlay = useRef<HTMLDivElement>(null);
  useModalFocus(overlay);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (fresh.trim()) void file(fresh);
  };

  return (
    <div
      ref={overlay}
      data-hit=""
      onPointerDown={onClose}
      className="keyboard-fit fixed inset-0 z-[90] bg-black/40"
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label={t("folders.addToTitle", { name })}
        onPointerDown={(event) => event.stopPropagation()}
        className="glass absolute inset-x-safe top-[12vh] mx-auto flex max-h-[76vh] max-w-md flex-col gap-3 rounded-2xl p-5 text-paper shadow-2xl"
      >
        <h2 className="truncate text-base font-semibold">{t("folders.addToTitle", { name })}</h2>
        <div className="flex min-h-0 flex-col overflow-y-auto">
          {choices.map((folder) => {
            const here = folderKey(folder.name) === current;
            return (
              <button
                key={folder.name}
                type="button"
                disabled={busy}
                aria-current={here ? "true" : undefined}
                onClick={() => void file(folder.name)}
                className={OPTION}
              >
                <FolderTile
                  icon={folder.icon}
                  members={favorites.filter(
                    (favorite) => folderKey(favorite.folder) === folderKey(folder.name),
                  )}
                />
                <span className="min-w-0 flex-1 truncate">{folder.name}</span>
                {here && (
                  <span aria-hidden="true" className="text-accent">
                    ✓
                  </span>
                )}
              </button>
            );
          })}
          {current !== null && (
            <button
              type="button"
              disabled={busy}
              onClick={() => void file(null)}
              className={`${OPTION} text-paper/65`}
            >
              {t("favorites.folderNone")}
            </button>
          )}
        </div>
        <form onSubmit={submit} className="flex flex-col gap-2 border-t border-hair pt-3">
          <label className="text-xs tracking-[0.14em] text-paper/55 uppercase" htmlFor="new-folder">
            {t("folders.new")}
          </label>
          <div className="flex gap-2">
            <input
              id="new-folder"
              value={fresh}
              onChange={(event) => setFresh(event.target.value)}
              maxLength={MAX_FAVORITE_NAME_CHARS}
              aria-label={t("folders.nameLabel")}
              autoCapitalize="off"
              autoCorrect="off"
              spellCheck={false}
              className={field}
            />
            <button
              type="submit"
              disabled={busy || !fresh.trim()}
              className="rounded-full bg-accent px-5 py-2 text-sm font-semibold text-on-accent disabled:opacity-40"
            >
              {t("folders.add")}
            </button>
          </div>
        </form>
        <button
          type="button"
          onClick={onClose}
          className="self-end rounded-full border border-hair px-4 py-2 text-sm font-medium text-paper/85"
        >
          {t("common.cancel")}
        </button>
      </div>
    </div>
  );
}
