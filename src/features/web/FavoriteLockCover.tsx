import { useCallback, useEffect, useState } from "react";
import { appError, selectPage, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { favoriteLock } from "../../shared/ipc";
import { primaryButton } from "../settings/ui";

interface LockState {
  session: string;
  locked: boolean;
}

/**
 * Covers a locked favorite until the owner check passes. Rust shields the native view as well, so
 * the switcher shows nothing; this cover keeps the page's pixels out of the window. Until Rust
 * answers for this session, the page stays covered: a locked page never shows before its check.
 */
export function FavoriteLockCover() {
  const session = useApp(selectPage)?.id ?? null;
  const reportError = useApp((state) => state.reportError);
  const t = useT();
  const [lock, setLock] = useState<LockState | null>(null);

  const refresh = useCallback(() => {
    if (session === null) return;
    favoriteLock
      .status(session)
      .then((locked) => setLock({ session, locked }))
      .catch((error: unknown) => reportError(appError(error)));
  }, [session, reportError]);

  useEffect(() => {
    refresh();
  }, [refresh]);

  useEffect(() => {
    const onVisibility = () => {
      if (document.visibilityState === "hidden") {
        favoriteLock.leave().catch((error: unknown) => reportError(appError(error)));
        return;
      }
      favoriteLock
        .resume()
        .then(() => refresh())
        .catch((error: unknown) => reportError(appError(error)));
    };
    document.addEventListener("visibilitychange", onVisibility);
    return () => document.removeEventListener("visibilitychange", onVisibility);
  }, [refresh, reportError]);

  const unlock = () => {
    if (session === null) return;
    favoriteLock
      .unlock(session, t("favoriteLock.unlockReason"))
      .then((unlocked) => {
        if (unlocked) setLock({ session, locked: false });
      })
      .catch((error: unknown) => reportError(appError(error)));
  };

  if (session === null || (lock?.session === session && !lock.locked)) return null;
  return (
    <div
      data-hit=""
      className="absolute inset-0 z-10 grid place-items-center bg-ink/45 p-8 backdrop-blur-xl pointer-events-auto"
    >
      <section
        aria-label={t("favoriteLock.label")}
        role="status"
        className="w-full max-w-sm rounded-3xl border border-hair bg-ink/90 p-6 text-center"
      >
        <h1 className="text-xl font-semibold">{t("favoriteLock.title")}</h1>
        <p className="mt-2 text-sm leading-relaxed text-paper/70">{t("favoriteLock.body")}</p>
        <div className="mt-5">
          <button type="button" onClick={unlock} className={`${primaryButton} w-full py-3`}>
            {t("favoriteLock.unlock")}
          </button>
        </div>
      </section>
    </div>
  );
}
