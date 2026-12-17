import type { BlockedAccount, BlockListSettings } from "../../shared/ipc";

/** The lists that hide at least one account: the only ones there is to review. */
export function listsWithBlockedAccounts(lists: BlockListSettings[]): BlockListSettings[] {
  return lists.filter((list) => list.blocked.length > 0);
}

/** A list's blocked accounts without the one whose key is `key`. */
export function blockedWithout(list: BlockListSettings, key: string): BlockedAccount[] {
  return list.blocked.filter((account) => account.key !== key);
}
