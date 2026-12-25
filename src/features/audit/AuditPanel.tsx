import { useEffect, useRef, useState, type PointerEvent } from "react";
import { selectPage, useApp } from "../../app/store";
import { describeError } from "../../i18n/errors";
import { useBackHandler } from "../back/useBackHandler";
import { useT } from "../../i18n/useT";
import { CloseIcon, ReloadIcon } from "../../shared/icons";
import { useAudit } from "./auditStore";

const iconButton =
  "grid size-11 shrink-0 place-items-center rounded-full bg-paper/[0.08] text-paper/85 active:bg-paper/[0.16] disabled:opacity-30";

/** A downward drag this far on the grip closes the card. */
const DISMISS_DRAG_PX = 64;
const findingRow =
  "flex min-h-11 w-full flex-col items-start gap-0.5 rounded-xl px-3 py-2 text-left active:bg-paper/[0.08] aria-pressed:bg-paper/[0.12]";

/** Check this page: a card over the bottom of the page listing what was measured. Tap a finding to outline it. */
export function AuditPanel() {
  const open = useAudit((s) => s.open);
  const status = useAudit((s) => s.status);
  const report = useAudit((s) => s.report);
  const error = useAudit((s) => s.error);
  const highlighted = useAudit((s) => s.highlighted);
  const run = useAudit((s) => s.run);
  const highlight = useAudit((s) => s.highlight);
  const closePanel = useAudit((s) => s.closePanel);
  const pageKey = useApp((s) => {
    const page = selectPage(s);
    return page ? `${page.id}\n${page.url ?? ""}` : "";
  });
  const t = useT();
  const [drag, setDrag] = useState(0);
  const dragStart = useRef<number | null>(null);
  const dragged = useRef(0);

  const startDrag = (event: PointerEvent<HTMLElement>) => {
    dragStart.current = event.clientY;
    event.currentTarget.setPointerCapture(event.pointerId);
  };
  const moveDrag = (event: PointerEvent<HTMLElement>) => {
    if (dragStart.current === null) return;
    dragged.current = Math.max(0, event.clientY - dragStart.current);
    setDrag(dragged.current);
  };
  const endDrag = () => {
    if (dragStart.current === null) return;
    dragStart.current = null;
    if (dragged.current >= DISMISS_DRAG_PX) closePanel();
    dragged.current = 0;
    setDrag(0);
  };

  // Another page or another site: the findings and the outline belong to the page they measured.
  useEffect(() => {
    if (useAudit.getState().open) closePanel();
  }, [pageKey, closePanel]);
  useBackHandler(open, closePanel);

  if (!open) return null;

  const busy = status === "running";

  return (
    <section
      role="region"
      aria-label={t("audit.title")}
      data-hit=""
      style={drag ? { transform: `translateY(${drag}px)` } : undefined}
      className="glass fixed inset-x-safe bottom-[calc(var(--safe-bottom,0px)+12px)] z-[85] flex max-h-[60dvh] flex-col gap-2 rounded-2xl px-3 pb-3 text-paper"
    >
      <div
        className="touch-none pt-2"
        onPointerDown={startDrag}
        onPointerMove={moveDrag}
        onPointerUp={endDrag}
        onPointerCancel={endDrag}
      >
        <div aria-hidden="true" className="mx-auto h-1 w-10 rounded-full bg-paper/25" />
      </div>
      <header className="flex items-center gap-2 border-b border-hair pb-2">
        <h2 className="flex-1 px-1 text-base font-medium">{t("audit.title")}</h2>
        <button
          type="button"
          aria-label={t("audit.again")}
          className={iconButton}
          disabled={busy}
          onClick={() => void run()}
        >
          <ReloadIcon />
        </button>
        <button
          type="button"
          aria-label={t("audit.close")}
          className={iconButton}
          onClick={closePanel}
        >
          <CloseIcon />
        </button>
      </header>

      <div className="min-h-0 overflow-y-auto text-sm">
        {busy && !report ? <p className="px-1 py-2 text-paper/70">{t("audit.running")}</p> : null}
        {error ? <p className="px-1 py-2 text-paper/70">{describeError(error, t)}</p> : null}
        {report ? (
          report.total === 0 ? (
            <p className="px-1 py-2 text-paper/70">{t("audit.none")}</p>
          ) : (
            <>
              <p className="px-1 py-1 text-paper/70">
                {t("audit.found", { count: report.total })}
                {report.truncated ? ` ${t("audit.partial")}` : ""}
              </p>
              <ul className="flex flex-col">
                {report.findings.map((finding) => (
                  <li key={`${finding.rule}\n${finding.selector}`}>
                    <button
                      type="button"
                      aria-pressed={highlighted === finding.selector}
                      className={findingRow}
                      onClick={() => void highlight(finding.selector)}
                    >
                      <span className="text-xs text-paper/60">
                        {t(`audit.severity.${finding.severity}`)} ·{" "}
                        {t(`audit.rule.${finding.rule}`)}
                      </span>
                      <span className="max-w-full truncate font-mono text-xs">
                        {finding.selector}
                      </span>
                      <span className="text-paper/80">{finding.detail}</span>
                    </button>
                  </li>
                ))}
              </ul>
            </>
          )
        ) : null}
      </div>
    </section>
  );
}
