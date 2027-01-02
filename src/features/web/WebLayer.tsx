import { useEffect, useRef, useState } from "react";
import { confirmAction } from "../confirm/confirmAction";
import {
  downloads,
  library,
  pageTools,
  siteView,
  type Rect,
  type SiteViewState,
  type SystemLink,
} from "../../shared/ipc";
import { startPageDownloadAfterConfirmation } from "./pageDownloadConfirmation";
import { collectors } from "../collectors/ipc";
import { appError, selectPage, useApp, type SessionAction } from "../../app/store";
import { pageShowing } from "../../app/splash";
import { useT } from "../../i18n/useT";
import { NAVIGATION_REFUSED } from "../../i18n/errors";
import { askHttpConsent } from "./httpConsent";
import { OpeningCover } from "./OpeningCover";
import { PageDownloadDialog } from "./PageDownloadDialog";
import { createHealthScheduler } from "./ruleHealth";
import { usePageMargin } from "./usePageMargin";
import { WARM_DELAY_MS } from "./warm";
import { readRect, useSiteViewRect } from "./useSiteViewRect";
import { observeTitle, quickFavoriteOf, type Watch } from "./unreadWatch";
import { quickAccess } from "../../shared/favorites";
import { advanceTrail } from "./sessions";
import { leftSearchForSite } from "../history/searchVisit";
import { HubBar } from "../hubs/HubBar";
import { OpenCover } from "../stats/OpenCover";
import { PathPauseCover } from "../stats/PathPauseCover";
import { PauseCover } from "../stats/PauseCover";
import { LimitCover } from "../stats/UsageGuard";
import { FavoriteLockCover } from "./FavoriteLockCover";
import { FocusCover } from "../focusSession/FocusCover";
import { contains } from "../tiling/layout";
import { TileLayer } from "../tiling/TileLayer";

import { DashboardLayer } from "../collectors/DashboardLayer";
import { pageInsetsAfterChrome, useDesktopTabStripActive } from "../desktop/tabLayout";
import { titleBarActive } from "../desktop/titleBar";
import { useKeybindings } from "../keybindings/store";
/** How often idle and surplus hidden sessions are swept. */
const SWEEP_MS = 60_000;

/** The least time between two warnings that a pop-up was dropped. */
const POPUP_WARNING_GAP_MS = 30_000;

const SYSTEM_LINK_KIND = {
  mail: "systemLink.kindMail",
  phone: "systemLink.kindPhone",
  sms: "systemLink.kindSms",
} as const;

/** How much of a message body the confirmation shows, in characters. */
const SYSTEM_LINK_PREVIEW_CHARS = 300;

function systemLinkDetails(link: SystemLink): string {
  const body = [...link.body];
  const lines = [link.to.join(", ")];
  if (link.cc.length) lines.push(`Cc: ${link.cc.join(", ")}`);
  if (link.bcc.length) lines.push(`Bcc: ${link.bcc.join(", ")}`);
  if (link.subject) lines.push(link.subject);
  if (body.length) {
    const preview = body.slice(0, SYSTEM_LINK_PREVIEW_CHARS).join("");
    lines.push(body.length > SYSTEM_LINK_PREVIEW_CHARS ? `${preview}…` : preview);
  }
  return lines.filter(Boolean).join("\n");
}

/** True when a focus session refused the open: the session then stays, under the focus cover. */
function refused(id: string, error: unknown): boolean {
  if (error !== NAVIGATION_REFUSED) return false;
  useApp.getState().refuseSession(id);
  return true;
}

const isRefused = (id: string): boolean =>
  useApp.getState().sessions.some((session) => session.id === id && session.unopened === "refused");

/**
 * Does what a session action asks of the native side. A saved layout opens its pages one by one
 * and then puts the right one in front; the pages that did not open are forgotten again, the ones
 * that did stay.
 */
