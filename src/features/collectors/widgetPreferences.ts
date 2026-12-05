const KEY = "om.collectors.start-page";
const EVENT = "collectors:widget-preferences";
export function shownCollectorIds(): string[] {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(value) && value.every((id) => typeof id === "string") ? value : [];
  } catch {
    return [];
  }
}
export function setCollectorShown(id: string, shown: boolean): void {
  const ids = new Set(shownCollectorIds());
  if (shown) ids.add(id);
  else ids.delete(id);
  localStorage.setItem(KEY, JSON.stringify([...ids]));
  window.dispatchEvent(new Event(EVENT));
}
export function onWidgetPreferencesChanged(handler: () => void): () => void {
  window.addEventListener(EVENT, handler);
  return () => window.removeEventListener(EVENT, handler);
}
