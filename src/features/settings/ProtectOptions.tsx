import { useEffect, useState } from "react";
import { appError, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { Chevron } from "../../shared/Chevron";
import type { SiteSettings } from "../../shared/ipc";
import { usageLock, useUsageLock } from "../stats/lock";
import { Switch } from "./Switch";
import { Group } from "./ui";

/**
 * Lets the reader hold a site's options to their current value with the settings lock: while the
 * lock is on, a protected option cannot be changed. Hidden when Usage is not available (no Pro),
 * since the lock lives there. Folded until asked for, because it names every option a second time.
 */
export function ProtectOptions({ site }: { site: SiteSettings }) {
  const t = useT();
  const status = useUsageLock((state) => state.status);
  const loaded = useUsageLock((state) => state.loaded);
  const reportError = useApp((state) => state.reportError);
  const [open, setOpen] = useState(false);

  useEffect(() => {
    if (!loaded) usageLock.load().catch(() => {});
  }, [loaded]);

  if (!loaded || site.options.length === 0) return null;
  const isProtected = (optionId: string) =>
    status.protectedOptions.some(
      (entry) => entry.recipeId === site.recipeId && entry.optionId === optionId,
    );
  const count = site.options.filter((option) => isProtected(option.id)).length;
  const toggle = (optionId: string, on: boolean) => {
    const change = on
      ? usageLock.protect(site.recipeId, optionId)
      : usageLock.unprotect(site.recipeId, optionId);
    change.catch((error: unknown) => reportError(appError(error)));
  };

  return (
    <Group>
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="flex w-full items-center gap-3 px-4 py-3.5 text-start active:bg-paper/[0.05]"
      >
        <span className="min-w-0 flex-1">
          <span className="block text-base">{t("usage.lock.protectTitle")}</span>
          <span className="mt-0.5 block text-sm leading-snug text-paper/55">
            {t("usage.lock.protectHint")}
          </span>
        </span>
        {count > 0 && (
          <span className="shrink-0 text-sm text-paper/55 tabular-nums">
            {count}/{site.options.length}
          </span>
        )}
        <Chevron open={open} />
      </button>
      {open &&
        site.options.map((option) => (
          <Switch
            key={option.id}
            label={option.label}
            checked={isProtected(option.id)}
            onChange={(on) => toggle(option.id, on)}
          />
        ))}
    </Group>
  );
}
