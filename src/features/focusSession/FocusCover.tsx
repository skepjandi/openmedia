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
  const blocked = useFocusSession((state) => page !== null && state.blocked.has(page.id));
  const noEarlyExit = useFocusSession((state) => state.status.noEarlyExit);
  if (!blocked || sheet !== "none") return null;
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
      </section>
    </div>
  );
}
