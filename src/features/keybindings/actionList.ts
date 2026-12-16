import type { Favorite, Folder } from "../../shared/ipc";
import { folderKey } from "../../shared/favorites";
import type { MessageKey } from "../../i18n/messages";
import type { Translate, TranslateParams } from "../../i18n/translate";

/** What a shortcut can do. Every entry can be bound to any keys; `runActions.ts` carries each one out. */

export type ActionGroup =
  "navigate" | "tabs" | "windows" | "page" | "view" | "tools" | "app" | "favorites";

export const GROUP_TITLES: Readonly<Record<ActionGroup, MessageKey>> = {
  navigate: "shortcuts.group.navigate",
  tabs: "fab.tabs",
  windows: "shortcuts.group.windows",
  page: "shortcuts.group.page",
  view: "shortcuts.group.view",
  tools: "glyph.wrench",
  app: "shortcuts.group.app",
  favorites: "shortcuts.group.favorites",
};

export const GROUP_ORDER: readonly ActionGroup[] = [
  "navigate",
  "tabs",
  "windows",
  "page",
  "view",
  "tools",
  "app",
  "favorites",
];

export interface ActionInfo {
  id: string;
  group: ActionGroup;
  labelKey: MessageKey;
  labelParams?: TranslateParams;
  /** A count before the key (`5j`) repeats it, and holding the key repeats it. */
  repeatable?: boolean;
}

const action = (
  group: ActionGroup,
  id: string,
  labelKey: MessageKey,
  repeatable = false,
  labelParams?: TranslateParams,
): ActionInfo => ({
  id,
  group,
  labelKey,
  labelParams,
  repeatable,
});

/** The name of an action in the current language. */
export const actionLabel = (t: Translate, info: ActionInfo): string =>
  t(info.labelKey, info.labelParams);

const TAB_NUMBERS = [1, 2, 3, 4, 5, 6, 7, 8] as const;

export const ACTIONS: readonly ActionInfo[] = [
  action("navigate", "nav.back", "common.back", true),
  action("navigate", "nav.forward", "commandBar.forward", true),
  action("navigate", "nav.reload", "shortcuts.nav.reload"),
  action("navigate", "nav.address", "shortcuts.nav.address"),
  action("navigate", "nav.newTab", "tabs.newTab"),
  action("navigate", "nav.history", "fab.history"),
  action("navigate", "nav.favorites", "usage.groupFavorites"),
  action("navigate", "nav.chats", "shortcuts.nav.chats"),
  action("navigate", "nav.downloads", "settings.downloads"),
  action("navigate", "nav.recipes", "recipes.title"),
  action("navigate", "nav.library", "library.title"),
  action("navigate", "nav.stats", "fab.usage"),
  action("navigate", "nav.settings", "fab.settings"),
  action("navigate", "nav.profiles", "fab.profiles"),
  action("navigate", "nav.keybindings", "settings.keybindings"),

  action("tabs", "tab.switcher", "shortcuts.tab.switcher"),
  action("tabs", "tab.next", "shortcuts.tab.next", true),
  action("tabs", "tab.prev", "shortcuts.tab.prev", true),
  action("tabs", "tab.close", "shortcuts.tab.close"),
  action("tabs", "tab.closeOthers", "shortcuts.tab.closeOthers"),
  ...TAB_NUMBERS.map((number) =>
    action("tabs", `tab.select${number}`, "shortcuts.tab.select", false, { number }),
  ),
  action("tabs", "tab.last", "shortcuts.tab.last"),

  action("page", "page.find", "find.placeholder"),
  action("page", "page.findNext", "find.next", true),
  action("page", "page.findPrev", "find.previous", true),
  action("page", "page.zoomIn", "shortcuts.page.zoomIn", true),
  action("page", "page.zoomOut", "shortcuts.page.zoomOut", true),
  action("page", "page.zoomReset", "shortcuts.page.zoomReset"),
  action("page", "page.copyUrl", "shortcuts.page.copyUrl"),
  action("page", "page.focus", "shortcuts.page.focus"),
  action("page", "page.focusShell", "shortcuts.page.focusShell"),
  action("page", "page.focusToggle", "shortcuts.page.focusToggle"),

  action("windows", "tile.addRight", "shortcuts.tile.addRight"),
  action("windows", "tile.addLeft", "shortcuts.tile.addLeft"),
  action("windows", "tile.addBelow", "shortcuts.tile.addBelow"),
  action("windows", "tile.addAbove", "shortcuts.tile.addAbove"),
  action("windows", "tile.focusLeft", "shortcuts.tile.focusLeft"),
  action("windows", "tile.focusRight", "shortcuts.tile.focusRight"),
  action("windows", "tile.focusUp", "shortcuts.tile.focusUp"),
  action("windows", "tile.focusDown", "shortcuts.tile.focusDown"),
  action("windows", "tile.focusNext", "shortcuts.tile.focusNext", true),
  action("windows", "tile.focusPrev", "shortcuts.tile.focusPrev", true),
  action("windows", "tile.moveLeft", "shortcuts.tile.moveLeft"),
  action("windows", "tile.moveRight", "shortcuts.tile.moveRight"),
  action("windows", "tile.moveUp", "shortcuts.tile.moveUp"),
  action("windows", "tile.moveDown", "shortcuts.tile.moveDown"),
  action("windows", "tile.grow", "shortcuts.tile.grow", true),
  action("windows", "tile.shrink", "shortcuts.tile.shrink", true),
  action("windows", "tile.equalize", "shortcuts.tile.equalize"),
  action("windows", "tile.flip", "shortcuts.tile.flip"),
  action("windows", "tile.arrangeRow", "shortcuts.tile.arrangeRow"),
  action("windows", "tile.arrangeColumn", "shortcuts.tile.arrangeColumn"),
  action("windows", "tile.arrangeGrid", "shortcuts.tile.arrangeGrid"),
  action("windows", "tile.close", "shortcuts.tile.close"),
  action("windows", "tile.only", "shortcuts.tile.only"),
  action("windows", "tile.saveFolder", "shortcuts.tile.saveFolder"),

  action("view", "view.down", "shortcuts.view.down", true),
  action("view", "view.up", "shortcuts.view.up", true),
  action("view", "view.left", "shortcuts.view.left", true),
  action("view", "view.right", "shortcuts.view.right", true),
  action("view", "view.halfDown", "shortcuts.view.halfDown", true),
  action("view", "view.halfUp", "shortcuts.view.halfUp", true),
  action("view", "view.pageDown", "shortcuts.view.pageDown", true),
  action("view", "view.pageUp", "shortcuts.view.pageUp", true),
  action("view", "view.top", "shortcuts.view.top"),
  action("view", "view.bottom", "shortcuts.view.bottom"),
  action("view", "view.activate", "shortcuts.view.activate"),
  action("view", "view.close", "shortcuts.view.close"),

  action("tools", "tool.colorPick", "shortcuts.tool.colorPick"),
  action("tools", "tool.techDetect", "shortcuts.tool.techDetect"),
  action("tools", "tool.videoControls", "shortcuts.tool.videoControls"),
  action("tools", "tool.adBlock", "shortcuts.tool.adBlock"),
  action("tools", "tool.blockPopups", "shortcuts.tool.blockPopups"),
  action("tools", "tool.theme", "shortcuts.tool.theme"),
  action("tools", "tool.incognito", "shortcuts.tool.incognito"),

  action("app", "app.palette", "shortcuts.app.palette"),
  action("app", "app.fab", "shortcuts.app.fab"),
];

