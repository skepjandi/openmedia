import { useState } from "react";
import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { Chevron } from "../../shared/Chevron";
import { displayHost, isFavoriteSite } from "../../shared/favorites";
import { FolderTile } from "../../shared/FolderTile";
import { CloseIcon, FolderIcon, PlusIcon, StarIcon } from "../../shared/icons";
import type { Bookmark, Bookmarks, Favorite } from "../../shared/ipc";
import { useIconForUrl } from "../../shared/siteIcons";
import { SiteTile } from "../../shared/SiteTile";
import { confirmDelete } from "../confirm/confirmAction";
import { MAX_FAVORITE_NAME } from "./presets";
import { Group, Section, dangerButton, field, primaryButton, quietButton } from "./ui";

const NO_FAVORITES: Favorite[] = [];
const NO_BOOKMARKS: Bookmarks = { items: [], folders: [] };

/**
 * The pages saved to remember, apart from the favorites: save the page in view, open, file or
 * remove a bookmark, and make, rename and delete folders. Free for everyone; nothing can be saved
 * while incognito.
 */
export function BookmarkSection() {
  const { items, folders } = useApp((s) => s.state?.bookmarks) ?? NO_BOOKMARKS;
  const canSave = useApp((s) => s.activeId !== null && !s.incognito.active);
  const saveBookmark = useApp((s) => s.saveBookmark);
  const addFolder = useApp((s) => s.addBookmarkFolder);
  const [openFolder, setOpenFolder] = useState<string | null>(null);
  const [naming, setNaming] = useState(false);
  const [newName, setNewName] = useState("");
  const t = useT();

  const createFolder = async () => {
    if (newName.trim() === "") return;
    if (await addFolder(newName)) {
      const typed = newName.trim().toLowerCase();
      setOpenFolder(folders.find((folder) => folder.toLowerCase() === typed) ?? newName.trim());
      setNewName("");
      setNaming(false);
    }
  };

  const loose = items.filter((bookmark) => bookmark.folder === undefined);

  return (
    <Section
      title={t("bookmark.title")}
      note={t("bookmark.note")}
      collapseId="settings.bookmarks"
      defaultOpen={false}
    >
      <div className="flex flex-col gap-4">
        <div>
          <button
            type="button"
            disabled={!canSave}
            onClick={() => void saveBookmark()}
            className={quietButton}
          >
            {t("bookmark.save")}
          </button>
        </div>

        {items.length === 0 && folders.length === 0 && (
          <p className="rounded-2xl border border-dashed border-hair px-4 py-5 text-sm text-paper/55">
            {t("bookmark.empty")}
          </p>
        )}

        {folders.length > 0 && (
          <Group>
            {folders.map((name) => (
              <FolderBlock
                key={name}
                name={name}
                members={items.filter((bookmark) => bookmark.folder === name)}
                folders={folders}
                expanded={openFolder === name}
                onToggle={() => setOpenFolder(openFolder === name ? null : name)}
                onGone={() => setOpenFolder(null)}
              />
            ))}
          </Group>
        )}

        {loose.length > 0 && (
          <Group>
            {loose.map((bookmark) => (
              <BookmarkRow key={bookmark.url} bookmark={bookmark} folders={folders} />
            ))}
          </Group>
        )}

        <div>
          <button
            type="button"
            aria-expanded={naming}
            onClick={() => setNaming(!naming)}
            className="flex items-center gap-2 px-1 py-1 text-sm font-medium text-accent"
          >
            <PlusIcon /> {t("bookmark.newFolder")}
          </button>
          {naming && (
            <form
              className="mt-3 flex flex-col gap-3 rounded-2xl border border-hair bg-paper/[0.04] px-4 py-3.5"
              onSubmit={(event) => {
                event.preventDefault();
                void createFolder();
              }}
            >
              <input
                aria-label={t("bookmark.folderName")}
                className={field}
                maxLength={MAX_FAVORITE_NAME}
                placeholder={t("bookmark.folderName")}
                value={newName}
                onChange={(event) => setNewName(event.target.value)}
              />
              <div className="flex gap-2">
                <button type="submit" className={primaryButton} disabled={newName.trim() === ""}>
                  {t("common.save")}
                </button>
                <button type="button" className={quietButton} onClick={() => setNaming(false)}>
                  {t("common.cancel")}
                </button>
              </div>
            </form>
          )}
        </div>
      </div>
    </Section>
  );
}

interface FolderBlockProps {
  name: string;
  members: Bookmark[];
  folders: string[];
  expanded: boolean;
  onToggle: () => void;
  onGone: () => void;
}

