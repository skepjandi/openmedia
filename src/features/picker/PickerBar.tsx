import { useEffect } from "react";
import { selectPage, useApp } from "../../app/store";
import { useBackHandler } from "../back/useBackHandler";
import { useEntitlementStore } from "../paywall/store";
import { useT } from "../../i18n/useT";
import { elementPicker, type PickUnusable } from "../../shared/ipc";
import { usePicker } from "./pickerStore";

/** How often the page is asked what the layer holds. */
const POLL_MS = 400;

const quiet = "rounded-full px-3 py-1.5 text-paper/70 active:bg-paper/[0.08] disabled:opacity-40";
const strong =
  "rounded-full px-3 py-1.5 font-medium text-accent active:bg-paper/[0.08] disabled:opacity-40";

const UNUSABLE_KEYS = {
  invalid: "picker.invalid",
  tooBroad: "picker.tooBroad",
  notOnPage: "picker.notOnPage",
} as const satisfies Record<Exclude<PickUnusable, "noStableSelector">, string>;

/**
 * The element picker's controls, over the page. The page gets the tap layer; this bar shows the
 * rule the tap would make, its match count and a preview before anything is saved.
 */
export function PickerBar() {
  const reading = usePicker((s) => s.reading);
  const added = usePicker((s) => s.added);
  const blocked = usePicker((s) => s.blocked);
  const previewing = usePicker((s) => s.previewing);
  const busy = usePicker((s) => s.busy);
  const recipeLimit = usePicker((s) => s.recipeLimit);
  const isPro = useEntitlementStore((s) => s.status === "pro");
  // A page over the site, the paywall from Add rule above all: the pick waits beneath it.
  const covered = useApp((s) => s.sheet !== "none");
  const apply = usePicker((s) => s.apply);
  const widen = usePicker((s) => s.widen);
  const narrow = usePicker((s) => s.narrow);
  const togglePreview = usePicker((s) => s.togglePreview);
  const accept = usePicker((s) => s.accept);
  const blockAccount = usePicker((s) => s.blockAccount);
  const undo = usePicker((s) => s.undo);
  const end = usePicker((s) => s.end);
  const pageKey = useApp((s) => {
    const page = selectPage(s);
    return page ? `${page.id}\n${page.url ?? ""}` : "";
  });
  const t = useT();
  const picking = reading !== null;
  const open = picking || added !== null || blocked !== null;

  useEffect(() => {
    if (!picking) return;
    let stopped = false;
    let inFlight = false;
    const timer = window.setInterval(() => {
      if (inFlight) return;
      inFlight = true;
      elementPicker
        .read()
        .then((next) => !stopped && apply(next))
        .catch(() => !stopped && apply({ status: "idle" }))
        .finally(() => {
          inFlight = false;
        });
    }, POLL_MS);
    return () => {
      stopped = true;
      window.clearInterval(timer);
    };
  }, [picking, apply]);

  // Another page or tab: the layer is gone and the choice means nothing.
  useEffect(() => {
    if (usePicker.getState().reading) usePicker.getState().end();
  }, [pageKey]);
  useBackHandler(open && !covered, end);

  if (!open || covered) return null;

  const selected = reading?.status === "selected" ? reading : null;
  const account =
    reading?.status === "selected" || reading?.status === "unusable" ? reading.account : null;
  const target = reading && reading.status !== "waiting" ? reading : null;
  const what = target?.excerpt
    ? t("picker.ruleExcerpt", { tag: target.tag, text: target.excerpt })
    : t("picker.ruleBare", { tag: target?.tag ?? "" });

  return (
    <div
      data-hit=""
      role="status"
      className="glass fixed inset-x-safe top-[calc(var(--safe-top,0px)+12px)] z-[85] flex flex-col gap-2 rounded-2xl px-4 py-3 text-sm text-paper"
    >
      {added && <p className="min-w-0 break-words">{t("picker.added", { name: added.label })}</p>}
      {blocked && (
        <p className="min-w-0 break-words">{t("picker.blocked", { name: blocked.label })}</p>
      )}
      {reading?.status === "waiting" && <p className="text-paper/70">{t("picker.hint")}</p>}
      {selected && (
        <div className="flex min-w-0 flex-col gap-1">
          <p className="min-w-0 break-words font-medium">{what}</p>
          <p className="text-xs text-paper/70">
            {t("picker.matchCount", { count: selected.matches })}
          </p>
          <code className="min-w-0 break-all font-mono text-xs text-paper/60">
            {selected.selector}
          </code>
          {selected.broad && <p className="text-xs text-warning">{t("picker.broad")}</p>}
        </div>
      )}
      {reading?.status === "unusable" && (
        <p className="text-paper/80">
          {t(
            reading.reason === "noStableSelector"
              ? reading.canWiden
                ? "picker.noStable"
                : "picker.unpickable"
              : UNUSABLE_KEYS[reading.reason],
          )}
        </p>
      )}
      {picking && recipeLimit !== null && !isPro && (
        <p className="text-xs text-paper/70">{t("picker.needsPro", { count: recipeLimit })}</p>
      )}
      {account && (
        <p className="text-xs text-paper/70">
          {t("picker.accountMatches", { count: account.matches })}
        </p>
      )}
      <div className="flex flex-wrap items-center justify-end gap-1">
        {blocked ? (
          <button type="button" onClick={end} className={strong}>
            {t("common.done")}
          </button>
        ) : added ? (
          <>
            <button type="button" disabled={busy} onClick={() => void undo()} className={quiet}>
              {t("picker.undo")}
            </button>
            <button type="button" onClick={end} className={strong}>
              {t("common.done")}
            </button>
          </>
        ) : (
          <>
            {target && (
              <>
                <button
                  type="button"
                  disabled={!target.canNarrow}
                  onClick={() => void narrow()}
                  className={quiet}
                >
                  {t("picker.narrower")}
                </button>
                <button
                  type="button"
                  disabled={!target.canWiden}
                  onClick={() => void widen()}
                  className={quiet}
                >
                  {t("picker.wider")}
                </button>
              </>
            )}
            {account && (
              <button
                type="button"
                disabled={busy}
                onClick={() => void blockAccount()}
                className={quiet}
              >
                {t("picker.blockAccount", { name: account.label })}
              </button>
            )}
            {selected && (
              <button type="button" onClick={() => void togglePreview()} className={quiet}>
                {t(previewing ? "picker.previewOff" : "picker.preview")}
              </button>
            )}
            <button type="button" onClick={end} className={quiet}>
              {t("common.cancel")}
            </button>
            <button
              type="button"
              disabled={!selected || busy}
              onClick={() => void accept()}
              className={strong}
            >
              {t("picker.add")}
            </button>
          </>
        )}
      </div>
    </div>
  );
}
