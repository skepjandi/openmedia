import { useState, type ReactNode } from "react";
import { useApp } from "../../app/store";
import { describeError } from "../../i18n/errors";
import { useT } from "../../i18n/useT";
import type { SiteSettings } from "../../shared/ipc";
import { confirmDelete } from "../confirm/confirmAction";
import { recipeLibrary } from "./ipc";

/** Shown on a recipe installed from the library: says so, and removes it. */
export function ImportedNotice({
  site,
  incognito = false,
}: {
  site: SiteSettings;
  incognito?: boolean;
}): ReactNode {
  const loadSites = useApp((s) => s.loadSites);
  const loadIncognitoSites = useApp((s) => s.loadIncognitoSites);
  const t = useT();
  const [error, setError] = useState<string | null>(null);

  if (site.origin !== "imported") return null;

  const remove = async () => {
    if (!(await confirmDelete(site.name, t("common.remove"), t))) return;
    try {
      await recipeLibrary.uninstall(site.recipeId);
      await loadSites();
      if (incognito) await loadIncognitoSites();
    } catch (failure) {
      setError(describeError(failure, t));
    }
  };

  return (
    <div className="flex flex-col gap-2 rounded-2xl border border-hair px-4 py-3">
      <p className="text-sm leading-snug text-paper/55">{t("recipes.imported")}</p>
      {error && <p className="text-sm text-paper/70">{error}</p>}
      <button
        type="button"
        onClick={() => void remove()}
        className="self-start text-sm font-medium text-accent"
      >
        {t("common.remove")}
      </button>
    </div>
  );
}