function FolderBlock({ name, members, folders, expanded, onToggle, onGone }: FolderBlockProps) {
  const renameFolder = useApp((s) => s.renameBookmarkFolder);
  const removeFolder = useApp((s) => s.removeBookmarkFolder);
  const [draft, setDraft] = useState(name);
  const [confirming, setConfirming] = useState(false);
  const t = useT();

  const rename = async () => {
    if (await renameFolder(name, draft)) onGone();
  };

  return (
    <div>
      <button
        type="button"
        aria-expanded={expanded}
        aria-label={t("bookmark.folder", { name })}
        onClick={onToggle}
        className="flex w-full items-center gap-3 px-4 py-3 text-start active:bg-paper/[0.06]"
      >
        <FolderTile members={[]} />
        <span className="min-w-0 flex-1">
          <span className="block truncate text-base font-medium">{name}</span>
          <span className="block truncate text-sm text-paper/55">
            {members.length === 0
              ? t("bookmark.folderEmpty")
              : members.map((member) => member.title).join(", ")}
          </span>
        </span>
        <Chevron open={expanded} />
      </button>
      {expanded && (
        <div className="border-t border-hair bg-paper/[0.03]">
          {members.map((bookmark) => (
            <BookmarkRow key={bookmark.url} bookmark={bookmark} folders={folders} />
          ))}
          <div className="flex flex-col gap-3 border-t border-hair px-4 py-3.5">
            <input
              aria-label={t("bookmark.folderName")}
              className={field}
              maxLength={MAX_FAVORITE_NAME}
              value={draft}
              onChange={(event) => setDraft(event.target.value)}
            />
            {confirming && (
              <p className="text-sm text-paper/70">{t("bookmark.folderDeleteNote")}</p>
            )}
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                className={primaryButton}
                disabled={draft.trim() === "" || draft.trim() === name}
                onClick={() => void rename()}
              >
                {t("common.save")}
              </button>
              {confirming ? (
                <button
                  type="button"
                  className={`${dangerButton} ms-auto`}
                  onClick={() => {
                    void removeFolder(name);
                    onGone();
                  }}
                >
                  {t("common.delete")}
                </button>
              ) : (
                <button
                  type="button"
                  className={`${quietButton} ms-auto`}
                  onClick={() => setConfirming(true)}
                >
                  {t("common.delete")}
                </button>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

function BookmarkRow({ bookmark, folders }: { bookmark: Bookmark; folders: string[] }) {
  const favorites = useApp((s) => s.state?.favorites) ?? NO_FAVORITES;
  const openBookmark = useApp((s) => s.openBookmark);
  const removeBookmark = useApp((s) => s.removeBookmark);
  const moveBookmark = useApp((s) => s.moveBookmark);
  const bookmarkToFavorite = useApp((s) => s.bookmarkToFavorite);
  const icon = useIconForUrl(bookmark.url, favorites);
  const t = useT();

  return (
    <div className="flex items-center gap-2 ps-4 pe-2 py-2.5">
      <button
        type="button"
        onClick={() => {
          useApp.getState().closeSheet();
          openBookmark(bookmark.url);
        }}
        className="flex min-w-0 flex-1 items-center gap-3 text-start"
      >
        <SiteTile name={displayHost(bookmark.url)} icon={icon} />
        <span className="min-w-0 flex-1">
          <span className="block truncate text-base">{bookmark.title}</span>
          <span className="block truncate text-sm text-paper/55">{displayHost(bookmark.url)}</span>
        </span>
      </button>
      {folders.length > 0 && (
        <span className="relative grid size-9 shrink-0 place-items-center rounded-full text-paper/55 focus-within:outline-2 focus-within:outline-accent active:bg-paper/[0.08]">
          <FolderIcon />
          <select
            aria-label={t("bookmark.moveTo", { title: bookmark.title })}
            value={bookmark.folder ?? ""}
            onChange={(event) => void moveBookmark(bookmark.url, event.target.value || undefined)}
            className="absolute inset-0 cursor-pointer text-base opacity-0"
          >
            <option value="">{t("bookmark.noFolder")}</option>
            {folders.map((folder) => (
              <option key={folder} value={folder}>
                {folder}
              </option>
            ))}
          </select>
        </span>
      )}
      {!isFavoriteSite(favorites, bookmark.url) && (
        <button
          type="button"
          aria-label={t("bookmark.toFavorite", { title: bookmark.title })}
          onClick={() => void bookmarkToFavorite(bookmark.url)}
          className="grid size-9 shrink-0 place-items-center rounded-full text-paper/55 active:bg-paper/[0.08]"
        >
          <StarIcon />
        </button>
      )}
      <button
        type="button"
        aria-label={t("bookmark.removeOne", { title: bookmark.title })}
        onClick={() =>
          void confirmDelete(t("bookmark.removeConfirm"), t("common.remove"), t).then(
            (accepted) => {
              if (accepted) void removeBookmark(bookmark.url);
            },
          )
        }
        className="grid size-9 shrink-0 place-items-center rounded-full text-paper/55 active:bg-paper/[0.08]"
      >
        <CloseIcon />
      </button>
    </div>
  );
}
