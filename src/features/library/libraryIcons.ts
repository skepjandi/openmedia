import { useEffect, type RefObject } from "react";
import { library } from "../../shared/ipc";
import { registrableDomain } from "../../shared/site";
import {
  bundledIconForHosts,
  faviconPageUrlForHost,
  setIconCache,
  useIconCache,
} from "../../shared/siteIcons";

const iconRequests = new Map<string, Promise<void>>();

/** Asks the app to fetch a site's own icon once; the answer lands in the icon cache. */
export function fetchLibraryIcon(url: string): void {
  const host = new URL(url).hostname;
  const key = registrableDomain(host);
  if (iconRequests.has(key)) return;
  const request = library
    .refreshIcons([url])
    .then(setIconCache)
    .catch(() => {})
    .finally(() => iconRequests.delete(key));
  iconRequests.set(key, request);
}

/** A site a library row reads from, with the icon known for it so far. */
export interface RowSite {
  name: string;
  icon?: string;
}

/**
 * The icons of a row's sites: the ones that ship with the app, else the ones fetched from the
 * sites. Icons still missing are fetched once the row scrolls into view.
 */
export function useRowSites(hosts: readonly string[], row: RefObject<Element | null>): RowSite[] {
  const cache = useIconCache((state) => state.icons);
  const sites = hosts.map((host) => ({
    name: host,
    icon:
      bundledIconForHosts([host]) ?? cache[host.toLowerCase()] ?? cache[registrableDomain(host)],
  }));
  const missing = sites
    .filter((site) => !site.icon)
    .map((site) => faviconPageUrlForHost(site.name))
    .filter((url): url is string => url !== undefined);
  const wanted = missing.join(" ");

  useEffect(() => {
    const element = row.current;
    if (!element || wanted === "") return;
    const load = () => wanted.split(" ").forEach(fetchLibraryIcon);
    if (typeof IntersectionObserver === "undefined") {
      load();
      return;
    }
    const observer = new IntersectionObserver((entries) => {
      if (entries.some((entry) => entry.isIntersecting)) {
        observer.disconnect();
        load();
      }
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, [row, wanted]);

  return sites;
}
