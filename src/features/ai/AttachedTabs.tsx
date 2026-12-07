import { useEffect } from "react";
import { appError, selectPage, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { CloseIcon } from "../../shared/icons";
import { Picker } from "../settings/Picker";
import { attachableTabs, MAX_ATTACHED_TABS, openAttached } from "./chat";
import { useChat } from "./chatStore";

const NONE: string[] = [];

/**
 * The other open tabs this chat may read, besides the page on screen. Each one is sent as its
 * own redacted, read-only snapshot, and the request preview shows it before anything leaves.
 * Nothing is shown while no other tab is open.
 */
export function AttachedTabs({ domain }: { domain: string }) {
  const t = useT();
  const currentId = useApp((s) => selectPage(s)?.id ?? null);
  const reportError = useApp((s) => s.reportError);
  const tabs = useChat((s) => s.tabs);
  const attached = useChat((s) => s.attached[s.activeId ?? ""] ?? NONE);
  const loadTabs = useChat((s) => s.loadTabs);
  const attach = useChat((s) => s.attach);
  const detach = useChat((s) => s.detach);

  const guard = (action: Promise<unknown>) =>
    void action.catch((reason: unknown) => reportError(appError(reason)));

  useEffect(() => {
    loadTabs().catch(() => {});
  }, [loadTabs, currentId]);

  const chips = openAttached(tabs, attached);
  const options = attachableTabs(tabs, currentId, attached);
  const canAttach = options.length > 0 && chips.length < MAX_ATTACHED_TABS;
  if (chips.length === 0 && !canAttach) return null;

  return (
    <div className="flex flex-col gap-2 px-1 pt-2">
      {chips.length > 0 && (
        <ul className="flex flex-wrap gap-2" aria-label={t("collectors.assistant.addContext")}>
          {chips.map((tab) => {
            const name = tab.title ?? tab.host;
            return (
              <li
                key={tab.id}
                className="flex min-w-0 max-w-full items-center gap-1 rounded-full border border-hair ps-3 text-xs text-paper/80"
              >
                <span className="truncate">{name}</span>
                <button
                  type="button"
                  aria-label={`${t("common.remove")}: ${name}`}
                  className="grid size-8 shrink-0 place-items-center rounded-full text-paper/60"
                  onClick={() => guard(detach(tab.id))}
                >
                  <CloseIcon />
                </button>
              </li>
            );
          })}
        </ul>
      )}
      {canAttach && (
        <Picker
          label={t("collectors.attachOpenTab")}
          value=""
          options={[
            { value: "", label: t("collectors.attachOpenTab") },
            ...options.map((tab) => ({ value: tab.id, label: tab.title ?? tab.host })),
          ]}
          onChange={(id) => id && guard(attach(domain, id))}
        />
      )}
    </div>
  );
}
