import { useEffect, useState } from "react";
import { appError, selectPage, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { useEntitlementStore } from "../paywall/store";
import { primaryButton, quietButton } from "../settings/ui";
import { formatDuration, localDay } from "./format";
import {
  NO_OPENS,
  forgetSession,
  setOpenBlock,
  stepOpens,
  useOpenControl,
  type OpenBlockInfo,
  type OpenTracker,
} from "./opens";
import { usePauseCover } from "./pause";
import {
  closesSite,
  openPolicyFor,
  pageLock,
  usageLimits,
  useUsageControl,
  type OpenDecision,
} from "./policy";
import { usageTargetOf } from "./section";
import { nameForHost, SiteBadge, useFavorites } from "./SiteBadge";
import { openLimits } from "./view";

const TICK_MS = 1_000;

function blockOf(decision: OpenDecision, host: string, day: string): OpenBlockInfo | null {
  if (decision.allowed || decision.blockedBy === null) return null;
  return {
    host,
    reason: decision.blockedBy,
    day,
    until: decision.blockedBy === "minimumGap" ? Date.now() + decision.waitSeconds * 1000 : null,
    opens: decision.opensToday,
  };
}

/**
 * Asks Rust to judge and count one open, then puts the cover up when it was refused. A failure
 * leaves the site open: these controls are self-management, so an error never shuts a page.
 */
async function judgeOpen(sessionId: string, host: string, day: string): Promise<void> {
  const app = useApp.getState();
  try {
    const decision = await usageLimits.beginOpen(day, host);
    const alive = useApp.getState().sessions.some((session) => session.id === sessionId);
    const block = blockOf(decision, host, day);
    if (alive && block !== null) setOpenBlock(sessionId, block);
    if (useUsageControl.getState().day === day) {
      useUsageControl.setState({ opens: await usageLimits.opensOn(day) });
    }
  } catch (error) {
    app.reportError(appError(error));
  }
}

/**
 * Watches which page is in front and applies the open controls; see `opens.ts` for what counts as
 * an open and when a session ends. It renders nothing and only ever raises a cover over the page's
 * own rectangle, so closing the page and every shell control stay available.
 */
function useOpenDriver(): void {
  useEffect(() => {
    let tracker: OpenTracker = NO_OPENS;
    const step = () => {
      const app = useApp.getState();
      const control = useUsageControl.getState();
      const isPro = useEntitlementStore.getState().status === "pro";
      const live = new Set(app.sessions.map((session) => session.id));
      for (const id of Object.keys(tracker.stretches)) {
        if (!live.has(id)) tracker = forgetSession(tracker, id);
      }
      for (const id of Object.keys(useOpenControl.getState().blocks)) {
        if (!live.has(id)) setOpenBlock(id, null);
      }
      const page = selectPage(app);
      const target = page ? usageTargetOf(page.url ?? page.openedUrl, page.scope) : null;
      const visible = document.visibilityState === "visible" && app.sheet === "none";
      const closed =
        target !== null &&
        closesSite(pageLock(control.limits, control.seconds, control.sectionSeconds, target));
      const inFront =
        page && target && isPro && control.ready && !app.onboardingOpen && visible && !closed;
      const now = Date.now();
      const day = localDay(new Date(now));
      const blocks = useOpenControl.getState().blocks;
      const result = stepOpens(tracker, {
        now,
        day,
        front: inFront ? { sessionId: page.id, host: target.host } : null,
        counting: inFront ? usePauseCover.getState().sessionId !== page.id : false,
        policies: control.limits.openPolicies,
        blocks,
      });
      tracker = result.tracker;
      if (!inFront) return;
      if (result.clearBlock) setOpenBlock(page.id, null);
      if (result.request) void judgeOpen(page.id, target.host, day);
      if (result.sessionOver) {
        setOpenBlock(page.id, {
          host: target.host,
          reason: "sessionOver",
          day,
          until: null,
          opens: control.opens[target.host] ?? 0,
        });
      }
    };
    step();
    const timer = window.setInterval(step, TICK_MS);
    const unsubscribe = useApp.subscribe(step);
    document.addEventListener("visibilitychange", step);
    return () => {
      window.clearInterval(timer);
      unsubscribe();
      document.removeEventListener("visibilitychange", step);
    };
  }, []);
}

/** The time left in a gap block, counted down while it is on screen. */
function Countdown({ until, children }: { until: number; children: (wait: string) => string }) {
  const t = useT();
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), TICK_MS);
    return () => window.clearInterval(timer);
  }, []);
  return <>{children(formatDuration(Math.max(1, Math.ceil((until - now) / 1000)), t))}</>;
}

/**
 * The cover for a refused open or a finished session. It covers the page's rectangle only, so the
 * page keeps loading behind it and the hub bar and the fan stay usable. Closing the site is always
 * available, whatever the settings lock says: the lock only stops loosening a control.
 */
export function OpenCover() {
  useOpenDriver();
  const t = useT();
  const favorites = useFavorites();
  const page = useApp(selectPage);
  const sheet = useApp((state) => state.sheet);
  const openSheet = useApp((state) => state.openSheet);
  const closeSession = useApp((state) => state.closeSession);
  const block = useOpenControl((state) => (page ? state.blocks[page.id] : undefined));
  const policies = useUsageControl((state) => state.limits.openPolicies);
  if (!page || !block || sheet !== "none") return null;
  const name = nameForHost(block.host, favorites);
  const policy = openPolicyFor(policies, block.host);
  const title =
    block.reason === "dailyLimit"
      ? t("usage.opens.dailyTitle")
      : block.reason === "minimumGap"
        ? t("usage.opens.gapTitle")
        : t("usage.opens.sessionTitle");
  const text =
    block.reason === "dailyLimit"
      ? t("usage.opens.dailyNotice", { name, limit: policy?.dailyLimit ?? block.opens })
      : block.reason === "sessionOver"
        ? t("usage.opens.sessionNotice", {
            name,
            value: formatDuration(policy?.sessionSeconds ?? 0, t),
          })
        : null;
  return (
    <div
      data-hit=""
      className="absolute inset-0 z-10 grid place-items-center bg-ink/45 p-8 backdrop-blur-xl pointer-events-auto"
    >
      <section
        aria-label={t("usage.opens.coverLabel")}
        role="status"
        className="w-full max-w-sm rounded-3xl border border-hair bg-ink/90 p-6 text-center"
      >
        <div className="flex justify-center">
          <SiteBadge host={block.host} name={name} />
        </div>
        <h1 className="mt-4 text-xl font-semibold">{title}</h1>
        <p className="mt-2 break-words text-sm leading-relaxed text-paper/70">
          {text ?? (
            <Countdown until={block.until ?? 0}>
              {(wait) =>
                t("usage.opens.gapNotice", {
                  name,
                  gap: formatDuration(policy?.minimumGapSeconds ?? 0, t),
                  wait,
                })
              }
            </Countdown>
          )}
        </p>
        <div className="mt-5 flex flex-col gap-2">
          <button
            type="button"
            onClick={() => {
              setOpenBlock(page.id, null);
              closeSession(page.id);
            }}
            className={`${primaryButton} py-3`}
          >
            {t("pause.close")}
          </button>
          <button
            type="button"
            onClick={() => openLimits(block.host)}
            className={`${quietButton} py-3`}
          >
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
