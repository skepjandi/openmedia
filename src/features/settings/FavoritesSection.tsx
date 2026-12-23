import { useEffect, useState } from "react";
import type { Favorite, FavoriteInput, Folder, SiteSettings } from "../../shared/ipc";
import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import {
  QUICK_ACCESS_LIMIT,
  asInput,
  folderChoices,
  folderKey,
  recipeForFavorite,
  resolveLanding,
} from "../../shared/favorites";
import { DownIcon, ForwardIcon, FolderIcon, PlusIcon, StarIcon, UpIcon } from "../../shared/icons";
import { shortcuts } from "../../shared/ipc";
import { overrideCount } from "../../shared/overrides";
import { SiteTile } from "../../shared/SiteTile";
import { siteOf } from "../../shared/site";
import { isAndroid, isIos, isLinux, isMac } from "../../shared/platform";
import { normalizeWebUrl } from "../../shared/url";
import { pinFavoriteDescriptor } from "../shortcuts/shortcuts";
import { describeAddress } from "../history/address";
import { confirmDelete } from "../confirm/confirmAction";
import { MarginSlider } from "./MarginSlider";
import { NavRow } from "./SiteParts";
import { MAX_FAVORITE_NAME } from "./presets";
import { Switch } from "./Switch";
import { SeparateSignInControl } from "./SeparateSignInControl";
import { Group, GroupLabel, Section, field, primaryButton, quietButton } from "./ui";
import { Picker } from "./Picker";

/**
 * The favorites list is as long as the user likes; the first few are the quick-access menu that
 * fans out from the floating button. Every change saves at once, so the list in Settings never
 * disagrees with the one a recipe's star edits.
 */
export function FavoritesSection() {
  const favorites = useApp((s) => s.state?.favorites) ?? [];
  const folders = useApp((s) => s.state?.folders) ?? [];
  const saveFavorites = useApp((s) => s.saveFavorites);
  const sites = useApp((s) => s.sites);
  const t = useT();

  return (
    <Section
      title={t("favorites.title")}
      note={t("favorites.note", { limit: QUICK_ACCESS_LIMIT })}
      collapseId="settings.favorites"
    >
      <FavoritesEditor
        favorites={favorites}
        folders={folders}
        save={saveFavorites}
        recipes={sites}
        recipeSheet="recipes"
      />
    </Section>
  );
}

interface EditorListProps {
  favorites: Favorite[];
  /** The managed folders of the same set, offered when filing a favorite. */
  folders: readonly Folder[];
  /** Replaces the whole list; resolves true when it was saved. */
  save: (favorites: FavoriteInput[]) => Promise<boolean>;
  /** Shown when quick access is empty; the default points at starring a recipe. */
  emptyText?: string;
  /** The installed recipes; a favorite whose site has one gets a button that opens it. */
  recipes?: SiteSettings[];
  /** Opens the matching recipe list so its stars update this favorites list. */
  recipeSheet: "recipes" | "incognito-recipes";
  /** `more` renders only the favorites past quick access, for the page that lists them. */
  part?: "all" | "more";
}

/**
 * The quick-access group, the rest, and the add button, for whichever list it is given.
 */
