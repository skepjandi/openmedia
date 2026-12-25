import { useEffect } from "react";
import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";

/** How often the page is asked whether the overlay is still on it. */
const POLL_MS = 1000;

/**
 * The reference overlay's controls, over the page: opacity, Difference blend, choosing another
 * picture, and removing it. Shown only while a picture is on the page or being chosen.
 */
export function ReferenceBar() {
  const reference = useApp((s) => s.reference);
  const pickReference = useApp((s) => s.pickReference);
  const setReferenceSettings = useApp((s) => s.setReferenceSettings);
  const stopReference = useApp((s) => s.stopReference);
  const refreshReference = useApp((s) => s.refreshReference);
  const t = useT();
  const shown = reference?.status === "shown";

  useEffect(() => {
    if (!shown) return;
    const timer = window.setInterval(() => void refreshReference(), POLL_MS);
    return () => window.clearInterval(timer);
  }, [shown, refreshReference]);

  if (!reference) return null;

  const { settings, status } = reference;
  const difference = settings.blend === "difference";

  return (
    <div
      data-hit=""
      role="toolbar"
      aria-label={t("fab.referenceOverlay")}
      className="glass fixed inset-x-safe bottom-[calc(var(--safe-bottom,0px)+12px)] z-[85] flex flex-wrap items-center gap-3 rounded-2xl px-4 py-3 text-sm text-paper"
    >
      {status === "failed" && (
        <span role="alert" className="min-w-0 flex-1 text-paper/70">
          {t("referenceOverlay.failed")}
        </span>
      )}
      <label className="flex min-w-0 flex-1 items-center gap-2">
        <span className="shrink-0 text-paper/70">{t("referenceOverlay.opacity")}</span>
        <input
          type="range"
          min={0}
          max={100}
          step={1}
          value={settings.opacity}
          disabled={status !== "shown"}
          onChange={(event) =>
            void setReferenceSettings({ opacity: Number(event.currentTarget.value) })
          }
          className="min-w-0 flex-1 accent-accent"
        />
        <span className="w-10 shrink-0 text-right font-mono tabular-nums">{settings.opacity}%</span>
      </label>
      <div className="flex flex-wrap items-center justify-end gap-1">
        <button
          type="button"
          aria-pressed={difference}
          disabled={status !== "shown"}
          onClick={() => void setReferenceSettings({ blend: difference ? "normal" : "difference" })}
          className="rounded-full px-3 py-1.5 text-paper/70 active:bg-paper/[0.08] aria-pressed:font-medium aria-pressed:text-accent disabled:opacity-40"
        >
          {t("referenceOverlay.difference")}
        </button>
        <button
          type="button"
          onClick={() => void pickReference()}
          className="rounded-full px-3 py-1.5 text-paper/70 active:bg-paper/[0.08]"
        >
          {t("referenceOverlay.choose")}
        </button>
        <button
          type="button"
          onClick={stopReference}
          className="rounded-full px-3 py-1.5 font-medium text-accent active:bg-paper/[0.08]"
        >
          {t("referenceOverlay.remove")}
        </button>
      </div>
    </div>
  );
}
