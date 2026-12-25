import { isAndroid } from "../shared/platform";
import { externalWebUrl } from "../shared/url";

const LAST_LINK_KEY = "openmedia.lastLink";

/**
 * The web address a link from another app asks for. Android hands it over inside the app's own
 * link, `openmedia://open?url=<address>` (`MainActivity.openLink`); elsewhere it comes as it is.
 */
export function linkedWebUrl(value: string): string | null {
  const url = new URL(value);
  if (url.protocol !== "openmedia:") return externalWebUrl(value);
  if (!isAndroid() || url.hostname !== "open") return null;
  return externalWebUrl(url.searchParams.get("url") ?? "");
}

/** Notes the links just received, so a reload of the shell does not open them again. */
export function rememberLinks(urls: string[], storage: Storage = sessionStorage) {
  const last = urls[urls.length - 1];
  if (last !== undefined) storage.setItem(LAST_LINK_KEY, last);
}

/**
 * The links the app was started with that were not opened yet. The deep-link plugin keeps the last
 * link for as long as the app runs, and a profile switch reloads the shell.
 */
export function unopenedLinks(urls: string[], storage: Storage = sessionStorage): string[] {
  const last = storage.getItem(LAST_LINK_KEY);
  return urls.filter((url) => url !== last);
}
