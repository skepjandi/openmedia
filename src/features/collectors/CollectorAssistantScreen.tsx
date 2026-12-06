import { useEffect, useState } from "react";
import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { Screen } from "../../shared/Screen";
import { collectors } from "./ipc";
import { useEntitlementStore } from "../paywall/store";
import { Panel } from "./panels";
import { ItemDetailView } from "./ItemDetailView";
import { WidgetPreview } from "./WidgetsScreen";
import { ArrowIcon, CheckIcon, CloseIcon } from "../../shared/icons";
import { widgetStatusKey, widgetTemplateKey } from "./logic";
import { StatusDot } from "./ui/StatusDot";
import type {
  AuthorRequest,
  AuthorStep,
  CollectorTab,
  DashboardPage,
  ItemDetail,
  PanelContext,
  Proposal,
} from "./types";

export function CollectorAssistantScreen() {
  const open = useApp((state) => state.sheet === "collector-assistant");
  const close = useApp((state) => state.closeSheet);
  const openSheet = useApp((state) => state.openSheet);
  const openSettingsAt = useApp((state) => state.openSettingsAt);
  const activeUrl = useApp(
    (state) => state.sessions.find((session) => session.id === state.activeId)?.url ?? null,
  );
  const editId = useApp((state) => state.collectorEditId);
  const aiPreview = useApp((state) => state.state?.aiPreview ?? true);
  const aiState = useApp((state) => state.aiState);
  const loadAi = useApp((state) => state.loadAi);
  const entitlement = useEntitlementStore((state) => state.status);
  const openDashboardTab = useApp((state) => state.openDashboardTab);
  const t = useT();
  const platform = document.documentElement.dataset.platform ?? "";
  const proRequired = entitlement === "free" && ["ios", "android", "macos"].includes(platform);
  const provider = aiState?.providers.find(
    (entry) => entry.id === aiState.activeId && entry.hasKey,
  );
  const [chatId] = useState(() => crypto.randomUUID());
  const [messages, setMessages] = useState<{ role: "user" | "assistant"; text: string }[]>([]);
  const [message, setMessage] = useState("");
  const [url, setUrl] = useState<string | null>(null);
  const [attached, setAttached] = useState<string[]>([]);
  const [tabs, setTabs] = useState<CollectorTab[]>([]);
  const [steps, setSteps] = useState<AuthorStep[]>([]);
  const [proposal, setProposal] = useState<Proposal | null>(null);
  const [preview, setPreview] = useState<{ payload: string; tokenEstimate: number } | null>(null);
  const [error, setError] = useState("");
  const [working, setWorking] = useState(false);
  useEffect(() => {
    if (!open) return;
    void loadAi();
    void collectors
      .tabsList()
      .then(setTabs)
      .catch((reason: unknown) => setError(String(reason)));
    const stepListener = collectors.onAuthorStepFor(chatId, (step) =>
      setSteps((current) => [...current.filter((entry) => entry.id !== step.id), step]),
    );
    return () => {
      void stepListener.then((stop) => stop());
      void collectors.tabsEnd(chatId).catch(() => undefined);
    };
  }, [open, chatId, loadAi]);
  if (!open) return null;
  const request: AuthorRequest = {
    chatId,
    message,
    editId,
    tabIds: attached,
    url: url ?? activeUrl,
  };
  async function send() {
    if (!message.trim()) return;
    try {
      setError("");
      setProposal(null);
      setPreview(null);
      if (aiPreview) {
        setPreview(await collectors.authorPreview(request));
        return;
      }
      await sendRequest();
    } catch (reason) {
      setError(String(reason));
    }
  }
  async function sendRequest() {
    const current = message.trim();
    setMessages((list) => [...list, { role: "user", text: current }]);
    setMessage("");
    setSteps([]);
    setWorking(true);
    try {
      const reply = await collectors.authorSend({ ...request, message: current });
      setMessages((list) => [...list, { role: "assistant", text: reply.text }]);
      setProposal(reply.proposal);
    } finally {
      setWorking(false);
    }
  }
  async function accept() {
    if (!proposal) return;
    try {
      const { id } = await collectors.authorAccept(proposal.id);
      openDashboardTab(id, proposal.collector.name);
      setUrl(null);
      close();
    } catch (reason) {
      setError(String(reason));
    }
  }
  return (
    <Screen
      title={t("collectors.assistant")}
      closeLabel={t("common.back")}
      onClose={() => {
        setUrl(null);
        close();
      }}
      back
    >
      <main className="mx-auto flex min-h-[calc(100dvh-64px)] w-full max-w-3xl flex-col gap-4 p-4">
        {proRequired ? (
          <section className="rounded-2xl border border-hair p-5">
            <h2 className="font-semibold">{t("collectors.assistant")}</h2>
            <p className="my-3 text-sm text-paper/65">{t("collectors.assistantPro")}</p>
            <button
              className="min-h-11 rounded-xl bg-accent px-4 text-on-accent"
              onClick={() => openSheet("paywall")}
            >
              {t("collectors.assistant")}
            </button>
          </section>
        ) : !provider ? (
          <section className="rounded-2xl border border-hair p-5">
            <h2 className="font-semibold">{t("ai.providerLabel")}</h2>
            <p className="my-3 text-sm text-paper/65">{t("collectors.assistantProviderSetup")}</p>
            <button
              className="min-h-11 rounded-xl bg-accent px-4 text-on-accent"
              onClick={() => openSettingsAt("assistant")}
            >
              {t("common.openSettings")}
            </button>
          </section>
        ) : (
          <>
            <div
              className={`flex min-h-0 min-w-0 flex-1 flex-col overflow-y-auto ${messages.length === 0 ? "justify-center" : "space-y-3"}`}
              aria-live="polite"
            >
              {messages.length === 0 && (
                <section className="rounded-2xl border border-hair p-4">
                  <p className="text-sm text-paper/75">{t("collectors.emptyCopy")}</p>
                  <div className="mt-3 flex flex-wrap gap-2">
                    {[
                      t("collectors.assistant.examplePrices"),
                      t("collectors.assistant.exampleJobs"),
                      t("collectors.assistant.exampleApi"),
                    ].map((example) => (
                      <button
                        key={example}
                        className="min-h-11 rounded-full border border-hair px-3 text-sm hover:bg-paper/[.05]"
                        onClick={() => setMessage(example)}
                      >
                        {example}
                      </button>
                    ))}
                  </div>
                </section>
              )}
              {messages.map((entry, index) => (
                <p
                  key={index}
                  className={`max-w-[80%] rounded-2xl p-3 ${entry.role === "user" ? "ml-auto border border-accent/25 bg-accent/15 text-paper" : "border border-hair"}`}
                >
                  {entry.text}
                </p>
              ))}
              {steps.length > 0 && (
                <details open={working} className="rounded-xl border border-hair px-3">
                  <summary className="flex min-h-11 cursor-pointer items-center text-sm font-medium">
                    {t("collectors.assistant.steps")}
                  </summary>
                  <div className="space-y-2 pb-3">
                    {steps.map((step) => (
                      <p key={step.id} className="flex items-start gap-2 text-sm">
                        <span aria-hidden="true" className="mt-0.5 shrink-0">
                          {step.status === "done" ? (
                            <CheckIcon />
                          ) : step.status === "failed" ? (
                            <CloseIcon />
                          ) : (
                            <span className="block size-2 animate-pulse rounded-full bg-accent motion-reduce:animate-none" />
                          )}
                        </span>
                        <span className="min-w-0">
                          <span className="font-medium">{step.label}</span>
                          <span className="ms-2 text-paper/75">
                            {step.status === "done"
                              ? t("collectors.stepDone")
                              : step.status === "failed"
                                ? t("collectors.stepFailed")
                                : t("collectors.stepRunning")}
                            {step.detail && ` · ${step.detail}`}
                          </span>
                        </span>
                      </p>
                    ))}
                  </div>
                </details>
              )}
            </div>
            {error && (
              <p role="alert" className="rounded-xl border border-danger/40 p-3">
                {error}
              </p>
            )}
            {preview && (
              <section className="rounded-xl border border-hair p-3">
                <p>{t("collectors.previewTokens", { count: preview.tokenEstimate })}</p>
                <pre className="mt-2 max-h-48 overflow-auto whitespace-pre-wrap text-xs">
                  {preview.payload}
                </pre>
                <button
                  className="mt-3 min-h-11 rounded-xl bg-accent px-4 text-on-accent"
                  onClick={() => {
                    setPreview(null);
                    void sendRequest().catch((reason: unknown) => setError(String(reason)));
                  }}
                >
                  {t("collectors.send")}
                </button>
              </section>
            )}
            {proposal && <ProposalCard proposal={proposal} />}
            <div className="sticky bottom-0 z-10 mt-auto space-y-2 bg-ink py-2">
              {proposal ? (
                <>
                  <div className="flex min-w-0 gap-2">
                    <input
                      aria-label={t("collectors.askForChanges")}
                      value={message}
                      onChange={(event) => setMessage(event.target.value)}
                      className="min-h-11 min-w-0 flex-1 rounded-xl border border-hair bg-transparent px-3"
                      placeholder={t("collectors.askForChanges")}
                    />
                    <button
                      aria-label={t("collectors.send")}
                      disabled={working}
                      className="inline-flex size-11 shrink-0 items-center justify-center rounded-full bg-accent text-on-accent disabled:opacity-50"
                      onClick={() => void send()}
                    >
                      <ArrowIcon />
                    </button>
                  </div>
                  <div className="flex gap-2">
                    <button
                      className="min-h-11 flex-1 rounded-full bg-accent px-4 font-medium text-on-accent"
                      onClick={() => void accept()}
                    >
                      {t("collectors.accept")}
                    </button>
                    <button
                      className="min-h-11 shrink-0 rounded-full border border-hair px-4"
                      onClick={() =>
                        void collectors
                          .authorDiscard(proposal.id)
                          .then(() => setProposal(null))
                          .catch((reason: unknown) => setError(String(reason)))
                      }
                    >
                      {t("collectors.discard")}
                    </button>
                  </div>
                </>
              ) : (
                <>
                  <details>
                    <summary className="inline-flex min-h-11 cursor-pointer items-center text-sm text-paper/70">
                      {t("collectors.assistant.addContext")}
                    </summary>
                    <div className="space-y-2 pb-2">
                      <label className="sr-only" htmlFor="collector-url">
                        {t("collectors.assistantPageAddress")}
                      </label>
                      <input
                        id="collector-url"
                        type="url"
                        value={url ?? activeUrl ?? ""}
                        onChange={(event) => setUrl(event.target.value)}
                        placeholder={t("collectors.assistantPageAddress")}
                        className="min-h-11 w-full rounded-xl border border-hair bg-transparent px-3"
                      />
                      <label className="flex min-h-11 min-w-0 items-center gap-2 rounded-xl border border-hair px-3">
                        {t("collectors.attachOpenTab")}
                        <select
                          aria-label={t("collectors.attachOpenTab")}
                          className="min-w-0 flex-1 bg-transparent"
                          value=""
                          onChange={(event) => {
                            const id = event.target.value;
                            if (id && !attached.includes(id)) {
                              const next = [...attached, id];
                              setAttached(next);
                              void collectors
                                .tabsAttach(chatId, next)
                                .catch((reason: unknown) => setError(String(reason)));
                            }
                          }}
                        >
                          <option value="">{t("collectors.chooseTab")}</option>
                          {tabs.map((tab) => (
                            <option key={tab.id} value={tab.id}>
                              {tab.title ?? tab.host}
                            </option>
                          ))}
                        </select>
                      </label>
                    </div>
                  </details>
                  <div className="flex min-w-0 flex-col gap-2 sm:flex-row">
                    <textarea
                      aria-label={t("collectors.assistantPrompt")}
                      value={message}
                      onChange={(event) => setMessage(event.target.value)}
                      rows={2}
                      className="min-h-24 w-full min-w-0 flex-1 rounded-xl border border-hair bg-transparent p-3"
                      placeholder={t("collectors.assistantPrompt")}
                    />
                    <button
                      disabled={working}
                      className="min-h-11 w-full rounded-full bg-accent px-5 text-on-accent disabled:opacity-50 sm:w-auto"
                      onClick={() => void send()}
                    >
                      {working ? t("collectors.assistant.working") : t("collectors.send")}
                    </button>
                  </div>
                </>
              )}
            </div>
          </>
        )}
      </main>
    </Screen>
  );
}
function ProposalCard({ proposal }: { proposal: Proposal }) {
  const t = useT();
  const [page, setPage] = useState<DashboardPage | null>(null);
  const [pageId, setPageId] = useState<string | undefined>();
  const [item, setItem] = useState<ItemDetail | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    let live = true;
    void collectors
      .dashboardPage({ kind: "proposal", id: proposal.id }, pageId)
      .then((next) => {
        if (live) setPage(next);
      })
      .catch((reason: unknown) => {
        if (live) setError(String(reason));
      });
    return () => {
      live = false;
    };
  }, [proposal.id, pageId]);
  async function loadItem(key: string) {
    try {
      setItem(await collectors.itemDetail({ kind: "proposal", id: proposal.id }, key));
    } catch (reason) {
      setError(String(reason));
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
      setError(String(reason));
    }
  }
  return (
    <section
      className="relative min-w-0 max-w-full space-y-3 rounded-2xl border border-accent/50 p-4"
      style={{ containerType: "inline-size" }}
    >
      <h2 className="text-lg font-semibold">{proposal.collector.name}</h2>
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
      {proposal.test.error && <p role="alert">{proposal.test.error}</p>}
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
                  <span>{t(widgetTemplateKey(widget.template))}</span>
                </div>
                <WidgetPreview widget={widget} size="small" />
              </div>
            ))}
          </div>
        </div>
      )}
      {page && (
        <>
          <nav
            role="tablist"
            aria-label={t("collectors.dashboardTabs")}
            className="flex snap-x snap-mandatory flex-nowrap gap-5 overflow-x-auto border-b border-hair pb-0"
          >
            {page.pages.map((entry) => (
              <button
                key={entry.id}
                role="tab"
                aria-selected={page.page.id === entry.id}
                className={`min-h-11 shrink-0 snap-start border-b-2 px-1 text-sm ${page.page.id === entry.id ? "border-accent font-medium text-paper" : "border-transparent text-paper/65"}`}
                onClick={() => setPageId(entry.id)}
              >
                {entry.title}
              </button>
            ))}
          </nav>
          <div className="collector-panel-grid grid grid-cols-12 gap-3">
            {page.panels.map((panel) => (
              <article
                key={panel.id}
                data-stat-tile={panel.result.type === "stat" && panel.span <= 4}
                style={{ gridColumn: `span ${panel.span}` }}
                className="rounded-xl border border-hair p-3"
              >
                <Panel
                  result={panel.result}
                  onItem={(key) => void loadItem(key)}
                  onTableChange={(context) => void changePanel(panel.id, context)}
                />
              </article>
            ))}
          </div>
        </>
      )}
      {error && <p role="alert">{error}</p>}
      {item && <ItemDetailView item={item} onClose={() => setItem(null)} />}
    </section>
  );
}
