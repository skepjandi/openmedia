import { useState } from "react";
import { useT } from "../../i18n/useT";
import { describeError } from "../../i18n/errors";
import type { SiteSettings } from "../../shared/ipc";
import { recipeLibrary, type RecipePreview, type RulePreview } from "../library/ipc";
import { RecipeReview } from "../library/RecipeReview";
import { RuleHealth } from "./RuleHealth";
import { RuleEditor, type RuleEditorTarget } from "./RuleEditor";
import { quietButton } from "./ui";

/** Who made a recipe, and the recipe itself: every rule it applies, loaded when asked for. */
export function RecipeDetails({ site }: { site: SiteSettings }) {
  const t = useT();
  const [loaded, setLoaded] = useState<{ version: string; preview: RecipePreview } | null>(null);
  const preview = loaded?.version === site.recipeVersion ? loaded.preview : null;
  const [open, setOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [editor, setEditor] = useState<RuleEditorTarget | null>(null);
  const homepage = site.homepage;
  // Only a recipe the user's own assistant made is edited in place; installed ones are never changed.
  const editable = site.recipeId.startsWith("custom.");

  const toggle = async () => {
    if (open) return setOpen(false);
    setOpen(true);
    if (preview) return;
    try {
      const preview = await recipeLibrary.installedPreview(site.recipeId);
      setLoaded({ version: site.recipeVersion, preview });
      setError(null);
    } catch (failure) {
      setError(describeError(failure, t));
    }
  };

  const finishEditor = (saved: boolean) => {
    setEditor(null);
    // The saved recipe has a new version, so the review reloads the next time it is opened.
    if (saved) setOpen(false);
  };

  const editRule = (rule: RulePreview) =>
    setEditor({ kind: "edit", recipeId: site.recipeId, rule });

  return (
    <div className="flex flex-col gap-3">
      {site.author && (
        <p className="px-1 text-sm text-paper/55">{t("library.by", { author: site.author })}</p>
      )}
      <div className="flex flex-wrap gap-3">
        <button
          type="button"
          aria-expanded={open}
          onClick={() => void toggle()}
          className="self-start px-1 text-sm font-medium text-accent"
        >
          {t("library.review.rules")}
        </button>
        {homepage && (
          <button
            type="button"
            onClick={() => setEditor({ kind: "new", siteUrl: homepage })}
            className={quietButton}
          >
            {t("rules.editor.write")}
          </button>
        )}
      </div>
      <RuleHealth
        site={site}
        onInspect={() => {
          if (!open) void toggle();
        }}
      />
      {open && error && <p className="px-1 text-sm text-paper/70">{error}</p>}
      {open && preview && (
        <RecipeReview preview={preview} onEdit={editable ? editRule : undefined} />
      )}
      {editor && (
        <RuleEditor
          key={editor.kind === "edit" ? editor.rule.id : "new"}
          target={editor}
          onDone={finishEditor}
        />
      )}
    </div>
  );
}
