import { selectQuickFavorites, selectQuickFolders, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import {
  folderKey,
  folderNames,
  groupIntoFolder,
  type GroupSource,
  type GroupTarget,
} from "../../shared/favorites";
import type { Favorite } from "../../shared/ipc";
import type { Session } from "../web/sessions";

/** What marks a row a site can be dropped on, so one drop reads the same in every list. */
export const tabDropKey = (sessionId: string): string => `tab:${sessionId}`;
export const favoriteDropKey = (favoriteId: string): string => `favorite:${favoriteId}`;
export const folderDropKey = (name: string): string => `folder:${folderKey(name) ?? name}`;

/** The thing a drop row stands for, or null when it is gone by the time the drop lands. */
export function targetOfDropKey(
  key: string,
  favorites: readonly Favorite[],
  sessions: readonly Session[],
): GroupTarget | null {
  const [kind, ...rest] = key.split(":");
  const id = rest.join(":");
  if (kind === "favorite") return { kind: "favorite", id };
  if (kind === "folder") {
    const name = folderNames(favorites).find((candidate) => folderKey(candidate) === id);
    return name === undefined ? null : { kind: "folder", name };
  }
  const session = sessions.find((candidate) => candidate.id === id);
  const url = session && (session.url ?? session.openedUrl);
  return kind === "tab" && url ? { kind: "page", url } : null;
}

/**
 * Files a dragged site with the row it is dropped on, in the favorites in use: a loose pair
 * becomes a new folder, and a site dropped on a folder, or on a favorite in one, joins it.
 * Resolves to the folder's name, or null when nothing changed or the save failed.
 */
export function useGroupInto(): (source: GroupSource, targetKey: string) => Promise<string | null> {
  const favorites = useApp(selectQuickFavorites);
  const folders = useApp(selectQuickFolders);
  const sessions = useApp((s) => s.sessions);
  const incognito = useApp((s) => s.incognito.active);
  const saveFavorites = useApp((s) => s.saveFavorites);
  const saveIncognitoFavorites = useApp((s) => s.saveIncognitoFavorites);
  const t = useT();
  return async (source, targetKey) => {
    const target = targetOfDropKey(targetKey, favorites, sessions);
    if (target === null) return null;
    const grouped = groupIntoFolder(favorites, folders, source, target, t("folders.defaultName"));
    if (grouped === null) return null;
    const saved = await (incognito ? saveIncognitoFavorites : saveFavorites)(grouped.favorites);
    return saved ? grouped.folder : null;
  };
}
