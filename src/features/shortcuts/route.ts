export type ShortcutRoute = { kind: "favorite"; id: string };

const SAFE_ID = /^[A-Za-z0-9._~-]{1,128}$/;

/**
 * `openmedia://favorite/<id>`, the link an Android launcher shortcut opens. It only opens a saved
 * favorite and changes nothing. Applying a focus mode never travels in a link: the iOS intents leave
 * a note in a container only the app and its own intents can write.
 */
export function parseShortcutRoute(value: string): ShortcutRoute | null {
  let url: URL;
  try {
    url = new URL(value);
  } catch {
    return null;
  }
  if (url.protocol !== "openmedia:" || url.hostname !== "favorite") return null;
  if (url.username || url.password || url.port || url.search || url.hash) return null;
  const id = url.pathname.slice(1);
  return SAFE_ID.test(id) ? { kind: "favorite", id } : null;
}
