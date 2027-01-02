import { useEffect, useState } from "react";
import { appError, selectPage, useApp } from "../../app/store";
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
 * A failed address, or one the reader chose not to open, is named with a way back.
 */
export function OpeningCover() {
  const t = useT();
  const page = useApp(selectPage);
  const id = page?.id;
  const returnable = useApp((s) => s.sessions.some((session) => session.id === page?.returnTo));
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
  const host = displayHost(page.failedUrl ?? page.url ?? page.openedUrl);
  const failed = page.failureReason !== null || page.unopened !== null;
  const declined = page.unopened === "declined";
  const waiting = !failed && phase !== "timedOut";
  const behind =
    page.failureReason !== null && page.painted && (page.url !== page.failedUrl || page.canGoBack);
  const canReturn = behind || (failed && returnable);
  const retry = () => {
    setAttempt((count) => count + 1);
    if (failed) useApp.getState().restartPage(page.id);
    void siteView.reload();
  };
  return (
    <div
      // A page with an error takes every touch: the page kept underneath must not get them.
      data-hit={failed ? "" : undefined}
      className={`absolute inset-0 grid place-items-center bg-ink ${failed ? "pointer-events-auto" : ""}`}
    >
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
      {waiting && <Spinner size={28} label={<span className="sr-only">{t("web.loading")}</span>} />}
      {(page.failureReason !== null || declined || (!failed && phase !== "loading")) && (
        <div
          data-hit=""
          className="pointer-events-auto absolute inset-x-0 bottom-1/4 px-8 text-center"
        >
          {failed && <p className="mb-2 text-base font-medium text-paper">{host}</p>}
          <p className="text-sm text-paper/70">
            {page.failureReason
              ? t(failureMessageKey(page.failureReason))
              : declined
                ? t("web.notOpened")
                : t(phase === "timedOut" ? "web.timedOut" : "web.slow", { host })}
          </p>
          <div className="mt-3 flex justify-center gap-3">
            <button
              type="button"
              className="rounded-full border border-paper/20 px-4 py-2 text-sm text-paper"
              onClick={retry}
            >
              {t(declined ? "web.openAnyway" : "common.retry")}
            </button>
            {!failed && (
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
            {canReturn && (
              <button
                type="button"
                className="rounded-full border border-paper/20 px-4 py-2 text-sm text-paper/70"
                onClick={() =>
                  void useApp
                    .getState()
                    .goBack()
                    .catch((error: unknown) => useApp.getState().reportError(appError(error)))
                }
              >
                {t("common.back")}
              </button>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
