import type { FailureReason } from "../../shared/ipc";

/** Maps native error codes to stable translation keys. */
export function failureMessageKey(reason: FailureReason): `web.reason.${FailureReason}` {
  return `web.reason.${reason}`;
}
