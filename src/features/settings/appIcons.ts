import { invoke } from "@tauri-apps/api/core";
import catalog from "../../../assets/app-icons.json";

/** One of the Pro icons. The names are the icons' own and are not translated. */
export interface AppIconChoice {
  id: string;
  name: string;
  preview: string;
}

/** What the system shows now. `current` is null for the icon the app ships with. */
export interface AppIconView {
  supported: boolean;
  current: string | null;
}

const previews = import.meta.glob<string>("../../assets/app-icons/*.png", {
  eager: true,
  import: "default",
});

const previewOf = (id: string): string => previews[`../../assets/app-icons/${id}.png`] ?? "";

/** The icon the app ships with, shown first. */
export const DEFAULT_APP_ICON_PREVIEW = previewOf("default");

/** The Pro icons, in the order of `assets/app-icons.json`, which `scripts/app-icons.mjs` renders. */
export const APP_ICONS: readonly AppIconChoice[] = catalog.map(({ id, name }) => ({
  id,
  name,
  preview: previewOf(id),
}));

/** The commands behind the picker. Rust refuses a Pro icon unless the user has Pro. */
export const appIcon = {
  get: () => invoke<AppIconView>("get_app_icon"),
  set: (name: string | null) => invoke<AppIconView>("set_app_icon", { name }),
};
