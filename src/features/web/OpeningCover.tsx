import { useEffect, useState } from "react";
import { selectPage, useApp } from "../../app/store";
import { displayHost } from "../../shared/favorites";
import { siteView } from "../../shared/ipc";
import { Spinner } from "../../shared/Spinner";
import { useT } from "../../i18n/useT";
import { msUntilNextPhase, openingPhase, type OpeningPhase } from "./openingPhase";

/**
 * What the reader sees while the page in front has drawn nothing: a spinner, then (when it is slow)
 * the site's name with Retry and Stop, and at the timeout the same without the spinner, since a
 * ring that turns for ever reads as a hang. Retry starts the wait again; Stop closes the page.
 */
export function OpeningCover() {
  const t = useT();
  const page = useApp(selectPage);
  const closeSession = useApp((s) => s.closeSession);
  const id = page?.id;
  const [phase, setPhase] = useState<OpeningPhase>("loading");
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    const started = Date.now();
    let timer: number | undefined;
    const advance = () => {
      const elapsed = Date.now() - started;
      const current = openingPhase(elapsed);
      setPhase(current);
      const wait = msUntilNextPhase(current, elapsed);
      if (wait !== null) timer = window.setTimeout(advance, wait);
    };
    advance();
    return () => window.clearTimeout(timer);
  }, [id, attempt]);
  if (!page) return null;
  return (
    <div className="absolute inset-0 grid place-items-center bg-ink">
      {phase !== "timedOut" && (
        <Spinner size={28} label={<span className="sr-only">{t("web.loading")}</span>} />
      )}
      {phase !== "loading" && (
        <div
          data-hit=""
          className="pointer-events-auto absolute inset-x-0 bottom-1/4 px-8 text-center"
        >
          <p className="text-sm text-paper/70">
            {t(phase === "timedOut" ? "web.timedOut" : "web.slow", {
              host: displayHost(page.url ?? page.openedUrl),
            })}
          </p>
          <div className="mt-3 flex justify-center gap-3">
            <button
              type="button"
              className="rounded-full border border-paper/20 px-4 py-2 text-sm text-paper"
              onClick={() => {
                setAttempt((count) => count + 1);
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
      )}
    </div>
  );
}
