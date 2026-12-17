import { useEffect, useState } from "react";
import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { pageTools } from "../../shared/ipc";
import { field } from "./ui";

const AUTO_CLEAR_MINUTES = [5, 15, 30, 60, 240] as const;

export function AutoClearRow() {
  const t = useT();
  const minutes = useApp((s) => s.state?.autoClearIdleMinutes ?? 0);
  const setAutoClearIdleMinutes = useApp((s) => s.setAutoClearIdleMinutes);
  const [supported, setSupported] = useState(false);

  useEffect(() => {
    pageTools
      .autoClearSupported()
      .then(setSupported)
      .catch(() => setSupported(false));
  }, []);

  if (!supported) return null;

  return (
    <div className="flex flex-col gap-2 px-4 py-3.5">
      <label className="flex items-center justify-between gap-3">
        <span className="text-base">{t("settings.autoClear")}</span>
        <select
          className={field}
          value={minutes}
          onChange={(event) => void setAutoClearIdleMinutes(Number(event.currentTarget.value))}
        >
          <option value={0}>{t("settings.autoClearOff")}</option>
          {AUTO_CLEAR_MINUTES.map((option) => (
            <option key={option} value={option}>
              {t("settings.autoClearMinutes", { minutes: option })}
            </option>
          ))}
        </select>
      </label>
      <div className="text-sm text-paper/55">{t("settings.autoClearNote")}</div>
    </div>
  );
}
