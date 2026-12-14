import { useState } from "react";
import { selectPage, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { primaryButton, quietButton } from "../settings/ui";
import { formatDuration } from "./format";
import { useOpenControl } from "./opens";
import { usePauseCover } from "./pause";
import { pathPauseFor, type PathPause } from "./pathSections";
import { closesSite } from "./policy";
import { nameForHost, SiteBadge, useFavorites } from "./SiteBadge";
import { useLimitBlock } from "./UsageGuard";
import { openLimits } from "./view";

/** The pause the page in front is under, when it is in a section that used its allowance. */
function usePathPause(): { host: string; pause: PathPause; sessionId: string; day: string } | null {
  const { control, isPro, host, lock } = useLimitBlock();
  const page = useApp(selectPage);
  const sheet = useApp((state) => state.sheet);
  const covered = useOpenControl((state) => (page ? page.id in state.blocks : false));
  const paused = usePauseCover((state) => state.sessionId);
  if (!page?.url || !host || !isPro || !control.ready || sheet !== "none") return null;
  if (closesSite(lock) || covered || paused === page.id) return null;
  const pause = pathPauseFor(control.limits.pathSections, control.pathSeconds, host, page.url);
  return pause && { host, pause, sessionId: page.id, day: control.day };
}

/**
 * Covers the pages of one section of a site when its daily allowance is used up. Only that section
 * is covered: the rest of the site, and the site's own limits, are untouched. The cover offers a
 * way out to a page of the same site and always offers closing the site, whatever the settings
 * lock says; when no safe way out can be built, it gives way to a notice instead of trapping the
 * reader. It sits in the page's rectangle, so the page keeps loading and the shell stays usable.
 */
export function PathPauseCover() {
  const t = useT();
  const favorites = useFavorites();
  const state = usePathPause();
  const closeSession = useApp((store) => store.closeSession);
  const leavePage = useApp((store) => store.leavePage);
  const openSheet = useApp((store) => store.openSheet);
  const [dismissed, setDismissed] = useState<string | null>(null);
  if (!state) return null;
  const { host, pause, sessionId, day } = state;
  const name = nameForHost(host, favorites);
  const { glob, allowanceSeconds, exit } = pause.match.section;
  const used = formatDuration(allowanceSeconds, t);
  if (pause.exitUrl === null) {
    const key = `${sessionId}${glob}${day}`;
    if (dismissed === key) return null;
    return (
      <div
        data-hit=""
        role="status"
        className="absolute inset-x-3 bottom-3 z-10 rounded-2xl border border-hair bg-ink/90 p-4 text-sm pointer-events-auto"
      >
        <p className="break-words leading-relaxed text-paper/75">
          {t("usage.paths.unsafe", { section: glob, name })}
        </p>
        <button type="button" onClick={() => setDismissed(key)} className={`${quietButton} mt-3`}>
          {t("usage.dismiss")}
        </button>
      </div>
    );
  }
  const where = exit === null || exit === "/" ? t("usage.paths.siteHome") : exit;
  const exitUrl = pause.exitUrl;
  return (
    <div
      data-hit=""
      className="absolute inset-0 z-10 grid place-items-center bg-ink/45 p-8 backdrop-blur-xl pointer-events-auto"
    >
      <section
        aria-label={t("usage.paths.coverLabel")}
        role="status"
        className="w-full max-w-sm rounded-3xl border border-hair bg-ink/90 p-6 text-center"
      >
        <div className="flex justify-center">
          <SiteBadge host={host} name={name} />
        </div>
        <h1 className="mt-4 text-xl font-semibold">{t("usage.paths.coverTitle")}</h1>
        <p className="mt-2 break-words text-sm leading-relaxed text-paper/70">
          {t("usage.paths.notice", { section: glob, name, value: used })}
        </p>
        <div className="mt-5 flex flex-col gap-2">
          <button
            type="button"
            onClick={() => leavePage(exitUrl)}
            className={`${primaryButton} py-3`}
          >
            {t("usage.paths.leave", { where })}
          </button>
          <button
            type="button"
            onClick={() => closeSession(sessionId)}
            className={`${quietButton} py-3`}
          >
            {t("pause.close")}
          </button>
          <button type="button" onClick={() => openLimits(host)} className={`${quietButton} py-3`}>
            {t("usage.adjust")}
          </button>
          <button
            type="button"
            onClick={() => openSheet("stats")}
            className={`${quietButton} py-3`}
          >
            {t("usage.seeUsage")}
          </button>
        </div>
      </section>
    </div>
  );
}
