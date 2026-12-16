import { useT } from "../../i18n/useT";
import { DARK_SCHEDULES, isClockTime } from "../../shared/darkMode";
import type { DarkSchedule } from "../../shared/ipc";
import { Segmented } from "./Segmented";
import { field } from "./ui";

interface ScheduleControlProps {
  value: DarkSchedule;
  /** Called with the whole schedule whenever one part of it changes. */
  onChange: (schedule: DarkSchedule) => void;
}

/** When a look applies: always, by the system's appearance, or between two clock times. */
export function ScheduleControl({ value, onChange }: ScheduleControlProps) {
  const t = useT();
  const setTime = (key: "from" | "to", time: string) => {
    if (isClockTime(time)) onChange({ ...value, [key]: time });
  };

  return (
    <>
      <Segmented
        label={t("settings.darkSchedule")}
        value={value.kind}
        options={DARK_SCHEDULES.map((entry) => ({
          value: entry.value,
          label: t(entry.label),
        }))}
        onChange={(kind) => onChange({ ...value, kind })}
      />
      {value.kind === "system" && (
        <p className="px-1 text-[13px] leading-snug text-paper/50">
          {t("settings.darkScheduleSystemNote")}
        </p>
      )}
      {value.kind === "time" && (
        <div className="grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)] gap-3">
          <label className="flex min-w-0 flex-col gap-1.5 text-xs text-paper/60">
            {t("settings.darkFrom")}
            <input
              type="time"
              value={value.from}
              onChange={(event) => setTime("from", event.target.value)}
              className={`${field} appearance-none`}
            />
          </label>
          <label className="flex min-w-0 flex-col gap-1.5 text-xs text-paper/60">
            {t("settings.darkTo")}
            <input
              type="time"
              value={value.to}
              onChange={(event) => setTime("to", event.target.value)}
              className={`${field} appearance-none`}
            />
          </label>
        </div>
      )}
    </>
  );
}
