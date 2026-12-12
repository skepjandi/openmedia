import type { SiteViewSessionError } from "../../shared/ipc";

/**
 * The text to show for a failed load, or null. Only the page the reader is looking at speaks: a
 * favorite warming up behind it fails quietly, not in a message over the page in front.
 */
export function visibleSessionError(
  error: SiteViewSessionError,
  activeId: string | null,
): string | null {
  return error.session === activeId ? error.message : null;
}
