import { useEffect } from "react";
import { selectPage, useApp } from "../../app/store";
import { describeError } from "../../i18n/errors";
import { useBackHandler } from "../back/useBackHandler";
import { useT } from "../../i18n/useT";
import { CheckIcon, CloseIcon } from "../../shared/icons";
import { useAudit } from "./auditStore";

const iconButton =
  "grid size-10 shrink-0 place-items-center rounded-full text-paper/80 active:bg-paper/[0.08] disabled:opacity-30";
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
      className="glass fixed inset-x-3 bottom-[calc(var(--safe-bottom,0px)+12px)] z-[85] flex max-h-[60vh] flex-col gap-2 rounded-2xl px-3 py-3 text-paper"
    >
      <header className="flex items-center gap-1">
        <h2 className="flex-1 px-1 text-sm font-medium">{t("audit.title")}</h2>
        <button
          type="button"
          aria-label={t("audit.again")}
          className={iconButton}
          disabled={busy}
          onClick={() => void run()}
        >
          <CheckIcon />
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