export function FavoritesEditor({
  favorites,
  folders: managedFolders,
  save,
  emptyText,
  recipes,
  recipeSheet,
  part = "all",
}: EditorListProps) {
  const problem = useApp((s) => s.error);
  const openSheet = useApp((s) => s.openSheet);
  const openRecipe = useApp((s) => s.openRecipe);
  const focusFavoriteId = useApp((s) => s.focusFavoriteId);
  const clearFavoriteFocus = useApp((s) => s.clearFavoriteFocus);
  const [editing, setEditing] = useState<number | "new" | null>(null);
  const t = useT();

  const limit = QUICK_ACCESS_LIMIT;
  const focusIndex =
    focusFavoriteId && part !== "more" && recipeSheet === "recipes"
      ? favorites.slice(0, limit).findIndex((favorite) => favorite.id === focusFavoriteId)
      : -1;
  const [shownFocus, setShownFocus] = useState<string | null>(null);
  if (focusFavoriteId && focusIndex >= 0 && shownFocus !== focusFavoriteId) {
    setShownFocus(focusFavoriteId);
    setEditing(focusIndex);
  } else if (!focusFavoriteId && shownFocus !== null) {
    setShownFocus(null);
  }
  useEffect(() => {
    if (!focusFavoriteId || shownFocus !== focusFavoriteId) return;
    clearFavoriteFocus();
    requestAnimationFrame(() =>
      document
        .querySelector(`[data-favorite="${CSS.escape(focusFavoriteId)}"]`)
        ?.scrollIntoView({ block: "center" }),
    );
  }, [focusFavoriteId, shownFocus, clearFavoriteFocus]);
  const quick = favorites.slice(0, limit);
  const more = favorites.slice(QUICK_ACCESS_LIMIT);

  const replaceAll = (next: FavoriteInput[]) => {
    setEditing(null);
    return save(next);
  };

  const move = (index: number, by: -1 | 1) => {
    const next = favorites.map(asInput);
    [next[index], next[index + by]] = [next[index + by], next[index]];
    void replaceAll(next);
  };

  const commit = (index: number | "new", entry: FavoriteInput) => {
    const next = favorites.map(asInput);
    if (index === "new") next.push(entry);
    else next[index] = entry;
    return replaceAll(next);
  };

  /** A favorite with its own sign-in takes that sign-in's saved data with it, so that one asks. */
  const remove = async (index: number) => {
    if (
      favorites[index].separateSignIn &&
      !(await confirmDelete(t("favorites.separateSignInEraseConfirm"), t("common.remove"), t))
    )
      return;
    await replaceAll(favorites.map(asInput).filter((_, at) => at !== index));
  };

  const folders = folderChoices(favorites, managedFolders);

  const renderRow = (favorite: Favorite, index: number) => {
    const recipe = recipes && recipeForFavorite(recipes, favorite.url);
    return (
      <FavoriteRow
        key={favorite.id}
        favorite={favorite}
        first={index === 0}
        last={index === favorites.length - 1}
        editing={editing === index}
        folders={folders}
        showNotify={index < limit}
        onEdit={() => setEditing(editing === index ? null : index)}
        onMove={(by) => move(index, by)}
        onCommit={(entry) => commit(index, entry)}
        onRemove={() => remove(index)}
        onOpenRecipe={recipe ? () => openRecipe(recipe.recipeId) : undefined}
        marginRecipe={recipeSheet === "recipes" ? recipe : undefined}
        playsInBackground={recipeSheet === "recipes"}
        allowShortcut={recipeSheet === "recipes"}
      />
    );
  };

  if (part === "more") {
    if (more.length === 0) return null;
    return (
      <Group>
        {more.map((favorite, index) => renderRow(favorite, index + QUICK_ACCESS_LIMIT))}
      </Group>
    );
  }

  return (
    <>
      <GroupLabel>{t("favorites.quickAccess", { count: quick.length, limit })}</GroupLabel>
      {quick.length === 0 ? (
        <p className="rounded-2xl border border-dashed border-hair px-4 py-5 text-sm text-paper/55">
          {emptyText ?? t("favorites.quickEmpty")}
        </p>
      ) : (
        <Group>{quick.map((favorite, index) => renderRow(favorite, index))}</Group>
      )}
      {more.length > 0 && (
        <button
          type="button"
          onClick={() =>
            openSheet(recipeSheet === "recipes" ? "more-favorites" : "incognito-more-favorites")
          }
          className="mt-5 flex w-full items-center justify-between px-1 pt-1 pb-2 text-start text-[13px] font-medium text-paper/60"
        >
          <span>{t("favorites.more", { count: more.length })}</span>
          <span aria-hidden="true" className="text-paper/45 rtl:-scale-x-100">
            <ForwardIcon />
          </span>
        </button>
      )}

      <div className="mt-4">
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
          <button
            type="button"
            aria-expanded={editing === "new"}
            onClick={() => setEditing(editing === "new" ? null : "new")}
            className="flex items-center gap-2 px-1 py-1 text-sm font-medium text-accent"
          >
            <PlusIcon /> {t("favorites.custom")}
          </button>
          <button
            type="button"
            onClick={() => openSheet(recipeSheet)}
            className="flex items-center gap-2 px-1 py-1 text-sm font-medium text-accent"
          >
            <span aria-hidden="true" className="rtl:-scale-x-100">
              <ForwardIcon />
            </span>
            {t("favorites.addFromRecipes")}
          </button>
          <button
            type="button"
            onClick={() => openSheet(recipeSheet === "recipes" ? "folders" : "incognito-folders")}
            className="flex items-center gap-2 px-1 py-1 text-sm font-medium text-accent"
          >
            <FolderIcon /> {t("favorites.folderManage")}
          </button>
        </div>
        {editing === "new" && (
          <div className="mt-3 overflow-hidden rounded-2xl border border-hair bg-paper/[0.04]">
            <FavoriteEditor
              initial={{ name: "", url: "" }}
              folders={folders}
              showNotify={favorites.length < limit}
              hint={favorites.length >= limit ? t("favorites.quickFull") : undefined}
              onCommit={(entry) => commit("new", entry)}
              onCancel={() => setEditing(null)}
            />
          </div>
        )}
      </div>

      {problem && <p className="mt-3 px-1 text-sm text-accent">{problem}</p>}
    </>
  );
}

