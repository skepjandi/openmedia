import { create } from "zustand";
import type { Translate } from "../../i18n/translate";

export interface ConfirmOptions {
  confirmLabel: string;
  cancelLabel: string;
  danger?: boolean;
}

export interface ConfirmRequest extends ConfirmOptions {
  message: string;
  settle: (accepted: boolean) => void;
}

export const useConfirm = create<{ request: ConfirmRequest | null }>(() => ({ request: null }));

/**
 * Asks the reader a yes-or-no question in the app's own dialog. `window.confirm` is not used: the
 * iOS web view shows no dialog for it and answers "no", so the question is never seen and the
 * action silently does nothing.
 */
export function confirmAction(message: string, options: ConfirmOptions): Promise<boolean> {
  return new Promise((resolve) => {
    useConfirm.getState().request?.settle(false);
    useConfirm.setState({
      request: {
        ...options,
        message,
        settle: (accepted) => {
          useConfirm.setState({ request: null });
          resolve(accepted);
        },
      },
    });
  });
}

/** Asks before `what` is deleted for good; `confirmLabel` names the deed on the button. */
export function confirmDelete(what: string, confirmLabel: string, t: Translate): Promise<boolean> {
  return confirmAction(what, { confirmLabel, cancelLabel: t("common.cancel"), danger: true });
}
