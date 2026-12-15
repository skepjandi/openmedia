import { useEffect, useState } from "react";
import { useT } from "../../i18n/useT";
import type { SiteSettings } from "../../shared/ipc";
import { useApp } from "../../app/store";
import { Group, GroupLabel } from "./ui";

export function LocalMuteWords({ site }: { site: SiteSettings }) {
  const t = useT();
  const saveMuteWords = useApp((store) => store.setLocalMuteWords);
  const [drafts, setDrafts] = useState<Record<string, string>>({});
  const [saving, setSaving] = useState<string | null>(null);
  const [saved, setSaved] = useState<string | null>(null);

  useEffect(() => {
    setDrafts(
      Object.fromEntries(site.muteTargets.map((target) => [target.id, target.words.join("\n")])),
    );
  }, [site.muteTargets]);

  if (site.muteTargets.length === 0) return null;

  const save = async (target: SiteSettings["muteTargets"][number], enabled: boolean) => {
    const words = (drafts[target.id] ?? target.words.join("\n"))
      .split(/\r?\n/)
      .map((word) => word.trim())
      .filter(Boolean);
    setSaving(target.id);
    setSaved(null);
    if (await saveMuteWords(site.recipeId, target.id, enabled && words.length > 0, words)) {
      setSaved(target.id);
    }
    setSaving(null);
  };

  return (
    <section className="flex flex-col gap-2">
      <GroupLabel>{t("recipes.muteWordsTitle")}</GroupLabel>
      <p className="px-1 text-[13px] leading-snug text-paper/55">{t("recipes.muteWordsNote")}</p>
      <div className="flex flex-col gap-3">
        {site.muteTargets.map((target) => (
          <Group key={target.id}>
            <div className="flex items-center justify-between gap-3 px-4 py-3">
              <span className="min-w-0 flex-1 truncate text-sm">{target.label}</span>
              <label className="flex shrink-0 items-center gap-2 text-sm text-paper/70">
                <input
                  type="checkbox"
                  checked={target.enabled}
                  disabled={saving === target.id}
                  onChange={(event) => void save(target, event.currentTarget.checked)}
                  className="accent-accent"
                />
                {t("recipes.muteWordsEnable")}
              </label>
            </div>
            <div className="border-t border-hair px-4 py-3">
              <textarea
                aria-label={t("recipes.muteWordsPlaceholder")}
                value={drafts[target.id] ?? target.words.join("\n")}
                onChange={(event) => {
                  setDrafts((current) => ({ ...current, [target.id]: event.currentTarget.value }));
                  setSaved(null);
                }}
                rows={3}
                maxLength={32 * 80 + 31}
                placeholder={t("recipes.muteWordsPlaceholder")}
                className="w-full resize-y rounded-lg border border-hair bg-paper/[0.04] px-3 py-2 text-sm text-paper outline-none focus:border-accent"
              />
              <div className="mt-2 flex items-center justify-between gap-3">
                {saved === target.id ? (
                  <span role="status" className="text-xs text-paper/55">
                    {t("recipes.muteWordsSaved")}
                  </span>
                ) : (
                  <span />
                )}
                <button
                  type="button"
                  disabled={saving === target.id}
                  onClick={() => void save(target, target.enabled)}
                  className="rounded-lg bg-accent/15 px-3 py-1.5 text-sm font-medium text-accent disabled:opacity-50"
                >
                  {t("common.save")}
                </button>
              </div>
            </div>
          </Group>
        ))}
      </div>
    </section>
  );
}
