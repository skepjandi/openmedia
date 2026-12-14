import { useEffect, useRef, useState } from "react";
import { selectPage, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { primaryButton, quietButton } from "../settings/ui";
import { closesSite } from "./policy";
import {
  escalatedPauseDelay,
  needsPause,
  pauseCanContinue,
  pauseDelayFor,
  pauseDone,
  usePauseCover,
} from "./pause";
import { nameForHost, SiteBadge, useFavorites } from "./SiteBadge";
import { useLimitBlock } from "./UsageGuard";

const MARK_MS = 5_000;
const TICK_MS = 250;

function useVisible(): boolean {
  const [visible, setVisible] = useState(() => document.visibilityState === "visible");
  useEffect(() => {
    const update = () => setVisible(document.visibilityState === "visible");
    document.addEventListener("visibilitychange", update);
    return () => document.removeEventListener("visibilitychange", update);
  }, []);
  return visible;
}

interface PauseScreenProps {
  host: string;
  delaySeconds: number;
  askIntention: boolean;
  onContinue: () => void;
  onClose: () => void;
}

/** A breathing circle and a countdown. Close is always there; Continue unlocks after the delay. */
function PauseScreen({ host, delaySeconds, askIntention, onContinue, onClose }: PauseScreenProps) {
  const t = useT();
  const favorites = useFavorites();
  const name = nameForHost(host, favorites);
  const [shown, setShown] = useState(0);
  const [intention, setIntention] = useState("");
  useEffect(() => {
    const startedAt = Date.now();
    const timer = window.setInterval(() => setShown((Date.now() - startedAt) / 1000), TICK_MS);
    return () => window.clearInterval(timer);
  }, []);
  const done = pauseDone(delaySeconds, shown);
  const left = Math.max(0, Math.ceil(delaySeconds - shown));
  const canContinue = pauseCanContinue(delaySeconds, shown, intention, askIntention);
  return (
    <div
      data-hit=""
      className="absolute inset-0 z-10 grid place-items-center bg-ink/60 p-8 backdrop-blur-xl pointer-events-auto"
    >
      <section
        aria-label={t("pause.label", { name })}
        className="w-full max-w-sm rounded-3xl border border-hair bg-ink/90 p-6 text-center"
      >
        <div className="flex justify-center">
          <SiteBadge host={host} name={name} />
        </div>
        <div aria-hidden="true" className="my-6 grid place-items-center">
          <div className="pause-breath grid h-28 w-28 place-items-center rounded-full bg-accent/25">
            <span className="text-3xl font-semibold tabular-nums">{done ? "" : left}</span>
          </div>
        </div>
        <h1 className="text-xl font-semibold">{t("pause.title")}</h1>
        <p role="status" className="mt-2 text-sm leading-relaxed text-paper/70">
          {done ? t("pause.ready", { name }) : t("pause.breathe", { name })}
        </p>
        {askIntention && (
          <input
            aria-label={t("usage.pauseIntentions")}
            placeholder={t("usage.pauseIntentions")}
            className="mt-4 w-full rounded-xl border border-hair bg-paper/[0.04] px-3 py-2 text-start"
            value={intention}
            onChange={(event) => setIntention(event.target.value)}
          />
        )}
        <div className="mt-5 flex flex-col gap-2">
          <button
            type="button"
            disabled={!canContinue}
            onClick={onContinue}
            className={`${primaryButton} py-3 disabled:opacity-40`}
          >
            {done ? t("pause.continue") : t("pause.continueIn", { value: left })}
          </button>
          <button type="button" onClick={onClose} className={`${quietButton} py-3`}>
            {t("pause.close")}
          </button>
        </div>
      </section>
    </div>
  );
}

/**
 * The optional pause before a site opens. It appears when a session with a pause delay is opened,
 * or comes back in front after being away, never while the same session stays in front. It covers
 * the page's own rectangle only, so the page keeps loading behind it, the hub bar and the fan stay
 * usable, and Close is always one tap away.
 */
export function PauseCover() {
  const t = useT();
  const { control, isPro, host, lock } = useLimitBlock();
  const page = useApp(selectPage);
  const sheet = useApp((state) => state.sheet);
  const onboarding = useApp((state) => state.onboardingOpen);
  const closeSession = useApp((state) => state.closeSession);
  const visible = useVisible();
  const paused = usePauseCover((state) => state.sessionId);
  const lastInFront = useRef(new Map<string, number>());
  const [resumes, setResumes] = useState<Record<string, number>>({});
  const options = control.limits.pauseOptions;
  const baseDelay = host && isPro && control.ready ? pauseDelayFor(control.limits, host) : null;
  const delay =
    baseDelay === null || !options.escalatingDelay || !page
      ? baseDelay
      : escalatedPauseDelay(baseDelay, resumes[page.id] ?? 0);
  const closed = closesSite(lock);
  const latest = useRef({ delay, closed });
  useEffect(() => {
    latest.current = { delay, closed };
  });
  const front =
    page && isPro && control.ready && sheet === "none" && !onboarding && visible ? page.id : null;

  useEffect(() => {
    if (front === null) return;
    const seen = lastInFront.current;
    if (usePauseCover.getState().sessionId !== front) {
      const asks =
        latest.current.delay !== null &&
        !latest.current.closed &&
        needsPause(seen.get(front) ?? null, Date.now());
      usePauseCover.setState({ sessionId: asks ? front : null });
    }
    const mark = () => seen.set(front, Date.now());
    mark();
    const timer = window.setInterval(mark, MARK_MS);
    return () => {
      mark();
      window.clearInterval(timer);
    };
  }, [front]);

  useEffect(() => {
    if (paused !== null && baseDelay === null) usePauseCover.setState({ sessionId: null });
  }, [paused, baseDelay]);

  if (!page || !host || delay === null || closed || front !== page.id) return null;
  if (paused !== page.id) {
    if (!options.repause) return null;
    return (
      <button
        type="button"
        data-hit=""
        onClick={() => usePauseCover.setState({ sessionId: page.id })}
        className="absolute bottom-4 end-4 z-10 rounded-full border border-hair bg-ink/85 px-4 py-2 text-sm text-paper shadow-lg"
      >
        {t("usage.pauseScreenTitle")}
      </button>
    );
  }
  return (
    <PauseScreen
      key={page.id}
      host={host}
      delaySeconds={delay}
      askIntention={options.intentions}
      onContinue={() => {
        if (options.escalatingDelay)
          setResumes((current) => ({ ...current, [page.id]: (current[page.id] ?? 0) + 1 }));
        usePauseCover.setState({ sessionId: null });
      }}
      onClose={() => {
        usePauseCover.setState({ sessionId: null });
        setResumes((current) =>
          Object.fromEntries(
            Object.entries(current).filter(([sessionId]) => sessionId !== page.id),
          ),
        );
        lastInFront.current.delete(page.id);
        closeSession(page.id);
      }}
    />
  );
}
