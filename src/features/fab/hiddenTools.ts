import { FAN_BUTTON_KEYS } from "../../shared/ipc";

/**
 * Drops the fan buttons the user hid in Settings. Only the names in `FAN_BUTTON_KEYS` can be
 * hidden, so Settings, and every site button, stays whatever the saved list says.
 */
export function withoutHiddenTools<T extends { target: { kind: string } }>(
  entries: T[],
  hidden: readonly string[] | undefined,
): T[] {
  if (!hidden?.length) return entries;
  const hiding = new Set<string>(FAN_BUTTON_KEYS.filter((key) => hidden.includes(key)));
  return entries.filter(({ target }) => !hiding.has(target.kind));
}
