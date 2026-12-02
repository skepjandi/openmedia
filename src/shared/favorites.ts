import type { Favorite, FavoriteInput, Folder } from "./ipc";
import { siteOf } from "./site";

/** How many favorites the floating button fans out. The rest stay in Settings. */
export const QUICK_ACCESS_LIMIT = 5;

/** Mirrors `MAX_FAVORITE_NAME_CHARS` in `library.rs`, which is what enforces it. */
export const MAX_FAVORITE_NAME_CHARS = 20;

/** The favorites that appear when the floating button is held: the first few, in order. */
export function quickAccess<T>(favorites: readonly T[]): T[] {
  return favorites.slice(0, QUICK_ACCESS_LIMIT);
}

/** The host as the user reads it, without the `www.` every site adds. */
export function displayHost(url: string): string {
  try {
    return new URL(url).host.replace(/^www\./i, "");
  } catch {
    return url;
  }
}

/** True when a favorite already points at the site this address belongs to. */
export function isFavoriteSite(favorites: readonly { url: string }[], url: string): boolean {
  const site = siteOf(url);
  if (!site) return false;
  return favorites.some((favorite) => siteOf(favorite.url) === site);
}

/** The recipe for the site a favorite opens, when one is installed. */
export function recipeForFavorite<T extends { homepage: string | null }>(
  sites: readonly T[],
  favoriteUrl: string,
): T | undefined {
  const site = siteOf(favoriteUrl);
  if (!site) return undefined;
  return sites.find((entry) => entry.homepage !== null && siteOf(entry.homepage) === site);
}

/**
 * The favorites with this site's entry added or taken away. The other favorites keep their names,
 * notify choices and order, and the new entry goes last, so the quick-access menu does not jump
 * around.
 */
export function toggleSiteFavorite(
  favorites: readonly FavoriteInput[],
  url: string,
): FavoriteInput[] {
  const site = siteOf(url);
  if (!site) return favorites.map(asInput);
  const kept = favorites.filter((favorite) => siteOf(favorite.url) !== site).map(asInput);
  if (kept.length !== favorites.length) return kept;
  let root: string;
  try {
    root = `${new URL(url).origin}/`;
  } catch {
    return kept;
  }
  kept.push({ name: favoriteName(url), url: root });
  return kept;
}

/** What the library takes for a favorite: the id and icon are Rust's to keep. */
export const asInput = ({ name, url, notify, landing, folder }: FavoriteInput): FavoriteInput => ({
  name,
  url,
  notify,
  landing,
  folder,
});

/** Two names are the same folder when they differ only in case or surrounding space. */
export const folderKey = (folder: string | null | undefined): string | null => {
  const key = folder?.trim().toLowerCase();
  return key ? key : null;
};

/** One line of a favorites list: a favorite on its own, or a folder standing for several. */
export type FavoriteEntry<T> =
  | { kind: "favorite"; favorite: T; index: number }
  | { kind: "folder"; name: string; members: { favorite: T; index: number }[] };

/**
 * The favorites as a list shows them. `shown` are the indexes into `favorites` the list has room
 * for, in order. A favorite with a folder is replaced by its folder, at the place of the first of
 * its favorites that is shown, and the folder holds every favorite filed in it, shown or not, so
 * opening it reaches them all. A folder none of whose favorites is shown is not listed.
 */
export function groupByFolder<T extends { folder?: string | null }>(
  favorites: readonly T[],
  shown: readonly number[] = favorites.map((_, index) => index),
): FavoriteEntry<T>[] {
  const entries: FavoriteEntry<T>[] = [];
  const listed = new Set<string>();
  for (const index of shown) {
    const favorite = favorites[index];
    const key = folderKey(favorite.folder);
    if (key === null) {
      entries.push({ kind: "favorite", favorite, index });
    } else if (!listed.has(key)) {
      listed.add(key);
      entries.push({
        kind: "folder",
        name: favorite.folder?.trim() ?? "",
        members: favorites.flatMap((member, at) =>
          folderKey(member.folder) === key ? [{ favorite: member, index: at }] : [],
        ),
      });
    }
  }
  return entries;
}