export const ACTIONS_BY_ID: Readonly<Record<string, ActionInfo>> = Object.fromEntries(
  ACTIONS.map((info) => [info.id, info]),
);

export const FAVORITE_PREFIX = "fav.";
export const FOLDER_PREFIX = "folder.";

/** Whether an action id belongs to a favorite or folder rather than the fixed list. */
export const isLibraryAction = (id: string): boolean =>
  id.startsWith(FAVORITE_PREFIX) || id.startsWith(FOLDER_PREFIX);

export const favoriteActionId = (favorite: Pick<Favorite, "id">): string =>
  `${FAVORITE_PREFIX}${favorite.id}`;

/** A folder is told apart by its trimmed, lower-cased name, as everywhere else; encoded so no id holds `#` or spaces. */
export const folderActionId = (name: string): string =>
  `${FOLDER_PREFIX}${encodeURIComponent(folderKey(name) ?? name)}`;

/** The folder name an action id stands for, as the library knows it, or null when none matches. */
export function folderOfAction(
  id: string,
  favorites: readonly Favorite[],
  folders: readonly Folder[],
): string | null {
  if (!id.startsWith(FOLDER_PREFIX)) return null;
  return libraryFolders(favorites, folders).find((name) => folderActionId(name) === id) ?? null;
}

/** The folder names of the library: the saved folders and any a favorite is filed in. */
function libraryFolders(favorites: readonly Favorite[], folders: readonly Folder[]): string[] {
  const seen = new Map<string, string>();
  for (const name of [...folders.map((folder) => folder.name), ...favorites.map((f) => f.folder)]) {
    const key = folderKey(name);
    if (key !== null && name && !seen.has(key)) seen.set(key, name.trim());
  }
  return [...seen.values()];
}

/** One action per favorite and per folder of the library, each bindable like a fixed action. */
export function libraryActions(
  favorites: readonly Favorite[],
  folders: readonly Folder[],
): ActionInfo[] {
  return [
    ...favorites.map((favorite) =>
      action("favorites", favoriteActionId(favorite), "shortcuts.fav.open", false, {
        name: favorite.name,
      }),
    ),
    ...libraryFolders(favorites, folders).map((name) =>
      action("favorites", folderActionId(name), "shortcuts.folder.open", false, { name }),
    ),
  ];
}