export async function perform(
  action: SessionAction,
  rect: Rect,
  forget: (id: string) => void,
  shouldContinue: () => boolean = () => true,
): Promise<void> {
  switch (action.type) {
    case "activate":
      // A refused session has no page to show yet.
      return isRefused(action.id) ? undefined : siteView.activate(action.id);
    case "adopt":
      return library.adoptBootSession(action.id, action.url, rect).catch((error: unknown) => {
        if (refused(action.id, error)) return;
        forget(action.id);
        throw error;
      });
    case "open":
      return library
        .openSite(action.id, action.url, rect, false, action.favoriteId)
        .catch((error: unknown) => {
          if (refused(action.id, error)) return;
          forget(action.id);
          throw error;
        });
    case "openAll":
    case "preload": {
      const background = action.type === "preload";
      for (const [index, { id, url, favoriteId }] of action.opens.entries()) {
        if (background && !shouldContinue()) {
          action.opens.slice(index).forEach((left) => forget(left.id));
          return;
        }
        try {
          await library.openSite(id, url, rect, background, favoriteId);
        } catch (error) {
          // The other windows still open; a favorite only warmed behind is forgotten.
          if (error === NAVIGATION_REFUSED) {
            if (background) forget(id);
            else refused(id, error);
            continue;
          }
          action.opens.slice(index).forEach((left) => forget(left.id));
          // The pages before it did open, each in front in turn: the shell's front goes back there.
          if (!background && index > 0) await showFront();
          throw error;
        }
        if (background && !shouldContinue()) {
          await siteView.close(id).catch(() => {});
          action.opens.slice(index).forEach((left) => forget(left.id));
          return;
        }
      }
      if (action.type === "openAll" && !isRefused(action.focus))
        return siteView.activate(action.focus);
      return;
    }
  }
}

/** Puts the page the shell shows in front natively, if there is one. */
async function showFront(): Promise<void> {
  const { activeId } = useApp.getState();
  if (activeId !== null) await siteView.activate(activeId).catch(() => {});
}

/**
 * Closes the pages of `action` whose tab the reader closed before they had opened: closing found
 * nothing to close then, and the page would now sit in front with no tab for it.
 */
export async function closeAbandoned(action: SessionAction): Promise<void> {
  const opened = action.type === "open" ? [action] : action.type === "openAll" ? action.opens : [];
  const { sessions } = useApp.getState();
  const abandoned = opened.filter(({ id }) => !sessions.some((session) => session.id === id));
  if (abandoned.length === 0) return;
  await Promise.all(abandoned.map(({ id }) => siteView.close(id).catch(() => {})));
  await showFront();
}

/**
 * Puts the shell's page back in front when `action` finished after a newer one was asked for.
 * Actions run side by side and each brings its own page forward, so a slow one (the start page,
 * when a link from another app opened meanwhile) would cover the page the reader asked for last.
 */
export async function keepNewestInFront(action: SessionAction): Promise<void> {
  if (action.type === "preload" || useApp.getState().action?.nonce === action.nonce) return;
  await showFront();
}

/**
 * Adds every action the store takes to `waiting`, in order. The store holds the newest one alone, so
 * of two asked for before a render (the start page and a link from another app) the first was lost.
 */
export function collectActions(waiting: SessionAction[]): () => void {
  const take = (action: SessionAction | null) => {
    if (action) waiting.push(action);
  };
  take(useApp.getState().action);
  return useApp.subscribe((state, previous) => {
    if (state.action?.nonce !== previous.action?.nonce) take(state.action);
  });
}

/**
 * The page itself. This component only reserves the rectangle the native site view fills and
 * mirrors page state into the store; the web content is drawn by native code underneath. Each
 * session is its own native view; this layer opens, shows and sweeps them.
 */
