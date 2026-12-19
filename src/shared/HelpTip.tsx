import { useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { useBackHandler } from "../features/back/useBackHandler";
import { useT } from "../i18n/useT";
import { InfoIcon } from "./icons";
import { useModalFocus } from "./useModalFocus";

interface HelpTipProps {
  /** What the help is about: the popup's heading and the button's accessible name. */
  title: string;
  children: ReactNode;
}

function HelpDialog({ title, onClose, children }: HelpTipProps & { onClose: () => void }) {
  const t = useT();
  const root = useRef<HTMLDivElement>(null);
  useModalFocus(root);
  useBackHandler(true, onClose);
  return createPortal(
    <div
      ref={root}
      role="dialog"
      aria-modal="true"
      aria-label={title}
      data-hit=""
      className="fixed inset-0 z-[130] grid place-items-center bg-black/50 px-5 py-[calc(var(--safe-top)+16px)]"
      onClick={onClose}
      onKeyDown={(event) => {
        if (event.key !== "Escape") return;
        event.stopPropagation();
        onClose();
      }}
    >
      <div
        className="flex max-h-full w-full max-w-md flex-col overflow-hidden rounded-3xl border border-hair bg-ink shadow-2xl"
        onClick={(event) => event.stopPropagation()}
      >
        <h2 className="px-5 pt-5 text-lg font-semibold tracking-tight">{title}</h2>
        <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain px-5 pt-2 pb-4 text-[15px] leading-relaxed text-paper/80">
          {children}
        </div>
        <div className="border-t border-hair p-3">
          <button
            type="button"
            onClick={onClose}
            className="min-h-11 w-full rounded-full bg-accent px-5 text-sm font-semibold text-on-accent"
          >
            {t("help.gotIt")}
          </button>
        </div>
      </div>
    </div>,
    document.body,
  );
}

/**
 * An info button that opens a short explanation. A phone has no hover, so the explanation is a
 * popup the reader dismisses: tap outside, Got it, Escape or Back.
 */
export function HelpTip({ title, children }: HelpTipProps) {
  const t = useT();
  const [open, setOpen] = useState(false);
  return (
    <>
      <button
        type="button"
        aria-label={t("help.about", { name: title })}
        aria-haspopup="dialog"
        onClick={() => setOpen(true)}
        className="grid size-10 shrink-0 place-items-center rounded-full text-paper/60 hover:text-paper active:bg-paper/[0.08] desktop:size-9"
      >
        <InfoIcon size={22} />
      </button>
      {open && (
        <HelpDialog title={title} onClose={() => setOpen(false)}>
          {children}
        </HelpDialog>
      )}
    </>
  );
}
