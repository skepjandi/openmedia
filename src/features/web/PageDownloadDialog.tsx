import { useRef } from "react";
import { useBackHandler } from "../back/useBackHandler";
import { useT } from "../../i18n/useT";
import { useModalFocus } from "../../shared/useModalFocus";
import { downloadSource } from "./pageDownloadConfirmation";

export function PageDownloadDialog({
  url,
  onAnswer,
}: {
  url: string;
  onAnswer: (confirmed: boolean) => void;
}) {
  const t = useT();
  const { name, host } = downloadSource(url);
  useBackHandler(true, () => onAnswer(false));
  const overlay = useRef<HTMLDivElement>(null);
  useModalFocus(overlay);

  return (
    <div
      ref={overlay}
      data-hit=""
      onPointerDown={() => onAnswer(false)}
      className="pointer-events-auto fixed inset-0 z-[100] grid place-items-center bg-black/40 p-6"
    >
      <div
        role="alertdialog"
        aria-modal="true"
        aria-label={`${t("downloads.addButton")}: ${name || host}`}
        onPointerDown={(event) => event.stopPropagation()}
        className="glass flex w-full max-w-sm flex-col gap-3 rounded-2xl p-5 text-paper shadow-2xl"
      >
        <h2 className="text-base font-semibold">{t("downloads.addButton")}</h2>
        <div className="text-sm leading-relaxed" dir="ltr">
          {name && <p className="line-clamp-3 font-medium break-all">{name}</p>}
          <p className="break-all text-paper/75">{host}</p>
        </div>
        <div className="flex justify-end gap-2">
          <button
            type="button"
            onClick={() => onAnswer(false)}
            className="rounded-full border border-hair px-4 py-2 text-sm font-medium text-paper/85"
          >
            {t("common.cancel")}
          </button>
          <button
            type="button"
            onClick={() => onAnswer(true)}
            className="rounded-full bg-accent px-5 py-2 text-sm font-semibold text-on-accent"
          >
            {t("downloads.addButton")}
          </button>
        </div>
      </div>
    </div>
  );
}