export function WebLayer() {
  const slot = useRef<HTMLDivElement>(null);
  const profileId = useApp((s) => s.state?.profileId);
  const action = useApp((s) => s.action);
  const showEmpty = useApp((s) => s.activeId === null || s.blankTab);
  const desktop = useApp((s) => s.desktop);
  const tabLayout = useKeybindings((s) => s.tabLayout);
  const stripActive = useDesktopTabStripActive(desktop, tabLayout);
  const opening = useApp((s) => {
    const page = selectPage(s);
    if (page?.unopened) return true;
    return s.error === null && (!pageShowing(page) || page?.failureReason != null);
  });
  /** An error or an unopened address is drawn over whatever the native side still has in front. */
  const held = useApp((s) => {
    const page = selectPage(s);
    return page != null && (page.failureReason !== null || page.unopened !== null);
  });
  const setSessionState = useApp((s) => s.setSessionState);
  const setSessionFailure = useApp((s) => s.setSessionFailure);
  const sessionOpenFailed = useApp((s) => s.sessionOpenFailed);
  const forgetSessions = useApp((s) => s.forgetSessions);
  const openSession = useApp((s) => s.openSession);
  const trimSessions = useApp((s) => s.trimSessions);
  const reportError = useApp((s) => s.reportError);
  const t = useT();
  const translate = useRef(t);
  useEffect(() => {
    translate.current = t;
  }, [t]);
  /** Native events are only announced once, so no action may run before the listeners exist. */
  const [listening, setListening] = useState(false);

  const [pageDownload, setPageDownload] = useState<{
    url: string;
    pageUrl: string;
    pageTitle: string | null;
  } | null>(null);
  const pageDownloadPending = useRef(false);
  const settlePageDownload = (confirmed: boolean) => {
    const request = pageDownload;
    pageDownloadPending.current = false;
    setPageDownload(null);
    if (!request) return;
    void startPageDownloadAfterConfirmation(
      async () => confirmed,
      () =>
        downloads.add([
          {
            url: request.url,
            pageUrl: request.pageUrl,
            pageTitle: request.pageTitle ?? undefined,
          },
        ]),
    ).catch((error: unknown) => reportError(String(error)));
  };
  const bottomMargin = usePageMargin();
  const insets = stripActive
    ? pageInsetsAfterChrome(tabLayout, titleBarActive(), bottomMargin)
    : null;

  useSiteViewRect(slot);

  // Once the page the reader asked for has drawn, the favorites they are most likely to open next
  // start loading behind it. Once per launch, and not before the page has had the network to itself.
  const frontPainted = useApp((s) => selectPage(s)?.painted === true);
  const warmed = useRef(false);
  const warmFavorites = useApp((s) => s.warmFavorites);
  useEffect(() => {
    if (!frontPainted || warmed.current) return;
    warmed.current = true;
    const timer = window.setTimeout(() => void warmFavorites(), WARM_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [frontPainted, warmFavorites]);

  // A blank page over the one in front leaves it alive underneath: tell the native side, so what it
  // plays is handled as that of a page left for another.
  useEffect(() => {
    siteView.setCovered(showEmpty || held).catch(() => {});
  }, [showEmpty, held]);

  const waiting = useRef<SessionAction[]>([]);
  useEffect(() => {
    const actions = waiting.current;
    const stop = collectActions(actions);
    return () => {
      stop();
      actions.length = 0;
    };
  }, []);

  useEffect(() => {
    const element = slot.current;
    if (!listening || !profileId || !action || !element) return;
    for (const next of waiting.current.splice(0)) {
      const preload = next.type === "preload" ? next : null;
      const shouldContinue = preload
        ? () => {
            const current = useApp.getState();
            return (
              !current.profileSwitching &&
              current.state?.profileId === profileId &&
              current.action?.nonce === preload.nonce &&
              preload.opens.every(({ id }) => current.sessions.some((session) => session.id === id))
            );
          }
        : undefined;
      perform(next, readRect(element), sessionOpenFailed, shouldContinue)
        .then(() => closeAbandoned(next))
        .then(() => keepNewestInFront(next))
        .catch((error: unknown) => reportError(appError(error)));
    }
  }, [listening, profileId, action, sessionOpenFailed, reportError]);

  // The person clicked in another window of the layout: it is the one in front now.
  useEffect(() => {
    const unlisten = siteView.onFocus(openSession);
    return () => void unlisten.then((stop) => stop());
  }, [openSession]);
  useEffect(() => {
    const unlisten = collectors.onAlert(() => {
      const { activeId, sessions } = useApp.getState();
      const session = activeId ?? sessions[0]?.id;
      if (session) {
        void siteView.notify(session, "OpenMedia", t("collectors.alert.met")).catch(() => {});
      }
    });
    return () => void unlisten.then((stop) => stop());
  }, [t]);

  useEffect(() => {
    let lastPopupWarning = 0;
    const watches = new Map<string, Watch>();
    /** The last address each session finished loading, to tell when it left a search for a site. */
    const loadedUrls = new Map<string, string>();
    const loadingStates = new Map<string, boolean>();
    const health = createHealthScheduler(
      library.observeRuleHealth,
      () => void useApp.getState().loadSites(),
      (failure) => reportError(String(failure)),
    );
    /** The pages behind each session's page, seeded from the pages saved before a restart. */
    const trails = new Map<string, readonly string[]>();
    const raiseNotification = (page: SiteViewState) => {
      const { activeId, layout, sessions, state } = useApp.getState();
      const onScreen = layout ? contains(layout, page.session) : activeId === page.session;
      const observation = observeTitle(
        watches.get(page.session),
        page.title,
        !onScreen,
        Date.now(),
      );
      watches.set(page.session, observation.watch);
      if (!observation.notify) return;
      const favorites = quickAccess(state?.favorites ?? []);
      const favorite = quickFavoriteOf(sessions, favorites, page.session, useApp.getState().sites);
      if (favorite?.notify) {
        void siteView
          .notify(page.session, favorite.name, translate.current("notify.newActivity"))
          .catch(() => {});
      }
    };
    let lastSaved = "";
    const unlisten = [
      siteView.onState((page) => {
        const wasLoading = loadingStates.get(page.session) ?? true;
        loadingStates.set(page.session, page.loading);
        if (page.loading) health.loadStarted(page.session);
        else if (wasLoading && page.url) health.loadFinished(page.session);
        setSessionState(page);
        raiseNotification(page);
        if (!page.loading && page.url) {
          const previous = loadedUrls.get(page.session) ?? null;
          loadedUrls.set(page.session, page.url);
          const seed =
            useApp.getState().sessions.find((session) => session.id === page.session)
              ?.restoredBack ?? [];
          trails.set(
            page.session,
            advanceTrail(trails.get(page.session) ?? seed, previous, page.url),
          );
          if (leftSearchForSite(previous, page.url)) useApp.getState().recordVisit(page.url);
        }
        const visible = useApp.getState().activeId === page.session;
        const saved = `${page.url}\n${(trails.get(page.session) ?? []).join("\n")}`;
        if (visible && !page.loading && page.url && saved !== lastSaved) {
          lastSaved = saved;
          void library.setLastUrl(page.url, [...(trails.get(page.session) ?? [])]).catch(() => {});
        }
      }),
      siteView.onClosed((session) => {
        watches.delete(session);
        loadingStates.delete(session);
        health.closed(session);
        loadedUrls.delete(session);
        trails.delete(session);
        forgetSessions([session]);
      }),
      siteView.onMemoryWarning(() => trimSessions("memory")),
      siteView.onDownloadRequested((request) => {
        if (!/^https?:/i.test(request.url)) {
          reportError(translate.current("downloads.madeInPage"));
          return;
        }
        if (pageDownloadPending.current) return;
        pageDownloadPending.current = true;
        setPageDownload(request);
      }),
      siteView.onError(reportError),
      siteView.onSessionError((error) => {
        setSessionFailure(error.session, error.reason, error.url);
      }),
      siteView.onPopupBlocked((host) => {
        // An ad script retries every tap: say it once in a while, not on every attempt.
        const at = Date.now();
        if (at - lastPopupWarning < POPUP_WARNING_GAP_MS) return;
        lastPopupWarning = at;
        reportError(translate.current("web.popupBlocked", { host }));
      }),
      siteView.onHttpRequest((request) => void askHttpConsent(request, translate.current)),
      siteView.onSystemLink(({ site, url }) => {
        void (async () => {
          try {
            const link = await library.systemLinkPrompt(site, url);
            if (!link) return;
            const kind = translate.current(SYSTEM_LINK_KIND[link.kind]);
            const details = systemLinkDetails(link);
            const open = await confirmAction(
              translate.current("systemLink.confirm", { site, kind, details }),
              {
                confirmLabel: translate.current("qr.open"),
                cancelLabel: translate.current("common.cancel"),
              },
            );
            if (!open) return;
            await library.systemLinkOpen(site, url);
          } catch (error) {
            reportError(appError(error));
          }
        })();
      }),
      siteView.onNotificationTap(openSession),
      siteView.onPermissionDecision((decision) => {
        if (useApp.getState().activeId !== decision.session) return;
        void pageTools
          .setPermission(decision.site, decision.kind, decision.allowed)
          .catch(() => {});
      }),
    ];
    const sweep = window.setInterval(() => trimSessions("routine"), SWEEP_MS);
    let cancelled = false;
    void Promise.all(unlisten).then(() => {
      if (!cancelled) setListening(true);
    });
    return () => {
      cancelled = true;
      window.clearInterval(sweep);
      health.clear();
      void Promise.all(unlisten).then((fns) => fns.forEach((fn) => fn()));
    };
  }, [setSessionState, setSessionFailure, forgetSessions, trimSessions, openSession, reportError]);

  return (
    <>
      {showEmpty && (
        <div
          data-hit=""
          className="fixed inset-0 grid place-items-center bg-ink p-10 text-center text-paper/60"
        >
          <p className="max-w-60 text-sm leading-relaxed">{t("web.emptyHint")}</p>
        </div>
      )}
      <div
        className={`pointer-events-none fixed flex flex-col ${insets ? "" : "inset-x-0 top-[var(--safe-top)]"}`}
        style={
          insets
            ? { left: insets.left, top: insets.top, right: insets.right, bottom: insets.bottom }
            : { bottom: bottomMargin }
        }
      >
        <HubBar />
        <div ref={slot} className="relative min-h-0 flex-1">
          {opening && <OpeningCover />}
          <TileLayer slot={slot} />
          <DashboardLayer />
          <LimitCover />
          <FavoriteLockCover />
          <FocusCover />
          <PauseCover />
          <OpenCover />
          <PathPauseCover />
        </div>
      </div>
      {pageDownload && <PageDownloadDialog url={pageDownload.url} onAnswer={settlePageDownload} />}
      <div
        aria-hidden="true"
        style={{ height: bottomMargin }}
        className="fixed inset-x-0 bottom-0 bg-ink"
      />
      <div className="fixed inset-x-0 top-0 h-[var(--safe-top)] bg-ink" />
    </>
  );
}
