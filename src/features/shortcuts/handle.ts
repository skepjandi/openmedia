import {
  library,
  shortcuts,
  siteView,
  type Favorite,
  type PendingShortcut,
} from "../../shared/ipc";
import { createTranslator } from "../../i18n/translate";
import { selectLocale, useApp } from "../../app/store";
import { isIos } from "../../shared/platform";
import { startPickup } from "./pickup";
import type { ShortcutRoute } from "./route";
import { runShortcut, shortcutItems } from "./shortcuts";

const normalFavorites = (): readonly Favorite[] => useApp.getState().state?.favorites ?? [];

/** Does what a system shortcut asked. A focus mode that the lock only partly allows says so. */
async function perform(pending: PendingShortcut): Promise<void> {
  const outcome = await runShortcut(pending, {
    favorites: normalFavorites,
    openFavorite: (favorite) => useApp.getState().openFavorite(favorite),
    sites: () => library.getSites(false),
    focusModes: () => library.getFocusModes(),
    writeOption: (recipeId, optionId, value) =>
      library.setSiteOption(recipeId, optionId, value, false),
    reloadSites: () => useApp.getState().loadSites(),
  }).catch(() => null);
  if (outcome && outcome.skipped > 0) {
    const t = createTranslator(selectLocale(useApp.getState()));
    useApp.setState({
      error: t("focusModes.applied", { applied: outcome.applied, skipped: outcome.skipped }),
    });
  }
}

/** The link an Android launcher shortcut opens. */
export async function handleShortcutRoute(route: ShortcutRoute): Promise<void> {
  await perform({ kind: "favorite", id: route.id });
}

/** Hands the phone's shortcut list the saved favorites and focus modes. Never the incognito ones. */
export async function syncShortcuts(): Promise<void> {
  try {
    const modes = await library.getFocusModes();
    await shortcuts.publish(shortcutItems(normalFavorites()), shortcutItems(modes));
  } catch {
    // The shortcut list is a convenience; a failed hand-over leaves the previous list in place.
  }
}

/** Publishes now and again whenever the saved favorites change. */
function startShortcutSync(): () => void {
  void syncShortcuts();
  return useApp.subscribe((state, previous) => {
    if (state.state?.favorites !== previous.state?.favorites) void syncShortcuts();
  });
}

/**
 * Keeps the phone's shortcut list current and, on iOS, picks up what its Siri and Shortcuts intents
 * ask for. Returns the function that stops both.
 */
export function startShortcuts(): () => void {
  const stopSync = startShortcutSync();
  const stopPickup = isIos()
    ? startPickup({
        take: shortcuts.takePending,
        perform,
        visible: () => document.visibilityState === "visible",
        onVisibilityChange: (listener) => {
          document.addEventListener("visibilitychange", listener);
          return () => document.removeEventListener("visibilitychange", listener);
        },
        onNote: (listener) => {
          let stop: (() => void) | undefined;
          let stopped = false;
          void siteView
            .onShortcutNote(listener)
            .then((unlisten) => {
              if (stopped) unlisten();
              else stop = unlisten;
            })
            .catch(() => undefined);
          return () => {
            stopped = true;
            stop?.();
          };
        },
      })
    : () => undefined;
  return () => {
    stopSync();
    stopPickup();
  };
}
