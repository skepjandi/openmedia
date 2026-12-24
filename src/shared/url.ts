const WEB_URL = /^https?:\/\//i;
const OTHER_SCHEME = /^[a-z][a-z0-9+.-]*:(?!\d)/i;

/** Validates an OS-delivered address before passing it to the normal navigation path. */
export function externalWebUrl(input: string): string | null {
  if (input.length > 8192) return null;
  try {
    const url = new URL(input);
    if (url.username || url.password) return null;
    return url.protocol === "http:" || url.protocol === "https:" ? url.href : null;
  } catch {
    return null;
  }
}

/**
 * A device on the reader's own network or machine: `localhost`, an IP address, a `.local` name.
 * None of them can have a certificate a browser trusts by default, so an address typed without a
 * scheme is read as http there, as browsers do.
 */
const LOCAL_HOST =
  /^(?:localhost|[^/]+\.(?:localhost|local)|\d{1,3}(?:\.\d{1,3}){3}|\[[0-9a-f:.]+\])(?::\d+)?(?:[/?#]|$)/i;

/** Turns what a user typed into an http(s) URL, or null when it cannot be one. */
export function normalizeWebUrl(input: string): string | null {
  const text = input.trim();
  if (text === "" || /\s/.test(text)) return null;
  if (!WEB_URL.test(text) && OTHER_SCHEME.test(text)) return null;

  let url: URL;
  try {
    const scheme = LOCAL_HOST.test(text) ? "http" : "https";
    url = new URL(WEB_URL.test(text) ? text : `${scheme}://${text}`);
  } catch {
    return null;
  }
  const hasRealHost = /[.:]/.test(url.hostname) || url.hostname === "localhost";
  return hasRealHost ? url.href : null;
}
