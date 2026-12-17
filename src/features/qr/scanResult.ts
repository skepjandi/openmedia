export type ScanWarning = "plainHttp" | "shortener" | "punycode";

export type ScanResult =
  | { kind: "address"; address: string; host: string; warnings: ScanWarning[] }
  | { kind: "text"; text: string };

const SHORTENER_HOSTS: Record<string, true> = {
  "bit.ly": true,
  "buff.ly": true,
  "cutt.ly": true,
  "goo.gl": true,
  "is.gd": true,
  "ow.ly": true,
  "rb.gy": true,
  "rebrand.ly": true,
  "shorturl.at": true,
  "t.co": true,
  "tiny.cc": true,
  "tinyurl.com": true,
};

/** Only http and https payloads are addresses; anything else, including script URLs, stays text. */
export function describeScan(payload: string): ScanResult {
  const text = payload.trim();
  const url = parseWebAddress(text);
  if (!url) return { kind: "text", text };

  const warnings: ScanWarning[] = [];
  if (url.protocol === "http:") warnings.push("plainHttp");
  if (Object.hasOwn(SHORTENER_HOSTS, url.hostname)) warnings.push("shortener");
  if (url.hostname.split(".").some((label) => label.startsWith("xn--"))) warnings.push("punycode");
  return { kind: "address", address: text, host: url.hostname, warnings };
}

/** The only path from a scanned code to navigation: it runs when, and only when, the user confirmed. */
export function openScannedAddress(
  result: ScanResult,
  confirmed: boolean,
  open: (address: string) => void,
): boolean {
  if (!confirmed || result.kind !== "address") return false;
  open(result.address);
  return true;
}

function parseWebAddress(text: string): URL | null {
  try {
    const url = new URL(text);
    return url.protocol === "https:" || url.protocol === "http:" ? url : null;
  } catch {
    return null;
  }
}
