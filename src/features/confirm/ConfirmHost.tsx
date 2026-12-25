import { useRef } from "react";
import { useModalFocus } from "../../shared/useModalFocus";
import { useConfirm, type ConfirmRequest } from "./confirmAction";

/** Shows the question `confirmAction` asked, if any. Mounted once. */
export function ConfirmHost() {
  const request = useConfirm((state) => state.request);
  return request ? <ConfirmDialog request={request} /> : null;
}

function ConfirmDialog({ request }: { request: ConfirmRequest }) {
  const overlay = useRef<HTMLDivElement>(null);
  useModalFocus(overlay);
  return (
    <div
      ref={overlay}
      data-hit=""
      onPointerDown={() => request.settle(false)}
      className="fixed inset-0 z-[120] bg-black/40"
    >
      <div
        role="alertdialog"
        aria-modal="true"
        aria-label={request.message}
        onPointerDown={(event) => event.stopPropagation()}
        className="glass absolute inset-x-safe top-[18vh] mx-auto flex max-w-md flex-col gap-4 rounded-2xl p-5 text-paper shadow-2xl"
      >
        <p className="text-base font-semibold whitespace-pre-line">{request.message}</p>
        <div className="flex justify-end gap-2">
          <button
            type="button"
            onClick={() => request.settle(false)}
            className="min-h-11 rounded-full border border-hair px-4 py-2 text-sm font-medium text-paper/85"
          >
            {request.cancelLabel}
          </button>
          <button
            type="button"
            onClick={() => request.settle(true)}
            className={`min-h-11 rounded-full px-5 py-2 text-sm font-semibold ${
              request.danger ? "bg-danger/15 text-danger" : "bg-accent text-on-accent"
            }`}
          >
            {request.confirmLabel}
          </button>
        </div>
      </div>
    </div>
  );
}
