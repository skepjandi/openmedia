import { useState, type SubmitEvent } from "react";
import { describeError } from "../../i18n/errors";
import { useT } from "../../i18n/useT";
import { field, primaryButton, quietButton } from "../settings/ui";
import { formatDuration } from "./format";
import { refusesRelaxing, useUsageLock } from "./lock";
import type { PathSection } from "./pathSections";
import { usageLimits, useUsageControl } from "./policy";

/** Allowances a section offers, in seconds; the first is what a new section starts with. */
export const PATH_ALLOWANCES = [900, 300, 600, 1800, 3600];
/** Globs offered with one tap; the field takes any other. */
export const PATH_SUGGESTIONS = ["/reels/**", "/shorts/**"];

/** Whether the change lets a section run longer, or drops it: what the settings lock refuses. */
export const pathRelaxes = (old: PathSection | undefined, next: PathSection | null): boolean =>
  old !== undefined && (next === null || next.allowanceSeconds > old.allowanceSeconds);

function Row({ host, section }: { host: string; section: PathSection }) {
  const t = useT();
  const phase = useUsageLock((state) => state.status.phase);
  const spent = useUsageControl((state) => state.pathSeconds[host]?.[section.glob] ?? 0);
  const [exit, setExit] = useState(section.exit ?? "");
  const [error, setError] = useState("");

  const save = async (next: Pick<PathSection, "allowanceSeconds" | "exit">) => {
    const candidate = { ...section, ...next };
    if (refusesRelaxing(phase) && pathRelaxes(section, candidate)) {
      return setError(t("usage.lock.refused"));
    }
    setError("");
    try {
      await usageLimits.setPathSection(host, { glob: section.glob, ...next });
    } catch (cause) {
      setError(describeError(cause, t));
    }
  };

  const remove = async () => {
    if (refusesRelaxing(phase)) return setError(t("usage.lock.refused"));
    setError("");
    try {
      await usageLimits.removePathSection(host, section.glob);
    } catch (cause) {
      setError(describeError(cause, t));
    }
  };

  const commitExit = () => {
    const next = exit.trim() === "" ? null : exit.trim();
    if (next !== section.exit)
      void save({ allowanceSeconds: section.allowanceSeconds, exit: next });
  };

  return (
    <li className="border-t border-hair px-4 py-3">
      <div className="flex items-center gap-3">
        <code dir="ltr" className="min-w-0 flex-1 truncate text-sm text-paper/85">
          {section.glob}
        </code>
        <span className="text-xs tabular-nums text-paper/55">
          {t("usage.paths.today", {
            value: formatDuration(Math.floor(spent), t),
            limit: formatDuration(section.allowanceSeconds, t),
          })}
        </span>
      </div>
      <div
        role="group"
        aria-label={t("usage.paths.allowance")}
        className="mt-2 flex flex-wrap gap-2"
      >
        {[...new Set([...PATH_ALLOWANCES, section.allowanceSeconds])]
          .sort((a, b) => a - b)
          .map((seconds) => (
            <button
              key={seconds}
              type="button"
              aria-pressed={section.allowanceSeconds === seconds}
              onClick={() => void save({ allowanceSeconds: seconds, exit: section.exit })}
              className={`min-h-9 rounded-full px-3.5 text-sm font-medium tabular-nums ${
                section.allowanceSeconds === seconds
                  ? "bg-accent text-on-accent"
                  : "border border-hair text-paper/75"
              }`}
            >
              {formatDuration(seconds, t)}
            </button>
          ))}
      </div>
      <label className="mt-3 block text-sm text-paper/60">
        {t("usage.paths.exit")}
        <input
          type="text"
          value={exit}
          onChange={(event) => setExit(event.target.value)}
          onBlur={commitExit}
          placeholder="/"
          autoCapitalize="none"
          autoCorrect="off"
          spellCheck={false}
          dir="ltr"
          className={`${field} mt-1 text-start`}
        />
      </label>
      <button type="button" onClick={() => void remove()} className={`${quietButton} mt-3`}>
        {t("usage.paths.remove")}
      </button>
      {error && (
        <p role="alert" className="mt-2 text-sm text-danger">
          {error}
        </p>
      )}
    </li>
  );
}

/**
 * One site's section pauses: a path glob such as `/reels/**` with a daily allowance. Reaching it
 * pauses that section only. Off per section by removing it; the site's own limits are separate.
 */
export function PathSectionEditor({ host, sections }: { host: string; sections: PathSection[] }) {
  const t = useT();
  const [value, setValue] = useState("");
  const [error, setError] = useState("");

  const add = async (glob: string) => {
    setError("");
    try {
      await usageLimits.setPathSection(host, {
        glob: glob.trim(),
        allowanceSeconds: PATH_ALLOWANCES[0],
        exit: null,
      });
      setValue("");
    } catch (cause) {
      setError(describeError(cause, t));
    }
  };

  const submit = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    void add(value);
  };

  const missing = PATH_SUGGESTIONS.filter(
    (glob) => !sections.some((section) => section.glob === glob),
  );
  return (
    <div className="border-t border-hair bg-paper/[0.03]">
      <p className="px-4 pt-4 text-sm font-semibold text-paper/60">{t("usage.paths.title")}</p>
      <p className="px-4 pt-1 pb-3 text-[13px] leading-snug text-paper/50">
        {t("usage.paths.hint")}
      </p>
      {sections.length > 0 && (
        <ul>
          {sections.map((section) => (
            <Row key={section.glob} host={host} section={section} />
          ))}
        </ul>
      )}
      <form onSubmit={submit} className="flex items-start gap-2 border-t border-hair px-4 py-3">
        <input
          aria-label={t("usage.paths.glob")}
          type="text"
          value={value}
          onChange={(event) => {
            setValue(event.target.value);
            setError("");
          }}
          placeholder="/reels/**"
          autoCapitalize="none"
          autoCorrect="off"
          spellCheck={false}
          dir="ltr"
          className={`${field} text-start`}
        />
        <button type="submit" className={`${primaryButton} h-[46px] shrink-0`}>
          {t("usage.add")}
        </button>
      </form>
      {missing.length > 0 && (
        <div className="flex flex-wrap gap-2 px-4 pb-3">
          {missing.map((glob) => (
            <button
              key={glob}
              type="button"
              onClick={() => void add(glob)}
              className="rounded-full border border-hair px-3.5 py-1.5 text-sm text-paper/85 active:bg-paper/[0.08]"
            >
              {glob}
            </button>
          ))}
        </div>
      )}
      {error && (
        <p role="alert" className="px-4 pb-3 text-sm text-danger">
          {error}
        </p>
      )}
    </div>
  );
}
