import type { BlockedAccount, BlockListSettings } from "../../shared/ipc";

/** The largest block-list file the shell reads; Rust refuses a larger one too. */
export const MAX_BLOCK_LIST_FILE_BYTES = 256 * 1024;

function without(accounts: BlockedAccount[], key: string): BlockedAccount[] {
  return accounts.filter((account) => account.key !== key);
}

/** A list's blocked accounts without the one whose key is `key`. */
export function blockedWithout(list: BlockListSettings, key: string): BlockedAccount[] {
  return without(list.blocked, key);
}

/** A list's allowed accounts without the one whose key is `key`. */
export function allowedWithout(list: BlockListSettings, key: string): BlockedAccount[] {
  return without(list.allowed, key);
}
