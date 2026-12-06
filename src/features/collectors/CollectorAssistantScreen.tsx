import { useEffect, useState } from "react";
import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { Screen } from "../../shared/Screen";
import { collectors } from "./ipc";
import { useEntitlementStore } from "../paywall/store";
import { Panel } from "./DashboardLayer";
import { ItemDetailView } from "./ItemDetailView";
import { WidgetPreview } from "./WidgetsScreen";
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
  useEffect(() => {
    if (!open) return;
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
    const reply = await collectors.authorSend({ ...request, message: current });
    setMessages((list) => [...list, { role: "assistant", text: reply.text }]);
    setProposal(reply.proposal);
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
      <main className="mx-auto flex h-full w-full max-w-3xl flex-col gap-4 p-4">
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
            <div className="min-h-0 min-w-0 flex-1 space-y-3 overflow-y-auto" aria-live="polite">
              {messages.map((entry, index) => (
                <p
                  key={index}
                  className={`max-w-[85%] rounded-2xl p-3 ${entry.role === "user" ? "ml-auto bg-accent text-on-accent" : "border border-hair"}`}
                >
                  {entry.text}
                </p>
              ))}
              {steps.map((step) => (
                <p key={step.id} className="flex items-start gap-2 text-sm">
                  <span aria-hidden="true">
                    {step.status === "done" ? "✓" : step.status === "failed" ? "!" : "…"}
                  </span>
                  <span className="min-w-0">
                    <span className="font-medium">{step.label}</span>
                    <span className="ml-2 text-paper/75">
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
            {proposal && (
              <ProposalCard
                proposal={proposal}
                onAccept={() => void accept()}
                onDiscard={() =>
                  void collectors
                    .authorDiscard(proposal.id)
                    .then(() => setProposal(null))
                    .catch((reason: unknown) => setError(String(reason)))
                }
              />
            )}
            <div className="grid min-w-0 grid-cols-1 gap-2 sm:flex sm:flex-wrap">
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
              <label className="flex min-h-11 min-w-0 items-center gap-2 rounded-xl border border-hair px-3 sm:w-auto">
                {t("collectors.attachOpenTab")}
                <select
                  aria-label={t("collectors.attachOpenTab")}
                  className="min-w-0 flex-1 bg-paper"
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
              <textarea
                aria-label={
                  proposal ? t("collectors.askForChanges") : t("collectors.assistantPrompt")
                }
                value={message}
                onChange={(event) => setMessage(event.target.value)}
                rows={2}
                className="min-h-24 w-full min-w-0 rounded-xl border border-hair bg-transparent p-3 sm:min-w-64 sm:flex-1"
                placeholder={
                  proposal ? t("collectors.askForChanges") : t("collectors.assistantPrompt")
                }
              />
              <button
                className="min-h-11 w-full rounded-xl bg-accent px-5 text-on-accent sm:w-auto"
                onClick={() => void send()}
              >
                {proposal ? t("collectors.askForChanges") : t("collectors.send")}
              </button>
            </div>
          </>
        )}
      </main>
    </Screen>
  );
}
function ProposalCard({
  proposal,
  onAccept,
  onDiscard,
}: {
  proposal: Proposal;
  onAccept: () => void;
  onDiscard: () => void;
}) {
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
      <p className="text-sm">
        {t("collectors.hostsToContact", { hosts: proposal.hosts.join(", ") })}
      </p>
      <p className="text-sm">
        <strong className={proposal.test.ok ? "text-green-700" : "text-red-700"}>
          {proposal.test.ok ? t("collectors.testPass") : t("collectors.testFail")}
        </strong>
        {" · "}
        {proposal.test.records} records · {proposal.test.requests} requests ·{" "}
        {proposal.test.skipped} skipped {proposal.test.partial ? "· partial" : ""}
      </p>
      {proposal.test.error && <p role="alert">{proposal.test.error}</p>}
      {proposal.warnings.map((warning) => (
        <p key={warning} className="text-sm text-warn">
          {warning}
        </p>
      ))}
      {proposal.widgets.length > 0 && (
        <section>
          <h3 className="font-semibold">{t("collectors.widgets")}</h3>
          <div className="mt-2 grid min-w-0 gap-3 sm:grid-cols-2">
            {proposal.widgets.map((widget) => (
              <article key={widget.widgetId} className="min-w-0 rounded-xl border border-hair p-3">
                <h4 className="font-medium">{widget.name}</h4>
                <p className="text-xs">
                  {widget.status} · {widget.template}
                </p>
                <WidgetPreview widget={widget} />
              </article>
            ))}
          </div>
        </section>
      )}
      {page && (
        <>
          <nav
            aria-label={t("collectors.dashboardTabs")}
            className="chip-row flex flex-nowrap gap-2 overflow-x-auto pb-1"
          >
            {page.pages.map((entry) => (
              <button
                key={entry.id}
                className={`min-h-11 rounded-full px-4 ${page.page.id === entry.id ? "bg-accent text-on-accent" : "border border-hair"}`}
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
      <div className="flex gap-2">
        <button className="min-h-11 rounded-xl bg-accent px-4 text-on-accent" onClick={onAccept}>
          {t("collectors.accept")}
        </button>
        <button className="min-h-11 rounded-xl border border-hair px-4" onClick={onDiscard}>
          {t("collectors.discard")}
        </button>
      </div>
    </section>
  );
}
