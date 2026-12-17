import { useState } from "react";
import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import type { BlockListSettings, SiteSettings } from "../../shared/ipc";
import { blockedWithout, listsWithBlockedAccounts } from "./blockLists";
import { Group, GroupLabel } from "./ui";

export function LocalBlockLists({ site }: { site: SiteSettings }) {
  const t = useT();
  const setLocalBlockList = useApp((store) => store.setLocalBlockList);
  const [savingListId, setSavingListId] = useState<string | null>(null);
  const lists = listsWithBlockedAccounts(site.blockLists);

  if (lists.length === 0) return null;

  const unblock = async (list: BlockListSettings, key: string) => {
    setSavingListId(list.id);
    await setLocalBlockList(site.recipeId, list.id, blockedWithout(list, key), list.allowed);
    setSavingListId(null);
  };

  return (
    <section className="flex flex-col gap-2">
      <GroupLabel>{t("recipes.blockListsTitle")}</GroupLabel>
      <p className="px-1 text-[13px] leading-snug text-paper/55">{t("recipes.blockListsNote")}</p>
      {lists.map((list) => (
        <Group key={list.id}>
          {list.blocked.map((account) => (
            <div
              key={account.key}
              className="flex items-center justify-between gap-3 border-t border-hair px-4 py-2.5 first:border-t-0"
            >
              <span className="min-w-0 flex-1 truncate text-sm">{account.label}</span>
              <button
                type="button"
                aria-label={t("recipes.blockListUnblockName", { name: account.label })}
                disabled={savingListId === list.id}
                onClick={() => void unblock(list, account.key)}
                className="shrink-0 rounded-lg bg-accent/15 px-3 py-1.5 text-sm font-medium text-accent disabled:opacity-50"
              >
                {t("recipes.blockListUnblock")}
              </button>
            </div>
          ))}
        </Group>
      ))}
    </section>
  );
}
