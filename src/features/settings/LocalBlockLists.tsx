import { useRef, useState } from "react";
import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import {
  library,
  type BlockedAccount,
  type BlockListSettings,
  type SiteSettings,
} from "../../shared/ipc";
import { allowedWithout, blockedWithout, MAX_BLOCK_LIST_FILE_BYTES } from "./blockLists";
import { Group, GroupLabel, quietButton } from "./ui";

export function LocalBlockLists({ site }: { site: SiteSettings }) {
  const t = useT();
  const setLocalBlockList = useApp((store) => store.setLocalBlockList);
  const importLocalBlockLists = useApp((store) => store.importLocalBlockLists);
  const fileInput = useRef<HTMLInputElement>(null);
  const [savingListId, setSavingListId] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState("");

  if (site.blockLists.length === 0) return null;

  const hasAccounts = site.blockLists.some(
    (list) => list.blocked.length > 0 || list.allowed.length > 0,
  );

  const saveList = async (
    list: BlockListSettings,
    blocked: BlockedAccount[],
    allowed: BlockedAccount[],
  ) => {
    setSavingListId(list.id);
    await setLocalBlockList(site.recipeId, list.id, blocked, allowed);
    setSavingListId(null);
  };

  async function exportLists() {
    setBusy(true);
    setNotice("");
    try {
      const text = await library.exportLocalBlockLists(site.recipeId);
      const url = URL.createObjectURL(new Blob([text], { type: "application/json" }));
      const link = document.createElement("a");
      link.href = url;
      link.download = `openmedia-blocks-${site.recipeId}-${new Date().toISOString().slice(0, 10)}.json`;
      link.click();
      URL.revokeObjectURL(url);
    } catch (error) {
      setNotice(String(error));
    } finally {
      setBusy(false);
    }
  }

  async function importFile(file: File | undefined) {
    if (!file) return;
    if (file.size > MAX_BLOCK_LIST_FILE_BYTES) {
      setNotice(t("recipes.blockListsFileTooLarge"));
      return;
    }
    setBusy(true);
    setNotice("");
    try {
      const imported = await importLocalBlockLists(site.recipeId, await file.text());
      if (imported) setNotice(t("recipes.blockListsImported"));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="flex flex-col gap-2">
      <GroupLabel>{t("recipes.blockListsTitle")}</GroupLabel>
      <p className="px-1 text-[13px] leading-snug text-paper/55">{t("recipes.blockListsNote")}</p>
      {!hasAccounts && (
        <p className="px-1 text-[13px] leading-snug text-paper/55">
          {t("recipes.blockListsEmpty")}
        </p>
      )}
      {site.blockLists.map((list) => (
        <div key={list.id} className="flex flex-col gap-2">
          {list.blocked.length > 0 && (
            <Group>
              {list.blocked.map((account) => (
                <AccountRow
                  key={account.key}
                  account={account}
                  disabled={savingListId === list.id}
                  actionLabel={t("recipes.blockListUnblock")}
                  actionName={t("recipes.blockListUnblockName", { name: account.label })}
                  onAction={() =>
                    void saveList(list, blockedWithout(list, account.key), list.allowed)
                  }
                />
              ))}
            </Group>
          )}
          {list.allowed.length > 0 && (
            <>
              <GroupLabel note={t("recipes.blockListsAllowedNote")}>
                {t("recipes.blockListsAllowedTitle")}
              </GroupLabel>
              <Group>
                {list.allowed.map((account) => (
                  <AccountRow
                    key={account.key}
                    account={account}
                    disabled={savingListId === list.id}
                    actionLabel={t("recipes.blockListRemove")}
                    actionName={t("recipes.blockListStopKeeping", { name: account.label })}
                    onAction={() =>
                      void saveList(list, list.blocked, allowedWithout(list, account.key))
                    }
                  />
                ))}
              </Group>
            </>
          )}
        </div>
      ))}
      <div className="flex flex-wrap gap-2">
        <button
          type="button"
          className={quietButton}
          disabled={busy}
          onClick={() => void exportLists()}
        >
          {t("recipes.blockListsExport")}
        </button>
        <button
          type="button"
          className={quietButton}
          disabled={busy}
          onClick={() => fileInput.current?.click()}
        >
          {t("recipes.blockListsImport")}
        </button>
        <input
          ref={fileInput}
          className="hidden"
          type="file"
          accept="application/json,.json"
          aria-label={t("recipes.blockListsImport")}
          onChange={(event) => {
            const file = event.currentTarget.files?.[0];
            event.currentTarget.value = "";
            void importFile(file);
          }}
        />
      </div>
      {notice && (
        <p role="status" className="px-1 text-[13px] leading-snug text-paper/55">
          {notice}
        </p>
      )}
    </section>
  );
}

function AccountRow({
  account,
  disabled,
  actionLabel,
  actionName,
  onAction,
}: {
  account: BlockedAccount;
  disabled: boolean;
  actionLabel: string;
  actionName: string;
  onAction: () => void;
}) {
  return (
    <div className="flex items-center justify-between gap-3 border-t border-hair px-4 py-2.5 first:border-t-0">
      <span className="min-w-0 flex-1 truncate text-sm">{account.label}</span>
      <button
        type="button"
        aria-label={actionName}
        disabled={disabled}
        onClick={onAction}
        className="shrink-0 rounded-lg bg-accent/15 px-3 py-1.5 text-sm font-medium text-accent disabled:opacity-50"
      >
        {actionLabel}
      </button>
    </div>
  );
}
