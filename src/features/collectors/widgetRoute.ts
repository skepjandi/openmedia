export type WidgetRoute =
  | { kind: "collector"; collectorId: string }
  | { kind: "page"; collectorId: string; pageId: string }
  | { kind: "item"; collectorId: string; itemId: string }
  | { kind: "local"; widgetId: string };

const MAX_ID_LENGTH = 512;
const SAFE_COLLECTOR_ID = /^[A-Za-z0-9._~-]+$/;

function decodeId(value: string): string | null {
  try {
    const decoded = decodeURIComponent(value);
    return decoded.length > 0 &&
      decoded.length <= MAX_ID_LENGTH &&
      !Array.from(decoded).some(
        (character) => character.charCodeAt(0) <= 31 || character.charCodeAt(0) === 127,
      )
      ? decoded
      : null;
  } catch {
    return null;
  }
}

/** Parse only widget routes; callers must still validate referenced data against the active profile. */
export function parseWidgetRoute(value: string): WidgetRoute | null {
  let url: URL;
  try {
    url = new URL(value);
  } catch {
    return null;
  }
  if (
    url.protocol !== "openmedia:" ||
    url.hostname !== "widget" ||
    url.username ||
    url.password ||
    url.port ||
    url.search ||
    url.hash
  ) {
    return null;
  }

  const parts = url.pathname.split("/").filter(Boolean);
  if (parts.length === 2 && parts[0] === "local") {
    const widgetId = decodeId(parts[1]);
    return widgetId ? { kind: "local", widgetId } : null;
  }
  if (parts.length === 2 && parts[0] === "collector") {
    const collectorId = decodeId(parts[1]);
    return collectorId && SAFE_COLLECTOR_ID.test(collectorId)
      ? { kind: "collector", collectorId }
      : null;
  }
  if (parts.length !== 3) return null;
  const collectorId = decodeId(parts[1]);
  const targetId = decodeId(parts[2]);
  if (!collectorId || !SAFE_COLLECTOR_ID.test(collectorId) || !targetId) return null;
  if (parts[0] === "page") return { kind: "page", collectorId, pageId: targetId };
  if (parts[0] === "item") return { kind: "item", collectorId, itemId: targetId };
  return null;
}
