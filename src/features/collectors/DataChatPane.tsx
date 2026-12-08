import { useEffect, useRef } from "react";
import { appError } from "../../app/store";
import { useT } from "../../i18n/useT";
import { CheckIcon, CloseIcon, PlusIcon } from "../../shared/icons";
import { AssistantBubble, RequestBubble } from "../ai/ChatBubbles";
import { selectDataChat, useDataChat } from "./dataChatStore";
import { collectors } from "./ipc";

const primary =
  "rounded-full bg-accent px-5 py-2.5 text-sm font-semibold text-on-accent disabled:opacity-40";
const quiet =
  "rounded-full border border-hair px-4 py-2.5 text-sm font-medium text-paper/85 disabled:opacity-40";
const tool =
  "grid size-9 place-items-center rounded-full text-paper/70 disabled:opacity-25 aria-pressed:bg-paper/[0.1] aria-pressed:text-paper";

/**
 * The chat of a collector's dashboard, in the command bar: questions about the data the collector
 * has gathered, the steps the assistant took to read it, and its answers. The bar's own field is
 * where the next question goes.
 */
export function DataChatPane({
  collectorId,
  name,
  onExample,
}: {
  collectorId: string;
  name: string;
  onExample: (text: string) => void;
}) {
  const chat = useDataChat(selectDataChat(collectorId));
  const confirmPreview = useDataChat((s) => s.confirmPreview);
  const cancelPreview = useDataChat((s) => s.cancelPreview);
  const setError = useDataChat((s) => s.setError);
  const restart = useDataChat((s) => s.restart);
  const setReadsSession = useDataChat((s) => s.setReadsSession);
  const allowSessionData = useDataChat((s) => s.allowSessionData);
  const t = useT();
  const scroller = useRef<HTMLDivElement>(null);
  const { messages, steps, preview, working, error } = chat;

  useEffect(() => {
    const el = scroller.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [messages.length, steps.length, working, preview]);

  const guard = (action: Promise<unknown>) =>
    void action.catch((reason: unknown) => setError(collectorId, appError(reason)));
  const empty = messages.length === 0 && !preview;
  const needsConsent = chat.readsSession === true && !chat.sessionDataOk;

  // Whether the collector read its pages with the signed-in session decides if the user is asked.
  useEffect(() => {
    if (chat.readsSession !== null) return;
    collectors
      .get(collectorId)
      .then(({ item }) => setReadsSession(collectorId, item.hasRender))
      .catch(() => setReadsSession(collectorId, true));
  }, [collectorId, chat.readsSession, setReadsSession]);

  return (
    <div className="flex flex-col">
      <div className="flex items-center justify-between gap-2 px-1 pb-2">
        <p className="truncate ps-1 text-xs font-medium text-paper/70">
          {t("collectors.data.title", { name })}
        </p>
        <button
          type="button"
          aria-label={t("assistant.newChat")}
          disabled={working || empty}
          className={tool}
          onClick={() => guard(restart(collectorId))}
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
            <p className="text-sm text-paper/75">{t("collectors.data.intro")}</p>
            <div className="mt-3 flex flex-wrap gap-2">
              {[
                t("collectors.data.exampleSummary"),
                t("collectors.data.exampleChanges"),
                t("collectors.data.exampleNew"),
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
        {needsConsent && (
          <section role="alert" className="rounded-2xl border border-warning/50 p-4">
            <p className="text-sm text-paper/85">{t("collectors.data.sessionNotice")}</p>
            <div className="mt-3 flex justify-end">
              <button
                type="button"
                className={primary}
                onClick={() => allowSessionData(collectorId)}
              >
                {t("collectors.data.sessionAllow")}
              </button>
            </div>
          </section>
        )}
        {messages.map((message, index) =>
          message.role === "user" ? (
            <RequestBubble key={index} request={message.text} />
          ) : (
            <AssistantBubble key={index}>
              <span className="whitespace-pre-line">{message.text}</span>
            </AssistantBubble>
          ),
        )}
        {steps.length > 0 && (
          <details open={working} className="rounded-2xl border border-hair bg-paper/[0.04] px-4">
            <summary className="flex min-h-11 cursor-pointer items-center text-sm font-medium">
              {t("collectors.data.steps")}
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
                    {step.detail && <span className="ms-2 text-paper/75">· {step.detail}</span>}
                  </span>
                </p>
              ))}
            </div>
          </details>
        )}
        {working && steps.length === 0 && (
          <p role="status" className="px-2 text-sm text-paper/70">
            {t("collectors.data.working")}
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
              <button type="button" className={quiet} onClick={() => cancelPreview(collectorId)}>
                {t("common.cancel")}
              </button>
              <button
                type="button"
                className={primary}
                onClick={() => guard(confirmPreview(collectorId))}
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
      </div>
    </div>
  );
}
