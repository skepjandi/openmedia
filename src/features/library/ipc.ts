import { invoke } from "@tauri-apps/api/core";

export interface RulePreview {
  /** The rule's id in its recipe; the rule editor addresses a rule by it. */
  id: string;
  label: string;
  kind:
    | "hide"
    | "css"
    | "script"
    | "redirect"
    | "prune"
    | "sponsorBlock"
    | "dislikeCount"
    | "dark"
    | "blockList"
    | "scrollStop";
  selector: string;
  declarations: Record<string, string>;
  /** The script text of a `script` rule, shown in full; absent for other rules. */
  code?: string | null;
}

/** A hand-written rule: one selector and the declarations it sets. */
export interface RuleDraft {
  label: string;
  selector: string;
  declarations: { property: string; value: string }[];
}

export interface OptionPreview {
  label: string;
  description: string;
  /** The labels of a choice option's states, in order; empty for an on/off switch. */
  choices: string[];
  onByDefault: boolean;
}

/** One page of a hub, as the library shows it before it is added. */
export interface HubPreviewTab {
  label: string;
  url: string;
  /** The page's own host, so the user sees which site each page belongs to. */
  host: string;
}

/** What a recipe would add, as Rust validated it: the review screen shows exactly this. */
export interface RecipePreview {
  id: string;
  name: string;
  version: string;
  author: string | null;
  notes: string | null;
  sites: string[];
  options: OptionPreview[];
  rules: RulePreview[];
  /** Whether any rule runs code on the pages. */
  runsCode: boolean;
  /** The version already installed under this id, which adding would replace. */
  replaces: string | null;
  /** The pages a hub recipe opens; absent or empty for an ordinary recipe. */
  tabs?: HubPreviewTab[];
}

/** The subject categories a bundled recipe can carry (`recipes/categories.json`). */
export type CategoryTag =
  | "ai"
  | "archive"
  | "education"
  | "games"
  | "music"
  | "news"
  | "podcasts"
  | "productivity"
  | "radio"
  | "reference"
  | "search"
  | "shopping"
  | "social"
  | "tech"
  | "travel"
  | "video";

/**
 * Platform and origin tags are joined by subject categories and the optional hub listing tag. The
 * status tags (`notAdded`, `added`, `updatable`) and the discover tags (`popular`, `topRated`,
 * `new`) are never sent as tags by Rust: the shell derives them from what is installed, from the
 * ranks (`feedback/ranking.ts`) and from `isNew`.
 */
export type LibraryTag =
  | "official"
  | "community"
  | "mobile"
  | "desktop"
  | "hub"
  | "notAdded"
  | "added"
  | "updatable"
  | "popular"
  | "topRated"
  | "new"
  | CategoryTag;

/** One bundled recipe, as the library lists it. */
export interface LibraryItem {
  id: string;
  name: string;
  version: string;
  author: string;
  summary: string;
  hosts: string[];
  /** Platform tags, subject categories, one origin tag, and `hub` for hub recipes. Unknown tags are ignored by the shell. */
  tags: string[];
  homepage: string | null;
  /** Place in the maintainers' popular list, 0 for the first; null when it is not on the list. */
  popularRank: number | null;
  /** True for the recipes the latest release added. */
  isNew: boolean;
  installedVersion: string | null;
  updateAvailable: boolean;
}

/** An official recipe offered during onboarding. */
export interface OnboardingOption {
  recipeId: string;
  name: string;
  summary: string;
  homepage: string;
  tags: string[];
  /** Place in the maintainers' popular list, 0 for the first; null when it is not on the list. */
  popularRank: number | null;
  /** True for the recipes the latest release added. */
  isNew: boolean;
}

export interface OnboardingOptions {
  options: OnboardingOption[];
  /** Recipes a free profile may have installed at once. */
  freeRecipeLimit: number;
}

export interface OnboardingResult {
  installed: string[];
  /** Picks that became favorites but whose recipe needs Pro. */
  needsPro: string[];
  failed: string[];
}

export interface LibraryListing {
  items: LibraryItem[];
}

export type ShareState = "waiting" | "working" | "done" | "failed";

export type ShareErrorCode =
  "tooNew" | "limit" | "invalid" | "offline" | "busy" | "failed" | "cancelled";

/** Where a share stands. `errorCode` is set only when failed; `error` is Rust's own sentence. */
export interface ShareStatus {
  state: ShareState;
  prUrl: string | null;
  login: string | null;
  error: string | null;
  errorCode: ShareErrorCode | null;
}

async function command(name: string, args?: Record<string, unknown>): Promise<void> {
  await invoke(name, args);
}

/** The recipes compiled into the app. Everything here is local; nothing is fetched. */
export const recipeLibrary = {
  list: () => invoke<LibraryListing>("library_list"),
  preview: (recipeId: string) => invoke<RecipePreview>("library_preview", { recipeId }),
  /** An installed recipe, whatever its origin, as Rust would validate it. */
  installedPreview: (recipeId: string) => invoke<RecipePreview>("recipe_preview", { recipeId }),
  install: (recipeId: string) => command("library_install", { recipeId }),
  uninstall: (recipeId: string) => command("library_uninstall", { recipeId }),
};

/** Writing a rule by hand: the user's own recipe, never an installed one. Rejects with a code the i18n errors map. */
export const ruleEditor = {
  /** Adds the rule to the user's recipe for this site, creating that recipe if needed; resolves with its id. */
  add: (siteUrl: string, draft: RuleDraft) => invoke<string>("rule_editor_add", { siteUrl, draft }),
  /** Replaces the rule in place, keeping its position and the rest of the recipe. */
  update: (recipeId: string, ruleId: string, draft: RuleDraft) =>
    invoke<string>("rule_editor_update", { recipeId, ruleId, draft }),
};

export const onboarding = {
  /** The official recipes for this platform that the guide offers, and the free plan's limit. */
  options: () => invoke<OnboardingOptions>("onboarding_options"),
  /** Favorites the chosen sites and installs their recipes; the caller then finishes the guide. */
  apply: (recipeIds: string[]) => invoke<OnboardingResult>("onboarding_apply", { recipeIds }),
};

/** Sharing one of the user's recipes with the OpenMedia team. */
export const share = {
  /** True when this build knows the Worker's address. */
  available: () => invoke<boolean>("share_status_available"),
  /** Rejects with a plain sentence when the device-side policy check refuses the recipe. */
  start: (recipeId: string, summary: string) =>
    invoke<{ id: string }>("share_start", { recipeId, summary }),
  cancel: (id: string) => command("share_cancel", { id }),
  status: (id: string) => invoke<ShareStatus>("share_status", { id }),
  open: (id: string) => command("share_open", { id }),
  /** The GitHub login this device shares as after a first sign-in, or null. Never a token. */
  account: () => invoke<string | null>("share_account"),
  /** Forgets the GitHub account here and at the Worker; the next share signs in again. */
  signOut: () => command("share_sign_out"),
};
