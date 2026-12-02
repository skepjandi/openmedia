import { useState, type ReactNode } from "react";
import { selectQuickFolders, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { displayHost, folderIcon, folderKey, groupByFolder } from "../../shared/favorites";
import { DownIcon, UpIcon } from "../../shared/icons";
import type { Favorite } from "../../shared/ipc";
import { FolderTile } from "../../shared/FolderTile";
import { PlayingBadge } from "../../shared/PlayingBadge";
import { SiteTile } from "../../shared/SiteTile";
import { Group } from "../settings/ui";
import { sessionForFavorite } from "../web/sessions";
import { favoriteDropKey, folderDropKey, useGroupInto } from "./groupDrop";
import { dropKeyAt, useDropHover, useHoldDrag, useIsDropTarget } from "./holdDrag";

/**
 * The favorites at `shown` (indexes into `favorites`) as rows, with the ones filed in a folder
 * collected under it. A folder opens in place and holds every favorite filed in it. Hold a
 * favorite and drop it on another, or on a folder, to put them in a folder.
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
  const groupInto = useGroupInto();
  const [opened, setOpened] = useState<ReadonlySet<string>>(new Set());
  const t = useT();

  const groupFavorite = (favorite: Favorite) => async (targetKey: string) => {
    const folder = await groupInto({ kind: "favorite", id: favorite.id }, targetKey);
    const key = folderKey(folder);
    if (key !== null) setOpened((current) => new Set(current).add(key));
  };

  const isLive = (favorite: Favorite) =>
    sessionForFavorite([...sessions], favorite.url, sites) !== undefined;
  const row = (favorite: Favorite) => (
    <QuickRow
      key={favorite.id}
      favorite={favorite}
      live={isLive(favorite)}
      playing={sessionForFavorite([...sessions], favorite.url, sites)?.playing === true}
      onOpen={() => openFavorite(favorite)}
      onGroup={(targetKey) => void groupFavorite(favorite)(targetKey)}
    />
  );

  return (
    <Group>
      {groupByFolder(favorites, shown).map((entry) => {
        if (entry.kind === "favorite") return row(entry.favorite);
        const key = folderKey(entry.name) ?? entry.name;
        const expanded = opened.has(key);
        const live = entry.members.some((member) => isLive(member.favorite));
        return (
          <FolderDrop key={`folder:${key}`} dropKey={folderDropKey(entry.name)}>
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
          </FolderDrop>
        );
      })}
    </Group>
  );
}

const DROP_HIGHLIGHT = "bg-accent/15 ring-2 ring-inset ring-accent";

/** A folder row and what it holds, which a favorite can be dropped on. */
function FolderDrop({ dropKey, children }: { dropKey: string; children: ReactNode }) {
  const dropTarget = useIsDropTarget(dropKey);
  return (
    <div data-drop-key={dropKey} className={dropTarget ? DROP_HIGHLIGHT : undefined}>
      {children}
    </div>
  );
}

export function QuickRow({
  favorite,
  live,
  playing,
  onOpen,
  onGroup,
}: {
  favorite: Favorite;
  live: boolean;
  playing: boolean;
  onOpen: () => void;
  onGroup: (targetKey: string) => void;
}) {
  const t = useT();
  const dropKey = favoriteDropKey(favorite.id);
  const dropTarget = useIsDropTarget(dropKey);
  const { lifted, offset, guardClick, handlers } = useHoldDrag({
    enabled: true,
    onDrag: (point) => useDropHover.getState().setOver(dropKeyAt(point.x, point.y, dropKey, 1)),
    onDrop: (point) => {
      const target = dropKeyAt(point.x, point.y, dropKey, 1);
      if (target !== null) onGroup(target);
    },
    onEnd: () => useDropHover.getState().setOver(null),
  });
  return (
    <div
      data-drop-key={dropKey}
      data-lifted={lifted ? "true" : undefined}
      style={lifted ? { transform: `translateY(${offset}px) scale(1.02)` } : undefined}
      className={`relative transition-[transform,box-shadow] duration-150 ${
        lifted ? "z-10 rounded-xl bg-ink shadow-2xl shadow-black/50" : ""
      } ${dropTarget ? DROP_HIGHLIGHT : ""}`}
    >
      <button
        type="button"
        onClick={guardClick(onOpen)}
        {...handlers}
        className="flex w-full select-none items-center gap-3 px-4 py-3 text-start active:bg-paper/[0.06]"
      >
        <span className="relative shrink-0">
          <SiteTile name={favorite.name} icon={favorite.icon} />
          {playing && <PlayingBadge label={t("media.playing")} />}
        </span>
        <span className="min-w-0 flex-1">
          <span className="block truncate text-base font-medium">{favorite.name}</span>
          <span className="block truncate text-sm text-paper/55">{displayHost(favorite.url)}</span>
        </span>
        <span className={`shrink-0 text-sm ${live ? "text-accent" : "text-paper/40"}`}>
          {live ? t("tabs.isOpen") : t("tabs.notOpen")}
        </span>
      </button>
    </div>
  );
}
