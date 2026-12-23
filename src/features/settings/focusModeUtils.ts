import type { FocusMode, FocusModeOptions, OptionValue, SiteSettings } from "../../shared/ipc";

export interface FocusModeChange {
  recipeId: string;
  optionId: string;
  label: string;
  value: OptionValue;
  current: OptionValue;
}

export interface UnavailableFocusOption {
  recipeId: string;
  optionId: string;
}

export interface FocusModePreview {
  changes: FocusModeChange[];
  unavailable: UnavailableFocusOption[];
}

export interface ApplyFocusModeResult {
  applied: number;
  refused: FocusModeChange[];
}

export function snapshotFocusOptions(sites: SiteSettings[]): FocusModeOptions {
  return Object.fromEntries(
    sites
      .filter((site) => site.options.length > 0)
      .map((site) => [
        site.recipeId,
        Object.fromEntries(site.options.map((option) => [option.id, option.value])),
      ]),
  );
}

export function defaultFocusOptions(sites: SiteSettings[]): FocusModeOptions {
  return Object.fromEntries(
    sites
      .filter((site) => site.options.length > 0)
      .map((site) => [
        site.recipeId,
        Object.fromEntries(site.options.map((option) => [option.id, option.default])),
      ]),
  );
}

export function previewFocusMode(mode: FocusMode, sites: SiteSettings[]): FocusModePreview {
  const changes: FocusModeChange[] = [];
  const unavailable: UnavailableFocusOption[] = [];
  const byRecipe = new Map(sites.map((site) => [site.recipeId, site]));

  for (const [recipeId, values] of Object.entries(mode.options)) {
    for (const [optionId, value] of Object.entries(values)) {
      const option = byRecipe.get(recipeId)?.options.find((entry) => entry.id === optionId);
      const accepted =
        option &&
        (option.choices.length > 0
          ? typeof value === "string" && option.choices.some((choice) => choice.id === value)
          : typeof value === "boolean");
      if (!option || !accepted) {
        unavailable.push({ recipeId, optionId });
      } else if (option.value !== value) {
        changes.push({ recipeId, optionId, label: option.label, current: option.value, value });
      }
    }
  }
  return { changes, unavailable };
}

/** What a saved mode sets, without the options its recipes no longer offer: saving refuses those. */
export function usableFocusOptions(mode: FocusMode, sites: SiteSettings[]): FocusModeOptions {
  const gone = previewFocusMode(mode, sites).unavailable;
  return Object.fromEntries(
    Object.entries(mode.options)
      .map(([recipeId, values]) => [
        recipeId,
        Object.fromEntries(
          Object.entries(values).filter(
            ([optionId]) =>
              !gone.some((entry) => entry.recipeId === recipeId && entry.optionId === optionId),
          ),
        ),
      ])
      .filter(([, values]) => Object.keys(values).length > 0),
  );
}

export async function applyFocusMode(
  preview: FocusModePreview,
  write: (recipeId: string, optionId: string, value: OptionValue) => Promise<unknown>,
): Promise<ApplyFocusModeResult> {
  let applied = 0;
  const refused: FocusModeChange[] = [];
  for (const change of preview.changes) {
    try {
      await write(change.recipeId, change.optionId, change.value);
      applied += 1;
    } catch {
      refused.push(change);
    }
  }
  return { applied, refused };
}
