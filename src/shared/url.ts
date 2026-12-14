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

/** Turns what a user typed into an http(s) URL, or null when it cannot be one. */
export function normalizeWebUrl(input: string): string | null {
  const text = input.trim();
  if (text === "" || /\s/.test(text)) return null;
  if (!WEB_URL.test(text) && OTHER_SCHEME.test(text)) return null;

  let url: URL;
  try {
    url = new URL(WEB_URL.test(text) ? text : `https://${text}`);
  } catch {
    return null;
  }
  const hasRealHost = url.hostname.includes(".") || url.hostname === "localhost";
  return hasRealHost ? url.href : null;
}
