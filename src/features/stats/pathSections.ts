import { sameSite } from "./policy";

/**
 * Non-blocking pauses for a path section of a site (`/reels/**`, `/shorts/**`).
 *
 * The user gives a path glob a daily allowance of foreground seconds. Reaching it pauses that
 * section's pages only: other pages of the site, and the site's own limits, are unaffected. The
 * glob is compiled by Rust (the same grammar as a recipe's `redirect` rule) into `matcher`, a
 * regular expression tested against the lowercased, normalised path, so the two sides cannot
 * disagree. Nothing here knows any site: a site that keeps every page at one address has no
 * section to match and is never paused, because a section is never inferred.
 */
export interface PathSection {
  glob: string;
  allowanceSeconds: number;
  /** A path of the same site to leave to; `null` is the site's root. */
  exit: string | null;
  matcher: string;
}

export type PathSections = Record<string, PathSection[]>;
/** Seconds per host key and glob. */
export type PathSeconds = Record<string, Record<string, number>>;

/** A section a page is in, with the host key it is saved under. */
export interface PathMatch {
  key: string;
  section: PathSection;
}

const UNRESERVED = /%(?:4[1-9a-f]|5[0-9a]|6[1-9a-f]|7[0-9a]|3[0-9]|2d|2e|5f|7e)/gi;

/**
 * The path as sections see it: runs of `/` collapsed, unreserved characters that were written
 * percent-encoded (`/re%65ls`) decoded, and case folded. Other encodings stay as they are, so an
 * encoded `/` (`%2F`) never becomes a separator. A query or fragment is never part of a path.
 */
export function normalizePath(pathname: string): string {
  const decoded = pathname.replace(UNRESERVED, (escape) =>
    String.fromCharCode(Number.parseInt(escape.slice(1), 16)),
  );
  return decoded.replace(/\/{2,}/g, "/").toLowerCase();
}

function compiled(section: PathSection): RegExp | null {
  try {
    return new RegExp(section.matcher);
  } catch {
    return null;
  }
}

/** The sections of `host` and of the domains around it, in the order they were saved. */
export function sectionsFor(all: PathSections, host: string): PathMatch[] {
  return Object.keys(all)
    .filter((key) => sameSite(host, key))
    .flatMap((key) => all[key].map((section) => ({ key, section })));
}

/**
 * The section a page is in: the first saved one whose glob selects its path. A page counts toward
 * one section only. `null` when the address is not a web page, or no section selects it.
 */
export function matchPathSection(
  all: PathSections,
  host: string,
  address: string,
): PathMatch | null {
  const path = pathOf(address);
  if (path === null) return null;
  return (
    sectionsFor(all, host).find(({ section }) => compiled(section)?.test(path) === true) ?? null
  );
}

function pathOf(address: string): string | null {
  try {
    const url = new URL(address);
    return url.protocol === "https:" || url.protocol === "http:"
      ? normalizePath(url.pathname)
      : null;
  } catch {
    return null;
  }
}

export function pathSecondsOf(seconds: PathSeconds, match: PathMatch): number {
  return seconds[match.key]?.[match.section.glob] ?? 0;
}

/** Whether the section has used its allowance for the day. */
export const pathReached = (match: PathMatch, seconds: PathSeconds): boolean =>
  pathSecondsOf(seconds, match) >= match.section.allowanceSeconds;

/** What a paused section offers: the section, and where leaving it goes, when that is safe. */
export interface PathPause {
  match: PathMatch;
  spent: number;
  /** The address to leave to, or `null` when no safe one can be built (the pause then fails open). */
  exitUrl: string | null;
}

/**
 * The pause a page is under, if any: it is in a section that has used its allowance. Pure; the
 * caller decides what to do when `exitUrl` is `null`.
 */
export function pathPauseFor(
  all: PathSections,
  seconds: PathSeconds,
  host: string,
  address: string,
): PathPause | null {
  const match = matchPathSection(all, host, address);
  if (match === null || !pathReached(match, seconds)) return null;
  return {
    match,
    spent: pathSecondsOf(seconds, match),
    exitUrl: safeExit(address, match),
  };
}

/**
 * Where leaving a section goes: the section's chosen path (or the root) on the origin the page is
 * already on, never anywhere else. `null` when the page's address is not a web address, or the
 * result would leave the origin or land in the paused section itself, so the pause gives way
 * rather than send the reader somewhere unrelated or round in circles.
 */
export function safeExit(address: string, match: PathMatch): string | null {
  let page: URL;
  try {
    page = new URL(address);
  } catch {
    return null;
  }
  if (page.protocol !== "https:" && page.protocol !== "http:") return null;
  const exit = match.section.exit ?? "/";
  if (!exit.startsWith("/") || exit.startsWith("//") || exit.includes("\\")) return null;
  let target: URL;
  try {
    target = new URL(exit, page.origin);
  } catch {
    return null;
  }
  if (target.origin !== page.origin) return null;
  if (compiled(match.section)?.test(normalizePath(target.pathname)) !== false) return null;
  return target.href;
}