/** The folder names in use, each once, in list order. */
export function folderNames(favorites: readonly { folder?: string | null }[]): string[] {
  const names = new Map<string, string>();
  for (const { folder } of favorites) {
    const key = folderKey(folder);
    if (key !== null && !names.has(key)) names.set(key, folder?.trim() ?? "");
  }
  return [...names.values()];
}

/**
 * Every folder to offer when filing a favorite: the managed ones, then any a favorite names that
 * has no entry of its own (a file saved before folders were managed).
 */
export function folderChoices(
  favorites: readonly { folder?: string | null }[],
  folders: readonly Folder[],
): Folder[] {
  const known = new Map<string, Folder>();
  for (const folder of folders) {
    const key = folderKey(folder.name);
    if (key !== null && !known.has(key)) known.set(key, folder);
  }
  for (const name of folderNames(favorites)) {
    const key = folderKey(name);
    if (key !== null && !known.has(key)) known.set(key, { name });
  }
  return [...known.values()];
}

/** The icon the user gave a folder, if any. */
export function folderIcon(folders: readonly Folder[], name: string): string | undefined {
  const key = folderKey(name);
  return folders.find((folder) => folderKey(folder.name) === key)?.icon || undefined;
}

/**
 * The folders and favorites after `from` is renamed `to` (and given `icon`), with the favorites
 * filed in it following the new name. `from` is null for a folder being created. Null when `to`
 * is blank or names another folder.
 */
export function saveFolder(
  favorites: readonly FavoriteInput[],
  folders: readonly Folder[],
  from: string | null,
  to: string,
  icon: string | undefined,
): { favorites: FavoriteInput[]; folders: Folder[] } | null {
  const name = to.trim();
  const fromKey = folderKey(from);
  if (!name) return null;
  const taken = folderChoices(favorites, folders).some(
    (folder) => folderKey(folder.name) === folderKey(name) && folderKey(folder.name) !== fromKey,
  );
  if (taken) return null;
  const kept = folderChoices(favorites, folders);
  const at = kept.findIndex((folder) => folderKey(folder.name) === fromKey);
  // Editing the name and icon keeps the arrangement the folder opens as.
  const layout = at >= 0 ? kept[at].layout : undefined;
  const next: Folder = { name, ...(icon ? { icon } : {}), ...(layout ? { layout } : {}) };
  if (at >= 0) kept[at] = next;
  else kept.push(next);
  return {
    favorites: favorites.map((favorite) =>
      fromKey !== null && folderKey(favorite.folder) === fromKey
        ? { ...favorite, folder: name }
        : favorite,
    ),
    folders: kept,
  };
}

/** The folders and favorites after a folder is deleted: the favorites in it are left loose. */
export function deleteFolder(
  favorites: readonly FavoriteInput[],
  folders: readonly Folder[],
  name: string,
): { favorites: FavoriteInput[]; folders: Folder[] } {
  const key = folderKey(name);
  return {
    favorites: favorites.map((favorite) =>
      folderKey(favorite.folder) === key ? { ...favorite, folder: null } : favorite,
    ),
    folders: folders.filter((folder) => folderKey(folder.name) !== key),
  };
}

/** What is dragged onto something to be filed with it: a favorite, or a page that is open. */
export type GroupSource = { kind: "favorite"; id: string } | { kind: "page"; url: string };

/** What it is dropped on: a favorite, a folder, or a page that is open. */
export type GroupTarget = GroupSource | { kind: "folder"; name: string };

