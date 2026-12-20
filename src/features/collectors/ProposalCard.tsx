import { useEffect, useId, useState } from "react";
import { appError } from "../../app/store";
import { useT } from "../../i18n/useT";
import { collectors } from "./ipc";
import { CollectorIcon } from "./CollectorIcon";
import { Panel } from "./panels";
import { ItemDetailView } from "./ItemDetailView";
import { WidgetPreview } from "./ui/WidgetPreview";
import { widgetStatusKey, widgetTemplateKey } from "./logic";
import { StatusDot } from "./ui/StatusDot";
import type { DashboardPage, ItemDetail, PanelContext, Proposal, WidgetDefinition } from "./types";
import { moveRovingFocus, rovingStop } from "../../shared/roving";

/** What a proposed collector will read, how its test went, and its widgets; the dashboard opens on demand. */
export function ProposalCard({ proposal }: { proposal: Proposal }) {
  const t = useT();
  const uid = useId();
  const [page, setPage] = useState<DashboardPage | null>(null);
  const [pageId, setPageId] = useState<string | undefined>();
  const [item, setItem] = useState<ItemDetail | null>(null);
  const [error, setError] = useState("");
  const [dashboardOpen, setDashboardOpen] = useState(false);
  useEffect(() => {
    if (!dashboardOpen) return;
    let live = true;
    void collectors
      .dashboardPage({ kind: "proposal", id: proposal.id }, pageId)
      .then((next) => {
        if (live) setPage(next);
      })
      .catch((reason: unknown) => {
        if (live) setError(appError(reason));
      });
    return () => {
      live = false;
    };
  }, [dashboardOpen, proposal.id, pageId]);
  async function loadItem(key: string) {
    try {
      setItem(await collectors.itemDetail({ kind: "proposal", id: proposal.id }, key));
    } catch (reason) {
      setError(appError(reason));
    }
  }
  async function changePanel(panelId: string, context: PanelContext) {
    try {
      const result = await collectors.dashboardPanel(
        { kind: "proposal", id: proposal.id },
        panelId,
        context,
      );
      setPage(
        (current) =>
          current && {
            ...current,
            panels: current.panels.map((panel) =>
              panel.id === panelId ? { ...panel, result } : panel,
            ),
          },
      );
    } catch (reason) {
      setError(appError(reason));
    }
  }
  return (
    <section
      className="relative min-w-0 max-w-full space-y-3 rounded-2xl border border-accent/50 p-4"
      style={{ containerType: "inline-size" }}
    >
      <div className="flex items-center gap-3">
        <CollectorIcon
          name={proposal.collector.name}
          homepage={proposal.collector.meta.homepage ?? null}
          hosts={proposal.collector.source.hosts}
        />
        <h2 className="min-w-0 flex-1 text-lg font-semibold">{proposal.collector.name}</h2>
      </div>
      <p>{proposal.summary}</p>
      <p className="text-sm text-paper/75">
        {t("collectors.proposal.readsLine", { hosts: proposal.hosts.join(", ") })}
      </p>
      <p className="flex flex-wrap items-center gap-2 text-sm">
        <span
          className={`rounded-full border px-2.5 py-1 font-medium ${proposal.test.ok ? "border-good/40 text-good" : "border-danger/40 text-danger"}`}
        >
          {proposal.test.ok ? t("collectors.testPass") : t("collectors.testFail")}
        </span>
        <span>
          {t("collectors.proposal.testSummary", {
            records: proposal.test.records,
            requests: proposal.test.requests,
            skipped: proposal.test.skipped,
          })}
        </span>
        {proposal.test.partial && <span>{t("collectors.proposal.testPartial")}</span>}
      </p>
      {proposal.test.error && (
        <p role="alert" className="rounded-xl border border-danger/40 p-3 text-sm text-danger">
          {proposal.test.error}
        </p>
      )}
      {proposal.warnings.map((warning) => (
        <p key={warning} className="text-sm text-warn">
          {warning}
        </p>
      ))}
      {proposal.widgets.length > 0 && (
        <div>
          <h3 className="font-semibold">{t("collectors.widgets")}</h3>
          <div className="mt-2 grid min-w-0 gap-3 sm:grid-cols-2">
            {proposal.widgets.map((widget) => (
              <div key={widget.widgetId} className="min-w-0">
                <h4 className="font-medium">{widget.name}</h4>
                <div className="flex items-center gap-3 text-xs text-paper/75">
                  <StatusDot
                    tone={
                      widget.status === "ok"
                        ? "good"
                        : widget.status === "stale"
                          ? "partial"
                          : widget.status === "error"
                            ? "broken"
                            : "off"
                    }
                  >
                    {t(widgetStatusKey(widget.status) ?? "collectors.statusOk")}
                  </StatusDot>
                  <span>
                    {t(widgetTemplateKey(widget.template as WidgetDefinition["template"]))}
                  </span>
                </div>
                <WidgetPreview widget={widget} size="small" />
              </div>
            ))}
          </div>
        </div>
      )}
      <details onToggle={(event) => setDashboardOpen(event.currentTarget.open)}>
        <summary className="flex min-h-11 cursor-pointer items-center text-sm font-medium">
          {t("collectors.pagesAndWidgets")}
        </summary>
        {page && (
          <div className="space-y-3">
            <nav
              role="tablist"
              aria-label={t("collectors.dashboardTabs")}
              onKeyDown={(event) => moveRovingFocus(event, "tab")}
              className="flex snap-x snap-mandatory flex-nowrap gap-5 overflow-x-auto border-b border-hair pb-0"
            >
              {page.pages.map((entry, index) => (
                <button
                  key={entry.id}
                  id={`${uid}-tab-${entry.id}`}
                  role="tab"
                  aria-selected={page.page.id === entry.id}
                  aria-controls={`${uid}-panel`}
                  tabIndex={rovingStop(
                    index,
                    page.pages.findIndex((tab) => tab.id === page.page.id),
                  )}
                  className={`min-h-11 shrink-0 snap-start border-b-2 px-1 text-sm ${page.page.id === entry.id ? "border-accent font-medium text-paper" : "border-transparent text-paper/65"}`}
                  onClick={() => setPageId(entry.id)}
                >
                  {entry.title}
                </button>
              ))}
            </nav>
            <div
              role="tabpanel"
              id={`${uid}-panel`}
              aria-labelledby={`${uid}-tab-${page.page.id}`}
              className="collector-panel-grid grid grid-cols-12 gap-3"
            >
              {page.panels.map((panel) => (
                <article
                  key={panel.id}
                  data-stat-tile={panel.result.type === "stat" && panel.span <= 4}
                  style={{ gridColumn: `span ${panel.span}` }}
                  className="rounded-2xl border border-hair bg-surface p-4"
                >
                  <Panel
                    result={panel.result}
                    onItem={(key) => void loadItem(key)}
                    onTableChange={(context) => void changePanel(panel.id, context)}
                  />
                </article>
              ))}
            </div>
          </div>
        )}
      </details>
      {error && (
        <p role="alert" className="rounded-xl border border-danger/40 p-3 text-sm text-danger">
          {error}
        </p>
      )}
      {item && <ItemDetailView item={item} onClose={() => setItem(null)} />}
    </section>
  );
}