interface RowProps {
  favorite: Favorite;
  first: boolean;
  last: boolean;
  editing: boolean;
  /** The folders a favorite can be filed in. */
  folders: Folder[];
  /** Only a quick-access favorite can notify, so only its editor offers the switch. */
  showNotify: boolean;
  onEdit: () => void;
  onMove: (by: -1 | 1) => void;
  onCommit: (entry: FavoriteInput) => Promise<boolean>;
  onRemove: () => void;
  /** Present when the favorite's site has an installed recipe. */
  onOpenRecipe?: () => void;
  /** The recipe whose bottom margin the editor shows; absent for incognito and recipe-less favorites. */
  marginRecipe?: SiteSettings;
  /** Offers the background playback and picture-in-picture switches; off for incognito, which must not write its sites to the library. */
  playsInBackground?: boolean;
  allowShortcut: boolean;
}

function FavoriteRow({
  favorite,
  first,
  last,
  editing,
  folders,
  showNotify,
  onEdit,
  onMove,
  onCommit,
  onRemove,
  onOpenRecipe,
  marginRecipe,
  playsInBackground,
  allowShortcut,
}: RowProps) {
  const { host } = describeAddress(favorite.url);
  const arrow = "grid size-10 place-items-center text-paper/65 disabled:opacity-20";
  const t = useT();

  return (
    <div data-favorite={favorite.id}>
      <div className="flex items-center pe-1">
        <button
          type="button"
          aria-expanded={editing}
          aria-label={t("favorites.edit", { name: favorite.name })}
          onClick={onEdit}
          className="flex min-w-0 flex-1 items-center gap-3 py-2.5 ps-4 text-start"
        >
          <SiteTile name={favorite.name} icon={favorite.icon} />
          <span className="min-w-0 flex-1">
            <span className="block truncate text-base font-medium">{favorite.name}</span>
            <span className="block truncate text-sm text-paper/55">
              {favorite.folder ? `${host} · ${favorite.folder}` : host}
            </span>
          </span>
        </button>
        <button
          type="button"
          aria-pressed
          aria-label={t("recipes.removeFavorite", { name: favorite.name })}
          onClick={onRemove}
          className="grid size-10 place-items-center text-accent"
        >
          <StarIcon filled />
        </button>
        <button
          type="button"
          aria-label={t("favorites.moveUp", { name: favorite.name })}
          disabled={first}
          onClick={() => onMove(-1)}
          className={arrow}
        >
          <UpIcon />
        </button>
        <button
          type="button"
          aria-label={t("favorites.moveDown", { name: favorite.name })}
          disabled={last}
          onClick={() => onMove(1)}
          className={arrow}
        >
          <DownIcon />
        </button>
      </div>
      {editing && (
        <FavoriteEditor
          initial={{
            name: favorite.name,
            url: favorite.url,
            notify: favorite.notify,
            landing: favorite.landing,
            folder: favorite.folder,
            lock: favorite.lock,
          }}
          folders={folders}
          showNotify={showNotify}
          onCommit={onCommit}
          onCancel={onEdit}
          onRemove={onRemove}
          onOpenRecipe={onOpenRecipe}
          playsInBackground={playsInBackground}
          marginRecipe={marginRecipe}
          favorite={favorite}
          allowShortcut={allowShortcut}
        />
      )}
    </div>
  );
}

