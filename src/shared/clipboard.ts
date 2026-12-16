import { links } from "./ipc";

/** The cleaner is an extra: when it fails the address as given is still used. */
export function cleanOrKeep(url: string): Promise<string> {
  return links.clean(url).catch(() => url);
}

/**
 * Copies an address with the link cleaner applied. The cleaning is the clipboard item's promise,
 * so the write still starts inside the click that asked for it.
 */
export function copyCleanAddress(url: string): Promise<void> {
  const cleaned = cleanOrKeep(url);
  if (typeof ClipboardItem === "undefined") {
    return cleaned.then((address) => navigator.clipboard.writeText(address));
  }
  const text = cleaned.then((address) => new Blob([address], { type: "text/plain" }));
  return navigator.clipboard.write([new ClipboardItem({ "text/plain": text })]);
}
