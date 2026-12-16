import { links } from "./ipc";

/**
 * Copies an address with the link cleaner applied. The cleaning is the clipboard item's promise,
 * so the write still starts inside the click that asked for it.
 */
export function copyCleanAddress(url: string): Promise<void> {
  if (typeof ClipboardItem === "undefined") {
    return links.clean(url).then((address) => navigator.clipboard.writeText(address));
  }
  const text = links.clean(url).then((address) => new Blob([address], { type: "text/plain" }));
  return navigator.clipboard.write([new ClipboardItem({ "text/plain": text })]);
}