/** `base`, or `base 2`, `base 3`… the first that no folder already has. */
export function newFolderName(
  favorites: readonly { folder?: string | null }[],
  folders: readonly Folder[],
  base: string,
): string {
  const taken = new Set(folderChoices(favorites, folders).map((folder) => folderKey(folder.name)));
  let name = base;
  for (let n = 2; taken.has(folderKey(name)); n += 1) name = `${base} ${n}`;
  return name;
}

/**
 * The favorites once `source` is dropped on `target`, and the folder they share. Dropped on a
 * folder, the source joins it. Dropped on a favorite, both go into that favorite's folder, or
 * into the source's own, or into a new folder named `base` when neither is filed. A page that is
 * not a favorite yet becomes one at its site, with the page as its landing page; one whose site
 * already is a favorite uses that favorite. Null when nothing would change.
 */
export function groupIntoFolder(
  favorites: readonly Favorite[],
  folders: readonly Folder[],
  source: GroupSource,
  target: GroupTarget,
  base: string,
): { favorites: FavoriteInput[]; folder: string } | null {
  const next: FavoriteInput[] = favorites.map(asInput);
  const indexOf = (ref: GroupSource): number | null => {
    if (ref.kind === "favorite") {
      const index = favorites.findIndex((favorite) => favorite.id === ref.id);
      return index < 0 ? null : index;
    }
    const site = siteOf(ref.url);
    if (site === null) return null;
    const known = next.findIndex((favorite) => siteOf(favorite.url) === site);
    if (known >= 0) return known;
    const root = `${new URL(ref.url).origin}/`;
    next.push({
      name: favoriteName(ref.url),
      url: root,
      landing: ref.url === root ? null : ref.url,
    });
    return next.length - 1;
  };
  const from = indexOf(source);
  const to = target.kind === "folder" ? null : indexOf(target);
  if (from === null || (target.kind !== "folder" && to === null) || from === to) return null;
  const filed = (index: number | null) =>
    index === null ? "" : (next[index].folder?.trim() ?? "");
  const folder =
    target.kind === "folder"
      ? target.name.trim()
      : filed(to) || filed(from) || newFolderName(next, folders, base);
  if (!folder) return null;
  const key = folderKey(folder);
  const unchanged = [from, to].every(
    (index) => index === null || folderKey(next[index].folder) === key,
  );
  if (unchanged) return null;
  for (const index of [from, to]) if (index !== null) next[index] = { ...next[index], folder };
  return { favorites: next, folder };
}

/** The address a new session of a favorite starts at: its landing page when it has one, else its address. */
export function favoriteStartUrl(favorite: { url: string; landing?: string | null }): string {
  return favorite.landing || favorite.url;
}

/**
 * What a favorite's landing field means: `null` for blank (the favorite opens its address), the
 * address for an http(s) address or a `/path` on the favorite's own origin that stays on the
 * favorite's site, and `undefined` for anything else. Rust checks it again and is the authority;
 * this only lets the editor say so before saving.
 */
export function resolveLanding(input: string, favoriteUrl: string): string | null | undefined {
  const text = input.trim();
  if (text === "") return null;
  if (/\s/.test(text)) return undefined;
  let landing: URL;
  try {
    landing =
      text.startsWith("/") && !text.startsWith("//") ? new URL(text, favoriteUrl) : new URL(text);
  } catch {
    return undefined;
  }
  if (landing.protocol !== "https:" && landing.protocol !== "http:") return undefined;
  const site = siteOf(favoriteUrl);
  return site !== null && siteOf(landing.href) === site ? landing.href : undefined;
}

/** The name a new favorite gets: the site's host, or the site it belongs to, short enough for the library to accept. */
export function favoriteName(url: string): string {
  const host = displayHost(url);
  if (host.length <= MAX_FAVORITE_NAME_CHARS) return host;
  const site = siteOf(url);
  if (site && site.length <= MAX_FAVORITE_NAME_CHARS) return site;
  return host.slice(0, MAX_FAVORITE_NAME_CHARS);
}
