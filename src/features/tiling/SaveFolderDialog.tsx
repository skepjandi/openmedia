import { useEffect, useRef, useState, type FormEvent } from "react";
import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { MAX_FAVORITE_NAME_CHARS } from "../../shared/favorites";
import { useBackHandler } from "../back/useBackHandler";
import { useFolderDialog } from "./folderDialog";
import { TintedGlass } from "../../shared/TintedGlass";
import { DialogAction } from "../../shared/DialogAction";

/** Names the folder the windows are saved as, which keeps their layout. */
export function SaveFolderDialog() {
  const open = useFolderDialog((s) => s.open);
  const desktop = useApp((s) => s.desktop);
  return open && desktop ? <DialogBody /> : null;
}

function DialogBody() {
  const t = useT();
  const close = () => useFolderDialog.getState().setOpen(false);
  const layout = useApp((s) => s.layout);
  const incognito = useApp((s) => s.incognito.active);
  const saveWindowsToFolder = useApp((s) => s.saveWindowsToFolder);
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  useBackHandler(true, close);
  useEffect(() => input.current?.focus(), []);

  const blocked = incognito
    ? t("tile.saveIncognito")
    : layout === null
      ? t("tile.saveNeedsWindows")
      : null;

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (blocked || busy || !name.trim()) return;
    setBusy(true);
    const saved = await saveWindowsToFolder(name.trim());
    setBusy(false);
    if (saved) close();
  };

  return (
    <div data-hit="" onPointerDown={close} className="fixed inset-0 z-[90] bg-black/40">
      <form
        role="dialog"
        aria-label={t("tile.saveTitle")}
        onSubmit={(event) => void submit(event)}
        onPointerDown={(event) => event.stopPropagation()}
        data-glass-host=""
        className="glass absolute inset-x-3 top-[18vh] mx-auto flex max-w-md flex-col gap-4 rounded-2xl p-5 text-paper shadow-2xl"
      >
        <TintedGlass />
        <h2 className="text-base font-semibold">{t("tile.saveTitle")}</h2>
        {blocked ? (
          <p className="text-sm text-paper/65">{blocked}</p>
        ) : (
          <>
            <input
              ref={input}
              value={name}
              onChange={(event) => setName(event.target.value)}
              maxLength={MAX_FAVORITE_NAME_CHARS}
              placeholder={t("tile.saveName")}
              aria-label={t("tile.saveName")}
              autoCapitalize="off"
              autoCorrect="off"
              spellCheck={false}
              className="rounded-xl border border-hair bg-transparent px-3 py-2.5 text-sm outline-none focus:border-accent"
            />
            <p className="text-xs leading-snug text-paper/55">{t("tile.saveHint")}</p>
          </>
        )}
        <div className="flex justify-end gap-2">
          <DialogAction onClick={close}>{t("common.cancel")}</DialogAction>
          {!blocked && (
            <DialogAction type="submit" tone="primary" disabled={busy || !name.trim()}>
              {t("tile.save")}
            </DialogAction>
          )}
        </div>
      </form>
    </div>
  );
}
