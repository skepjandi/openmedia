import { useEffect } from "react";
import { appError, selectPage, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { primaryButton } from "../settings/ui";
import { focusSession, useFocusSession } from "./focusSession";

/**
 * Covers a page the running focus session does not allow, in the page's own rectangle, so the hub
 * bar stays usable. Ending the session is offered only when the session allows an early exit.
 */
export function FocusCover() {
  const t = useT();
  const page = useApp(selectPage);
  const sheet = useApp((state) => state.sheet);
  const reportError = useApp((state) => state.reportError);
  const goBack = useApp((state) => state.goBack);
  const reopen = useApp((state) => state.reopenSession);
  const refused = page?.unopened === "refused";
  const canReturn = useApp(
    (state) => refused && state.sessions.some((session) => session.id === page.returnTo),
  );
  const blocked = useFocusSession((state) => page !== null && state.blocked.has(page.id));
  const over = useFocusSession((state) => state.loaded && !state.status.active);
  const noEarlyExit = useFocusSession((state) => state.status.noEarlyExit);
  const pageId = page?.id;
  useEffect(() => {
    if (refused && over && pageId) reopen(pageId);
  }, [refused, over, pageId, reopen]);
  if (!(blocked || refused) || sheet !== "none") return null;
  return (
    <div
      data-hit=""
      className="absolute inset-0 z-10 grid place-items-center bg-ink/45 p-8 backdrop-blur-xl pointer-events-auto"
    >
      <section
        aria-label={t("focus.title")}
        role="status"
        className="w-full max-w-sm rounded-3xl border border-hair bg-ink/90 p-6 text-center"
      >
        <h1 className="text-xl font-semibold">{t("focus.title")}</h1>
        <p className="mt-2 break-words text-sm leading-relaxed text-paper/70">
          {t("focus.blocked")}
        </p>
        {!noEarlyExit && (
          <div className="mt-5">
            <button
              type="button"
              onClick={() =>
                void focusSession.end().catch((error: unknown) => reportError(appError(error)))
              }
              className={`${primaryButton} w-full py-3`}
            >
              {t("focus.end")}
            </button>
          </div>
        )}
        {canReturn && (
          <button
            type="button"
            onClick={() => void goBack().catch((error: unknown) => reportError(appError(error)))}
            className="mt-3 w-full rounded-full border border-paper/20 px-4 py-3 text-sm text-paper"
          >
            {t("common.back")}
          </button>
        )}
      </section>
    </div>
  );
}
