import type { Session } from "../web/sessions";

/**
 * The open pages the ring lists after quick access, from `tabs` in the order given. A page a
 * favorite already shows (`taken`) is left out. A bookmark is something to remember, not quick
 * access, so a page that is only a bookmark stays out of the ring (it is still in Tabs), unless a
 * favorite owns it (`favoriteIds`).
 */
export function ringTabs(
  tabs: readonly Session[],
  taken: ReadonlySet<string>,
  favoriteIds: ReadonlySet<string>,
  bookmarkedUrls: ReadonlySet<string>,
): Session[] {
  return tabs.filter(
    (session) =>
      !taken.has(session.id) &&
      (favoriteIds.has(session.id) || !bookmarkedUrls.has(session.url ?? session.openedUrl)),
  );
}