interface EditorProps {
  initial: FavoriteInput;
  folders: Folder[];
  showNotify: boolean;
  hint?: string;
  onCommit: (entry: FavoriteInput) => Promise<boolean>;
  onCancel: () => void;
  onRemove?: () => void;
  onOpenRecipe?: () => void;
  marginRecipe?: SiteSettings;
  playsInBackground?: boolean;
  allowShortcut?: boolean;
  /** The favorite to expand again when one of its site pages closes; only the main list can. */
  focusId?: string;
  favorite?: Favorite;
}

function FavoriteEditor({
  initial,
  folders,
  showNotify,
  hint,
  onCommit,
  onCancel,
  onRemove,
  onOpenRecipe,
  marginRecipe,
  playsInBackground,
  allowShortcut,
  focusId,
  favorite,
}: EditorProps) {
  const [name, setName] = useState(initial.name);
  const [url, setUrl] = useState(initial.url);
  const [landing, setLanding] = useState(initial.landing ?? "");
  const [notify, setNotify] = useState(initial.notify ?? true);
  const [folder, setFolder] = useState(initial.folder ?? "");
  const [lock, setLock] = useState(initial.lock ?? false);
  const [problem, setProblem] = useState<string | null>(null);
  const [separateSignIn, setSeparateSignIn] = useState(favorite?.separateSignIn ?? false);
  const [pinSupported, setPinSupported] = useState(false);
  const [showShortcutGuide, setShowShortcutGuide] = useState(false);
  const t = useT();
  useEffect(() => {
    if (!favorite || !allowShortcut || !isAndroid()) return;
    let active = true;
    void shortcuts.canPinFavorite().then(
      (supported) => active && setPinSupported(supported),
      () => active && setPinSupported(false),
    );
    return () => {
      active = false;
    };
  }, [allowShortcut, favorite]);

  const pinFavorite = async () => {
    if (!favorite) return;
    const descriptor = pinFavoriteDescriptor(favorite);
    if (!descriptor) {
      setProblem(t("shortcuts.pinFailed"));
      return;
    }
    try {
      await shortcuts.pinFavorite(descriptor);
    } catch {
      setProblem(t("shortcuts.pinFailed"));
    }
  };

  const done = async () => {
    const address = normalizeWebUrl(url);
    if (!name.trim() || !address) {
      setProblem(t("favorites.invalid"));
      return;
    }
    const resolved = resolveLanding(landing, address);
    if (resolved === undefined) {
      setProblem(t("favorites.landingInvalid"));
      return;
    }
    await onCommit({
      id: initial.id,
      name: name.trim(),
      url: address,
      notify,
      landing: resolved,
      folder: folder.trim() || null,
      lock,
      separateSignIn,
    });
  };

  return (
    <div className="flex flex-col gap-2.5 border-t border-hair bg-paper/[0.03] px-4 py-3.5">
      <input
        aria-label={t("favorites.nameLabel")}
        className={field}
        maxLength={MAX_FAVORITE_NAME}
        placeholder={t("favorites.namePlaceholder")}
        value={name}
        onChange={(event) => {
          setProblem(null);
          setName(event.target.value);
        }}
      />
      <input
        aria-label={t("favorites.addressLabel")}
        className={field}
        autoCapitalize="none"
        autoCorrect="off"
        inputMode="url"
        placeholder={t("favorites.addressPlaceholder")}
        value={url}
        onChange={(event) => {
          setProblem(null);
          setUrl(event.target.value);
        }}
      />
      <Picker
        label={t("favorites.folderLabel")}
        value={folders.find((entry) => folderKey(entry.name) === folderKey(folder))?.name ?? ""}
        options={[
          { value: "", label: t("favorites.folderNone") },
          ...folders.map((entry) => ({
            value: entry.name,
            label: entry.name,
          })),
        ]}
        onChange={(next) => {
          setProblem(null);
          setFolder(next);
        }}
      />
      <div className="flex flex-col gap-1.5">
        <div className="text-sm font-medium">{t("favorites.landingLabel")}</div>
        <p className="text-sm leading-snug text-paper/55">{t("favorites.landingNote")}</p>
        <input
          aria-label={t("favorites.landingLabel")}
          className={field}
          autoCapitalize="none"
          autoCorrect="off"
          inputMode="url"
          placeholder={t("favorites.landingPlaceholder")}
          value={landing}
          onChange={(event) => {
            setProblem(null);
            setLanding(event.target.value);
          }}
        />
        {landing.trim() !== "" && (
          <button
            type="button"
            onClick={() => {
              setProblem(null);
              setLanding("");
            }}
            className={`self-start ${quietButton}`}
          >
            {t("favorites.landingReset")}
          </button>
        )}
      </div>
      {showNotify && (
        <div className="-mx-4">
          <Switch label={t("favorites.notify")} checked={notify} onChange={setNotify} />
        </div>
      )}
      {!isLinux() && (
        <div className="-mx-4">
          <Switch label={t("favorites.lock")} checked={lock} onChange={setLock} />
        </div>
      )}
      <SeparateSignInControl checked={separateSignIn} onChange={setSeparateSignIn} />
      {playsInBackground && !isIos() && <BackgroundMedia url={url} />}
      {playsInBackground && isMac() && !isIos() && <PictureInPicture url={url} />}
      <SitePages initial={initial} video={playsInBackground} favoriteId={focusId} />
      {(problem ?? hint) && (
        <p className={`text-sm ${problem ? "text-accent" : "text-paper/55"}`}>{problem ?? hint}</p>
      )}
      {marginRecipe && <FavoriteMargin site={marginRecipe} />}
      {onOpenRecipe && (
        <button type="button" onClick={onOpenRecipe} className={`self-start ${quietButton}`}>
          {t("favorites.openRecipe")}
        </button>
      )}
      {allowShortcut && favorite && isAndroid() && pinSupported && (
        <button
          type="button"
          onClick={() => void pinFavorite()}
          className={`self-start ${quietButton}`}
        >
          {t("shortcuts.addHome")}
        </button>
      )}
      {allowShortcut && favorite && isIos() && (
        <button
          type="button"
          onClick={() => setShowShortcutGuide(true)}
          className={`self-start ${quietButton}`}
        >
          {t("shortcuts.addHome")}
        </button>
      )}
      {showShortcutGuide && (
        <div
          className="fixed inset-0 z-[100] flex items-end justify-center bg-black/60 p-3"
          role="presentation"
          onClick={() => setShowShortcutGuide(false)}
        >
          <section
            role="dialog"
            aria-modal="true"
            aria-labelledby="favorite-shortcut-title"
            className="w-full max-w-lg rounded-3xl border border-hair bg-ink p-5 text-paper shadow-2xl"
            onClick={(event) => event.stopPropagation()}
          >
            <h2 id="favorite-shortcut-title" className="text-lg font-semibold">
              {t("shortcuts.iosTitle")}
            </h2>
            <p className="mt-2 text-sm leading-relaxed text-paper/70">{t("shortcuts.iosSteps")}</p>
            <p className="mt-2 text-sm leading-relaxed text-paper/70">
              {t("shortcuts.iosDisclaimer")}
            </p>
            <div className="mt-5 flex gap-2">
              <button
                type="button"
                className={primaryButton}
                onClick={() => {
                  void shortcuts
                    .openShortcutsApp()
                    .catch(() => setProblem(t("shortcuts.openFailed")));
                  setShowShortcutGuide(false);
                }}
              >
                {t("shortcuts.openShortcuts")}
              </button>
              <button
                type="button"
                className={quietButton}
                onClick={() => setShowShortcutGuide(false)}
              >
                {t("common.cancel")}
              </button>
            </div>
          </section>
        </div>
      )}
      <div className="flex items-center gap-2">
        <button type="button" onClick={() => void done()} className={primaryButton}>
          {t("common.save")}
        </button>
        <button type="button" onClick={onCancel} className={quietButton}>
          {t("common.cancel")}
        </button>
        {onRemove && (
          <button type="button" onClick={onRemove} className={`${quietButton} ms-auto text-danger`}>
            {t("common.remove")}
          </button>
        )}
      </div>
    </div>
  );
}

