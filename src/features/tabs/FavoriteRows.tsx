import { useState } from "react";
import { selectQuickFolders, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { displayHost, folderIcon, folderKey, groupByFolder } from "../../shared/favorites";
import { DownIcon, FolderIcon, UpIcon } from "../../shared/icons";
import type { Favorite } from "../../shared/ipc";
import { FolderTile } from "../../shared/FolderTile";
import { PlayingBadge } from "../../shared/PlayingBadge";
import { SiteTile } from "../../shared/SiteTile";
import { Group } from "../settings/ui";
import { sessionForFavorite } from "../web/sessions";
import { AddToFolderDialog } from "./AddToFolderDialog";

/**
 * The favorites at `shown` (indexes into `favorites`) as rows, with the ones filed in a folder
 * collected under it. A folder opens in place and holds every favorite filed in it.
 */
export function FavoriteRows({
  favorites,
  shown,
}: {
  favorites: readonly Favorite[];
  shown: readonly number[];
}) {
  const sessions = useApp((s) => s.sessions);
  const sites = useApp((s) => s.sites);
  const folders = useApp(selectQuickFolders);
  const openFavorite = useApp((s) => s.openFavorite);
  const [opened, setOpened] = useState<ReadonlySet<string>>(new Set());
  const [filing, setFiling] = useState<Favorite | null>(null);
  const t = useT();

  const isLive = (favorite: Favorite) =>
    sessionForFavorite(
      [...sessions],
      favorite.url,
      sites,
      favorite.separateSignIn ? favorite.id : undefined,
    ) !== undefined;
  const row = (favorite: Favorite) => (
    <QuickRow
      key={favorite.id}
      favorite={favorite}
      live={isLive(favorite)}
      playing={
        sessionForFavorite(
          [...sessions],
          favorite.url,
          sites,
          favorite.separateSignIn ? favorite.id : undefined,
        )?.playing === true
      }
      onOpen={() => openFavorite(favorite)}
      onAddToFolder={() => setFiling(favorite)}
    />
  );

  return (
    <>
      <Group>
        {groupByFolder(favorites, shown).map((entry) => {
          if (entry.kind === "favorite") return row(entry.favorite);
          const key = folderKey(entry.name) ?? entry.name;
          const expanded = opened.has(key);
          const live = entry.members.some((member) => isLive(member.favorite));
          return (
            <div key={`folder:${key}`}>
              <button
                type="button"
                aria-expanded={expanded}
                aria-label={t("favorites.folderOpen", { name: entry.name })}
                onClick={() =>
                  setOpened((current) => {
                    const next = new Set(current);
                    if (!next.delete(key)) next.add(key);
                    return next;
                  })
                }
                className="flex w-full items-center gap-3 px-4 py-3 text-start active:bg-paper/[0.06]"
              >
                <FolderTile
                  icon={folderIcon(folders, entry.name)}
                  members={entry.members.map((member) => member.favorite)}
                />
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-base font-medium">{entry.name}</span>
                  <span className="block truncate text-sm text-paper/55">
                    {entry.members.map((member) => member.favorite.name).join(", ")}
                  </span>
                </span>
                <span className={`shrink-0 text-sm ${live ? "text-accent" : "text-paper/40"}`}>
                  {entry.members.length}
                </span>
                <span aria-hidden="true" className="shrink-0 text-paper/45">
                  {expanded ? <UpIcon /> : <DownIcon />}
                </span>
              </button>
              {expanded && (
                <div className="border-t border-hair bg-paper/[0.03] ps-4">
                  {entry.members.map((member) => row(member.favorite))}
                </div>
              )}
            </div>
          );
        })}
      </Group>
      {filing && (
        <AddToFolderDialog
          source={{ kind: "favorite", id: filing.id }}
          name={filing.name}
          onClose={() => setFiling(null)}
        />
      )}
    </>
  );
}

export function QuickRow({
  favorite,
  live,
  playing,
  onOpen,
  onAddToFolder,
}: {
  favorite: Favorite;
  live: boolean;
  playing: boolean;
  onOpen: () => void;
  onAddToFolder: () => void;
}) {
  const t = useT();
  return (
    <div className="flex items-center">
      <button
        type="button"
        onClick={onOpen}
        className="flex min-w-0 flex-1 items-center gap-3 px-4 py-3 text-start active:bg-paper/[0.06]"
      >
        <span className="relative shrink-0">
          <SiteTile name={favorite.name} icon={favorite.icon} />
          {playing && <PlayingBadge label={t("media.playing")} />}
        </span>
        <span className="min-w-0 flex-1">
          <span className="block truncate text-base font-medium">{favorite.name}</span>
          {favorite.separateSignIn && (
            <span className="mt-0.5 inline-flex rounded-full bg-paper/10 px-2 py-0.5 text-xs text-paper/65">
              {t("favorites.separateSignInBadge")}
            </span>
          )}
          <span className="block truncate text-sm text-paper/55">{displayHost(favorite.url)}</span>
        </span>
        <span className={`shrink-0 text-sm ${live ? "text-accent" : "text-paper/40"}`}>
          {live ? t("tabs.isOpen") : t("tabs.notOpen")}
        </span>
      </button>
      <button
        type="button"
        aria-label={t("folders.addToTitle", { name: favorite.name })}
        onClick={onAddToFolder}
        className="grid size-12 shrink-0 place-items-center text-paper/55 active:bg-paper/[0.06]"
      >
        <FolderIcon size={18} />
      </button>
    </div>
  );
}
