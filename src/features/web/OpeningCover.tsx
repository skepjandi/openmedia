import { useEffect, useState } from "react";
import { selectPage, useApp } from "../../app/store";
import { displayHost } from "../../shared/favorites";
import { siteView } from "../../shared/ipc";
import { Spinner } from "../../shared/Spinner";
import { useT } from "../../i18n/useT";
import { msUntilNextPhase, openingPhase, type OpeningPhase } from "./openingPhase";
import { failureMessageKey } from "./sessionError";

const FIRST_BYTE_TIMEOUT_MS = 15_000;

/**
 * What the reader sees while the page in front has drawn nothing: a spinner, then (when it is slow)
 * the site's name with Retry and Stop, and at the timeout the same without the spinner, since a
 * ring that turns for ever reads as a hang. Retry repeats the load; Stop cancels it without closing the session and ends the spinner.
 */
export function OpeningCover() {
  const t = useT();
  const page = useApp(selectPage);
  const id = page?.id;
  const [phase, setPhase] = useState<OpeningPhase>("loading");
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    const started = page?.loadStartedAt ?? Date.now();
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
  }, [id, attempt, page?.loadStartedAt]);
  useEffect(() => {
    if (!page?.loading || page.failureReason || page.progress > 0) return;
    const pageId = page.id;
    const remaining = FIRST_BYTE_TIMEOUT_MS - (Date.now() - (page.loadStartedAt ?? Date.now()));
    const timer = window.setTimeout(
      () => {
        const current = useApp.getState().sessions.find((session) => session.id === pageId);
        if (!current?.loading || current.progress > 0 || current.failureReason) return;
        void siteView.stop();
        useApp.getState().setSessionFailure(pageId, "timedOut");
      },
      Math.max(0, remaining),
    );
    return () => window.clearTimeout(timer);
  }, [page?.id, page?.loading, page?.progress, page?.failureReason, page?.loadStartedAt]);
  if (!page) return null;
  return (
    <div className="absolute inset-0 grid place-items-center bg-ink">
      {page.loading && (
        <div
          aria-hidden="true"
          className="absolute inset-x-0 top-0 h-0.5 overflow-hidden bg-paper/10"
        >
          <div
            className={`h-full origin-left bg-accent transition-transform duration-200 ${page.progress <= 0 ? "animate-pulse" : ""}`}
            style={{
              width: page.progress > 0 ? "100%" : "34%",
              transform: `scaleX(${Math.max(0, Math.min(1, page.progress)) || 1})`,
            }}
          />
        </div>
      )}
      {!page.failureReason && phase !== "timedOut" && (
        <Spinner size={28} label={<span className="sr-only">{t("web.loading")}</span>} />
      )}
      {(page.failureReason || phase !== "loading") && (
        <div
          data-hit=""
          className="pointer-events-auto absolute inset-x-0 bottom-1/4 px-8 text-center"
        >
          {page.failureReason && (
            <p className="mb-2 text-base font-medium text-paper">
              {displayHost(page.url ?? page.openedUrl)}
            </p>
          )}
          <p className="text-sm text-paper/70">
            {page.failureReason
              ? t(failureMessageKey(page.failureReason))
              : t(phase === "timedOut" ? "web.timedOut" : "web.slow", {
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
            {!page.failureReason && (
              <button
                type="button"
                className="rounded-full border border-paper/20 px-4 py-2 text-sm text-paper/70"
                onClick={() => {
                  void siteView.stop();
                  useApp.getState().setSessionFailure(page.id, "timedOut");
                }}
              >
                {t("web.stop")}
              </button>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
