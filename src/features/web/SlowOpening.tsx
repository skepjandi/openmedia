import { useEffect, useState } from "react";
import { selectPage, useApp } from "../../app/store";
import { displayHost } from "../../shared/favorites";
import { siteView } from "../../shared/ipc";
import { useT } from "../../i18n/useT";

/** How long a page may take to draw before the reader is offered a way out. */
export const SLOW_OPENING_MS = 15_000;

/**
 * Shown under the opening spinner once the page has taken too long: it names the site and offers
 * Retry (load it again) and Stop (close the page). Nothing here replaces the page's own loading.
 */
export function SlowOpening() {
  const t = useT();
  const [slow, setSlow] = useState(false);
  const page = useApp(selectPage);
  const closeSession = useApp((s) => s.closeSession);
  const id = page?.id;
  useEffect(() => {
    const timer = window.setTimeout(() => setSlow(true), SLOW_OPENING_MS);
    return () => window.clearTimeout(timer);
  }, [id]);
  if (!slow || !page) return null;
  return (
    <div data-hit="" className="pointer-events-auto absolute inset-x-0 bottom-1/4 px-8 text-center">
      <p className="text-sm text-paper/70">
        {t("web.slow", { host: displayHost(page.url ?? page.openedUrl) })}
      </p>
      <div className="mt-3 flex justify-center gap-3">
        <button
          type="button"
          className="rounded-full border border-paper/20 px-4 py-2 text-sm text-paper"
          onClick={() => {
            setSlow(false);
            void siteView.reload();
          }}
        >
          {t("common.retry")}
        </button>
        <button
          type="button"
          className="rounded-full border border-paper/20 px-4 py-2 text-sm text-paper/70"
          onClick={() => closeSession(page.id)}
        >
          {t("common.cancel")}
        </button>
      </div>
    </div>
  );
}
