import type {
  Favorite,
  FocusMode,
  OptionValue,
  PendingShortcut,
  ShortcutItem,
  SiteSettings,
} from "../../shared/ipc";
import { favoriteStartUrl } from "../../shared/favorites";
import { externalWebUrl } from "../../shared/url";
import { applyFocusMode, previewFocusMode } from "../settings/focusModeUtils";

const MAX_NAME_LENGTH = 80;

/** What the system may list: a short name and the id, never an address, icon or folder. */
export function shortcutItems(entries: readonly { id: string; name: string }[]): ShortcutItem[] {
  return entries
    .map((entry) => ({ id: entry.id, name: entry.name.trim().slice(0, MAX_NAME_LENGTH) }))
    .filter((entry) => entry.name.length > 0);
}

export const MAX_PIN_ICON_BYTES = 256 * 1024;

/** A single pinned shortcut; optional favicon data is already cached by the app. */
export interface PinFavoriteDescriptor {
  id: string;
  label: string;
  url: string;
  deepLink: string;
  icon: string | null;
  fallback: string;
}

/** Builds a bounded, web-only descriptor. A missing or oversized icon uses a monogram natively. */
export function pinFavoriteDescriptor(favorite: Favorite): PinFavoriteDescriptor | null {
  if (!/^[A-Za-z0-9._~-]{1,128}$/.test(favorite.id)) return null;
  const label = favorite.name.trim().slice(0, MAX_NAME_LENGTH);
  const url = externalWebUrl(favoriteStartUrl(favorite));
  if (!label || !url) return null;
  const iconMatch = favorite.icon?.match(/^data:image\/png;base64,([A-Za-z0-9+/]+={0,2})$/);
  const icon =
    iconMatch && iconMatch[1].length <= Math.ceil(MAX_PIN_ICON_BYTES / 3) * 4 ? iconMatch[0] : null;
  return {
    id: favorite.id,
    label,
    url,
    deepLink: `openmedia://favorite/${favorite.id}`,
    icon,
    fallback: Array.from(label)[0] ?? "·",
  };
}

export interface ShortcutActions {
  favorites: () => readonly Favorite[];
  openFavorite: (favorite: Favorite) => void;
  /** The normal (not incognito) sites with their current option values. */
  sites: () => Promise<SiteSettings[]>;
  focusModes: () => Promise<FocusMode[]>;
  /** Writes one option through the same command the settings screen uses, so the lock still applies. */
  writeOption: (recipeId: string, optionId: string, value: OptionValue) => Promise<unknown>;
  reloadSites: () => Promise<void>;
}

/** How many of a focus mode's changes were made, and how many the settings lock or the sites refused. */
export interface ShortcutOutcome {
  applied: number;
  skipped: number;
}

/**
 * Does what a system shortcut asked for. A favorite is only opened. A focus mode is applied through
 * the same write the settings screen makes, so a change that would loosen a locked limit is refused
 * and reported, never forced.
 */
export async function runShortcut(
  pending: PendingShortcut,
  actions: ShortcutActions,
): Promise<ShortcutOutcome | null> {
  if (pending.kind === "favorite") {
    const favorite = actions.favorites().find((entry) => entry.id === pending.id);
    if (!favorite) return null;
    actions.openFavorite(favorite);
    return { applied: 0, skipped: 0 };
  }
  const mode = (await actions.focusModes()).find((entry) => entry.id === pending.id);
  if (!mode) return null;
  const plan = previewFocusMode(mode, await actions.sites());
  const outcome = await applyFocusMode(plan, actions.writeOption);
  await actions.reloadSites();
  return { applied: outcome.applied, skipped: plan.unavailable.length + outcome.refused.length };
}
