import { useEffect, useState } from "react";
import { appError, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import type { FocusStatus } from "../../shared/ipc";
import { formatDuration } from "../stats/format";
import { Switch } from "../settings/Switch";
import { field, primaryButton, quietButton } from "../settings/ui";
import {
  MAX_MINUTES,
  MAX_SITES,
  MIN_MINUTES,
  durationSeconds,
  focusSession,
  parseSites,
  remainingAt,
  useFocusSession,
  validMinutes,
} from "./focusSession";

const PRESET_MINUTES = [25, 50, 90];
const TICK_MS = 30_000;

function useRemaining(status: FocusStatus, readAt: number): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!status.active) return;
    const timer = window.setInterval(() => setNow(Date.now()), TICK_MS);
    return () => window.clearInterval(timer);
  }, [status.active]);
  return remainingAt(status, readAt, Math.max(now, readAt));
}

/**
 * The focus session card in Limits: start a timed session that allows only the listed sites,
 * optionally with no early exit, or see the running one and end it when that is allowed. Rust
 * holds the state and enforces it; this only shows it and sends the request.
 */
export function FocusSection() {
  const t = useT();
  const status = useFocusSession((state) => state.status);
  const readAt = useFocusSession((state) => state.readAt);
  const reportError = useApp((state) => state.reportError);
  const [busy, setBusy] = useState(false);
  const [minutes, setMinutes] = useState(PRESET_MINUTES[0]);
  const [sitesText, setSitesText] = useState("");
  const [noEarlyExit, setNoEarlyExit] = useState(false);
  const remaining = useRemaining(status, readAt);

  const sites = parseSites(sitesText);
  const startable = validMinutes(minutes) && sites.length > 0 && sites.length <= MAX_SITES;

  const run = async (action: () => Promise<unknown>) => {
    setBusy(true);
    try {
      await action();
    } catch (error) {
      reportError(appError(error));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section
      aria-label={t("focus.title")}
      className="rounded-2xl border border-hair bg-paper/[0.04] p-4"
    >
      <h2 className="text-base font-semibold">{t("focus.title")}</h2>
      <p className="mt-1 text-sm leading-relaxed text-paper/60">{t("focus.intro")}</p>

      {status.active ? (
        <div className="mt-3 space-y-3">
          <p role="status" className="text-sm font-medium">
            {t("focus.remaining", { time: formatDuration(remaining, t) })}
          </p>
          <p className="text-sm text-paper/60">{status.allowedSites.join(", ")}</p>
          {status.noEarlyExit ? (
            <p className="text-sm text-paper/60">{t("focus.locked")}</p>
          ) : (
            <button
              type="button"
              disabled={busy}
              onClick={() => void run(focusSession.end)}
              className={quietButton}
            >
              {t("focus.end")}
            </button>
          )}
        </div>
      ) : (
        <div className="mt-3 space-y-3">
          <fieldset className="flex flex-wrap items-end gap-2">
            <legend className="sr-only">{t("focus.minutes")}</legend>
            {PRESET_MINUTES.map((preset) => (
              <button
                key={preset}
                type="button"
                aria-pressed={minutes === preset}
                onClick={() => setMinutes(preset)}
                className={quietButton}
              >
                {t("focus.preset", { minutes: preset })}
              </button>
            ))}
            <label className="flex items-center gap-2 text-sm">
              <span className="text-paper/70">{t("focus.minutes")}</span>
              <input
                type="number"
                min={MIN_MINUTES}
                max={MAX_MINUTES}
                step={1}
                value={Number.isNaN(minutes) ? "" : minutes}
                onChange={(event) => setMinutes(event.currentTarget.valueAsNumber)}
                className={`${field} w-24`}
              />
            </label>
          </fieldset>

          <label className="block">
            <span className="text-sm text-paper/70">{t("focus.sites")}</span>
            <input
              type="text"
              value={sitesText}
              onChange={(event) => setSitesText(event.currentTarget.value)}
              className={`${field} mt-1`}
              aria-describedby="focus-sites-hint"
            />
            <span id="focus-sites-hint" className="mt-1 block text-xs text-paper/50">
              {t("focus.sitesHint")}
            </span>
          </label>

          <Switch
            label={t("focus.noEarlyExit")}
            description={t("focus.noEarlyExitNote")}
            checked={noEarlyExit}
            onChange={setNoEarlyExit}
            disabled={busy}
          />

          <button
            type="button"
            disabled={busy || !startable}
            onClick={() =>
              void run(() =>
                focusSession.start({
                  durationSeconds: durationSeconds(minutes),
                  allowedSites: sites,
                  noEarlyExit,
                }),
              )
            }
            className={primaryButton}
          >
            {t("focus.start")}
          </button>
        </div>
      )}
    </section>
  );
}
