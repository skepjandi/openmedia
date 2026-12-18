import { create } from "zustand";
import { profileKey } from "../../shared/profileStorage";
import { PROFILES, type Profile } from "./presets";
import type { Overrides } from "./keymap";
import type { DesktopTabLayout } from "../desktop/tabLayout";

/** Keys are a profile's own: they are saved under this, with the profile's id (`profileStorage`). */
export const KEYBINDINGS_STORAGE = "om.keybindings";

interface Saved {
  enabled: boolean;
  profile: Profile;
  overrides: Overrides;
  /** The floating button, on desktop. A person who works by keys alone may hide it. */
  showFab: boolean;
  tabLayout: DesktopTabLayout;
  compactFab: boolean;
}

const DEFAULTS: Saved = {
  enabled: true,
  profile: "standard",
  overrides: {},
  showFab: true,
  tabLayout: "off",
  compactFab: false,
};

function isProfile(value: unknown): value is Profile {
  return PROFILES.some((profile) => profile === value);
}

function readOverrides(value: unknown): Overrides {
  if (!value || typeof value !== "object") return {};
  const entries = Object.entries(value).flatMap(([id, sequences]) =>
    Array.isArray(sequences) && sequences.every((s) => typeof s === "string")
      ? [[id, sequences as string[]] as const]
      : [],
  );
  return Object.fromEntries(entries);
}

export function loadSaved(): Saved {
  try {
    const value: unknown = JSON.parse(
      localStorage.getItem(profileKey(KEYBINDINGS_STORAGE)) ?? "null",
    );
    if (value && typeof value === "object") {
      const saved = value as Record<string, unknown>;
      return {
        enabled: saved.enabled !== false,
        profile: isProfile(saved.profile) ? saved.profile : DEFAULTS.profile,
        overrides: readOverrides(saved.overrides),
        showFab: saved.showFab !== false,
        tabLayout:
          saved.tabLayout === "top" || saved.tabLayout === "side"
            ? saved.tabLayout
            : DEFAULTS.tabLayout,
        compactFab: saved.compactFab === true,
      };
    }
  } catch {
    // unreadable saved keys fall back to the defaults
  }
  return DEFAULTS;
}

interface KeybindingsStore extends Saved {
  setEnabled: (enabled: boolean) => void;
  setProfile: (profile: Profile) => void;
  setShowFab: (show: boolean) => void;
  setTabLayout: (layout: DesktopTabLayout) => void;
  setCompactFab: (compact: boolean) => void;
  setBinding: (id: string, sequences: readonly string[]) => void;
  /** Gives the action back the keys its profile gives it. */
  resetBinding: (id: string) => void;
  resetAll: () => void;
  /** A shortcut is being recorded: no key may run an action meanwhile. Never saved. */
  capturing: boolean;
  setCapturing: (capturing: boolean) => void;
  /** Reads the keys of the profile now in use. */
  reload: () => void;
}

export const useKeybindings = create<KeybindingsStore>((set, get) => {
  const save = (changes: Partial<Saved>) => {
    set(changes);
    const { enabled, profile, overrides, showFab, tabLayout, compactFab } = get();
    try {
      localStorage.setItem(
        profileKey(KEYBINDINGS_STORAGE),
        JSON.stringify({ enabled, profile, overrides, showFab, tabLayout, compactFab }),
      );
    } catch {
      // the choice still holds for this session
    }
  };
  return {
    ...loadSaved(),
    reload: () => set(loadSaved()),
    capturing: false,
    setCapturing: (capturing) => set({ capturing }),
    setEnabled: (enabled) => save(enabled ? { enabled } : { enabled, showFab: true }),
    setProfile: (profile) => save({ profile }),
    setShowFab: (showFab) => save({ showFab }),
    setBinding: (id, sequences) => save({ overrides: { ...get().overrides, [id]: sequences } }),
    setTabLayout: (tabLayout) => save({ tabLayout }),
    setCompactFab: (compactFab) => save({ compactFab }),
    resetBinding: (id) => {
      const rest = Object.entries(get().overrides).filter(([key]) => key !== id);
      save({ overrides: Object.fromEntries(rest) });
    },
    resetAll: () => save({ overrides: {} }),
  };
});

/**
 * Whether the floating button is left off the screen. Without keys there would be no way to reach
 * anything, so it only stays hidden while keyboard shortcuts are on.
 */
export const selectFabHidden = (state: Pick<Saved, "enabled" | "showFab">): boolean =>
  state.enabled && !state.showFab;

/** The actions that bring the floating button back or lead to where it can be switched on. */
const WAYS_BACK: readonly string[] = ["app.fab", "app.palette", "nav.settings"];

/** Whether some key still leads back, so hiding the button cannot strand the person. */
export const hasWayBack = (bindings: ReadonlyMap<string, readonly string[]>): boolean =>
  WAYS_BACK.some((id) => (bindings.get(id)?.length ?? 0) > 0);