/** The site's own bottom margin. It saves on release, like the slider always did, not with Save. */
function FavoriteMargin({ site }: { site: SiteSettings }) {
  const setSiteBottomMargin = useApp((s) => s.setSiteBottomMargin);
  const sharedMargin = useApp((s) => s.state?.bottomMargin ?? 0);
  const t = useT();

  return (
    <div className="flex flex-col gap-2">
      <div className="text-sm font-medium">{t("favorites.bottomMargin")}</div>
      <p className="text-sm leading-snug text-paper/55">
        {site.bottomMargin === null ? t("recipes.sharedMargin") : t("recipes.ownMargin")}
      </p>
      <MarginSlider
        label={t("recipes.siteMarginLabel", { name: site.name })}
        value={site.bottomMargin ?? sharedMargin}
        onCommit={(pixels) => void setSiteBottomMargin(site.recipeId, pixels)}
      />
      {site.bottomMargin !== null && (
        <button
          type="button"
          onClick={() => void setSiteBottomMargin(site.recipeId, null)}
          className={`self-start ${quietButton}`}
        >
          {t("recipes.useSharedMargin")}
        </button>
      )}
    </div>
  );
}

/**
 * The rows that open this favorite's own dark mode and video controls pages, each saying whether
 * the site follows general or sets some of its own. Video controls are not offered in incognito.
 */
