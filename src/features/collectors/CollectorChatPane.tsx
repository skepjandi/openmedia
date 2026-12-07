import { useEffect, useRef } from "react";
import { appError, selectPage, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { BackIcon, CheckIcon, CloseIcon, PlusIcon } from "../../shared/icons";
import { AssistantBubble, RequestBubble } from "../ai/ChatBubbles";
import { Picker } from "../settings/Picker";
import { field } from "../settings/ui";
import { useCollectorChat } from "./collectorChatStore";
import { ProposalCard } from "./ProposalCard";

const primary =
  "rounded-full bg-accent px-5 py-2.5 text-sm font-semibold text-on-accent disabled:opacity-40";
const quiet =
  "rounded-full border border-hair px-4 py-2.5 text-sm font-medium text-paper/85 disabled:opacity-40";
const tool =
  "grid size-9 place-items-center rounded-full text-paper/70 disabled:opacity-25 aria-pressed:bg-paper/[0.1] aria-pressed:text-paper";

/**
 * The collector assistant as a chat in the command bar: what the user asked, the steps the
 * assistant took on the real site, and the proposal that needs the user. The bar's own field is
 * where the next message goes.
 */
export function CollectorChatPane({ onExample }: { onExample: (text: string) => void }) {
  const chat = useCollectorChat();
  const pageUrl = useApp((s) => selectPage(s)?.url ?? null);
  const openDashboardTab = useApp((s) => s.openDashboardTab);
  const t = useT();
  const scroller = useRef<HTMLDivElement>(null);
  const { messages, steps, proposal, preview, working, error, tabs } = chat;

  const guard = (action: Promise<unknown>) =>
    void action.catch((reason: unknown) => chat.setError(appError(reason)));

  const { loadTabs, setError } = chat;
  useEffect(() => {
    loadTabs().catch((reason: unknown) => setError(appError(reason)));
  }, [loadTabs, setError]);

  useEffect(() => {
    const el = scroller.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [messages.length, steps.length, working, proposal?.id, preview]);

  const accept = async () => {
    try {
      const saved = await chat.accept();
      if (saved) openDashboardTab(saved.id, saved.name);
    } catch (reason) {
      chat.setError(appError(reason));
    }
  };

  const empty = messages.length === 0 && !preview;

  return (
    <div className="flex flex-col">
      <div className="flex items-center justify-between gap-2 px-1 pb-2">
        <div className="flex min-w-0 items-center gap-1">
          <button
            type="button"
            aria-label={t("common.back")}
            disabled={working}
            className={tool}
            onClick={chat.leave}
          >
            <BackIcon />
          </button>
          <p className="truncate text-xs font-medium text-paper/70">{t("collectors.assistant")}</p>
        </div>
        <button
          type="button"
          aria-label={t("assistant.newChat")}
          disabled={working || (empty && !chat.editId)}
          className={tool}
          onClick={() => guard(chat.restart())}
        >
          <PlusIcon />
        </button>
      </div>
      <div
        ref={scroller}
        aria-live="polite"
        className="flex max-h-[60vh] flex-col gap-3 overflow-y-auto"
      >
        {empty && (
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
                  type="button"
                  className={quiet}
                  onClick={() => onExample(example)}
                >
                  {example}
                </button>
              ))}
            </div>
          </section>
        )}
        {messages.map((message, index) =>
          message.role === "user" ? (
            <RequestBubble key={index} request={message.text} />
          ) : (
            <AssistantBubble key={index}>{message.text}</AssistantBubble>
          ),
        )}
        {steps.length > 0 && (
          <details open={working} className="rounded-2xl border border-hair bg-paper/[0.04] px-4">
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
        {working && steps.length === 0 && (
          <p role="status" className="px-2 text-sm text-paper/70">
            {t("collectors.assistant.working")}
          </p>
        )}
        {preview && (
          <section className="rounded-2xl border border-hair bg-paper/[0.04] p-4">
            <p className="text-sm">
              {t("collectors.previewTokens", { count: preview.tokenEstimate })}
            </p>
            <pre
              tabIndex={0}
              className="mt-2 max-h-48 overflow-auto text-xs break-words whitespace-pre-wrap select-text"
            >
              {preview.payload}
            </pre>
            <div className="mt-3 flex justify-end gap-2">
              <button type="button" className={quiet} onClick={chat.cancelPreview}>
                {t("common.cancel")}
              </button>
              <button
                type="button"
                className={primary}
                onClick={() => guard(chat.confirmPreview())}
              >
                {t("collectors.send")}
              </button>
            </div>
          </section>
        )}
        {error && (
          <p role="alert" className="rounded-xl border border-danger/40 p-3 text-sm text-danger">
            {error}
          </p>
        )}
        {proposal && (
          <>
            <ProposalCard proposal={proposal} />
            <div className="flex justify-end gap-2">
              <button type="button" className={quiet} onClick={() => guard(chat.discard())}>
                {t("collectors.discard")}
              </button>
              <button type="button" className={primary} onClick={() => void accept()}>
                {t("collectors.accept")}
              </button>
            </div>
          </>
        )}
      </div>
      {!working && !proposal && !preview && (
        <details className="px-1">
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
              value={chat.address ?? pageUrl ?? ""}
              onChange={(event) => chat.setAddress(event.target.value)}
              placeholder={t("collectors.assistantPageAddress")}
              className={field}
            />
            <Picker
              label={t("collectors.attachOpenTab")}
              value=""
              options={[
                { value: "", label: t("collectors.chooseTab") },
                ...tabs.map((tab) => ({ value: tab.id, label: tab.title ?? tab.host })),
              ]}
              onChange={(id) => id && guard(chat.attach(id))}
            />
          </div>
        </details>
      )}
    </div>
  );
}
