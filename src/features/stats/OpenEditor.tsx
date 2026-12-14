import { useState } from "react";
import { describeError } from "../../i18n/errors";
import { useT } from "../../i18n/useT";
import { Switch } from "../settings/Switch";
import { formatDuration } from "./format";
import { openPolicyRelaxes, refusesRelaxing, useUsageLock } from "./lock";
import { NO_OPEN_POLICY, OPEN_CHOICES, withControl, type OpenControlKind } from "./openChoices";
import { usageLimits, useUsageControl, type OpenPolicy } from "./policy";

function Choices({
  label,
  values,
  current,
  format,
  onPick,
}: {
  label: string;
  values: readonly number[];
  current: number;
  format: (value: number) => string;
  onPick: (value: number) => void;
}) {
  return (
    <div role="group" aria-label={label} className="flex flex-wrap gap-2 px-4 pb-4">
      {values.map((value) => (
        <button
          key={value}
          type="button"
          aria-pressed={current === value}
          onClick={() => onPick(value)}
          className={`min-h-9 rounded-full px-3.5 text-sm font-medium tabular-nums ${
            current === value ? "bg-accent text-on-accent" : "border border-hair text-paper/75"
          }`}
        >
          {format(value)}
        </button>
      ))}
    </div>
  );
}

/**
 * One site's opt-in open controls: a daily budget of opens, a longest session and a shortest gap
 * between sessions. All three start off. They stay on this device whichever profile is active, and
 * the settings lock refuses loosening them. Closing the site is never affected by any of them.
 */
export function OpenEditor({ host, policy }: { host: string; policy: OpenPolicy | undefined }) {
  const t = useT();
  const phase = useUsageLock((state) => state.status.phase);
  const opensToday = useUsageControl((state) => state.opens[host] ?? 0);
  const [error, setError] = useState("");
  const shown = policy ?? NO_OPEN_POLICY;

  const save = async (next: OpenPolicy) => {
    if (refusesRelaxing(phase) && openPolicyRelaxes(policy, next)) {
      return setError(t("usage.lock.refused"));
    }
    setError("");
    try {
      await usageLimits.setOpenPolicy(host, next);
    } catch (cause) {
      setError(describeError(cause, t));
    }
  };

  const toggle = (kind: OpenControlKind, on: boolean) =>
    void save(withControl(shown, kind, on ? OPEN_CHOICES[kind].initial : null));

  const pick = (kind: OpenControlKind, value: number) => void save(withControl(shown, kind, value));

  const seconds = (value: number) => formatDuration(value, t);
  return (
    <div className="border-t border-hair bg-paper/[0.03]">
      <p className="px-4 pt-4 text-sm font-semibold text-paper/60">{t("usage.opens.title")}</p>
      <p className="px-4 pt-1 pb-1 text-[13px] leading-snug text-paper/50">
        {t("usage.opens.hint")}
      </p>
      <Switch
        label={t("usage.opens.daily")}
        description={t("usage.opens.dailyHint")}
        checked={shown.dailyLimit !== null}
        onChange={(on) => toggle("dailyLimit", on)}
      />
      {shown.dailyLimit !== null && (
        <>
          <Choices
            label={t("usage.opens.daily")}
            values={OPEN_CHOICES.dailyLimit.values}
            current={shown.dailyLimit}
            format={(value) => t("usage.opens.perDay", { value })}
            onPick={(value) => pick("dailyLimit", value)}
          />
          <p className="px-4 pb-3 text-[13px] text-paper/55 tabular-nums">
            {t("usage.opens.today", { value: opensToday, limit: shown.dailyLimit })}
          </p>
        </>
      )}
      <Switch
        label={t("usage.opens.session")}
        description={t("usage.opens.sessionHint")}
        checked={shown.sessionSeconds !== null}
        onChange={(on) => toggle("sessionSeconds", on)}
      />
      {shown.sessionSeconds !== null && (
        <Choices
          label={t("usage.opens.session")}
          values={OPEN_CHOICES.sessionSeconds.values}
          current={shown.sessionSeconds}
          format={seconds}
          onPick={(value) => pick("sessionSeconds", value)}
        />
      )}
      <Switch
        label={t("usage.opens.gap")}
        description={t("usage.opens.gapHint")}
        checked={shown.minimumGapSeconds !== null}
        onChange={(on) => toggle("minimumGapSeconds", on)}
      />
      {shown.minimumGapSeconds !== null && (
        <Choices
          label={t("usage.opens.gap")}
          values={OPEN_CHOICES.minimumGapSeconds.values}
          current={shown.minimumGapSeconds}
          format={seconds}
          onPick={(value) => pick("minimumGapSeconds", value)}
        />
      )}
      <p className="px-4 pb-3 text-[13px] leading-snug text-paper/45">{t("usage.opens.scope")}</p>
      {error && (
        <p role="alert" className="px-4 pb-3 text-sm text-danger">
          {error}
        </p>
      )}
    </div>
  );
}