function SitePages({
  initial,
  video,
  favoriteId,
}: {
  initial: FavoriteInput;
  video?: boolean;
  favoriteId?: string;
}) {
  const site = siteOf(initial.url);
  const darkEntry = useApp((s) => (site ? s.state?.darkSites[site] : undefined));
  const videoEntry = useApp((s) => (site ? s.state?.videoSites[site] : undefined));
  const openSiteSheet = useApp((s) => s.openSiteSheet);
  const t = useT();
  if (!site) return null;

  const note = (entry: object | undefined, on: boolean | undefined): string => {
    const count = overrideCount(entry);
    if (count === 0) return t("site.followsGeneral");
    const status = on === undefined ? [] : [t(on ? "favorites.darkOn" : "favorites.darkOff")];
    return [...status, t("site.overrideCount", { count })].join(" · ");
  };

  return (
    <Group>
      <NavRow
        title={t("settings.darkMode")}
        note={note(darkEntry, darkEntry?.mode === undefined ? undefined : darkEntry.mode === "on")}
        onClick={() => openSiteSheet("site-dark-mode", site, initial.name, favoriteId)}
      />
      {video && (
        <NavRow
          title={t("settings.videoControls")}
          note={note(videoEntry, videoEntry?.panel)}
          onClick={() => openSiteSheet("site-video", site, initial.name, favoriteId)}
        />
      )}
    </Group>
  );
}

/** Whether the site's audio and video keep playing once its page is hidden or the app is left. It saves at once, not with Save. */
function BackgroundMedia({ url }: { url: string }) {
  const site = siteOf(url);
  const enabled = useApp((s) =>
    site ? (s.state?.backgroundMediaSites.includes(site) ?? false) : false,
  );
  const setSiteBackgroundMedia = useApp((s) => s.setSiteBackgroundMedia);
  const t = useT();
  if (!site) return null;
  return (
    <div className="-mx-4">
      <Switch
        label={t("favorites.backgroundMedia")}
        description={t("favorites.backgroundMediaNote")}
        checked={enabled}
        onChange={(next) => void setSiteBackgroundMedia(site, next)}
      />
    </div>
  );
}

/** Whether the site's videos may float in a picture-in-picture window. It saves at once, not with Save. */
function PictureInPicture({ url }: { url: string }) {
  const site = siteOf(url);
  const enabled = useApp((s) =>
    site ? (s.state?.pictureInPictureSites.includes(site) ?? false) : false,
  );
  const setSitePictureInPicture = useApp((s) => s.setSitePictureInPicture);
  const t = useT();
  if (!site) return null;
  return (
    <div className="-mx-4">
      <Switch
        label={t("favorites.pictureInPicture")}
        description={t("favorites.pictureInPictureNote")}
        checked={enabled}
        onChange={(next) => void setSitePictureInPicture(site, next)}
      />
    </div>
  );
}
