import { useState } from "react";
import { appError, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { useEntitlementStore } from "../paywall/store";
import { primaryBlockButton, quietBlockButton } from "../settings/ui";
import { collectors } from "./ipc";
import type { WidgetProposal } from "./types";
import { WidgetPreview } from "./ui/WidgetPreview";

const EXAMPLES = [
  "collectors.widgetAssistant.exampleCountdown",
  "collectors.widgetAssistant.exampleScoreboard",
  "collectors.widgetAssistant.exampleGoal",
] as const;

/** What goes back to the assistant so "make it green" has something to change. */
function previousOf(proposal: WidgetProposal | null): unknown {
  if (!proposal || proposal.kind === "cannot") return undefined;
  return proposal.kind === "local"
    ? { kind: "local", widget: proposal.widget }
    : { kind: "collector", collectorId: proposal.collectorId, widget: proposal.widget };
}

/**
 * Describe a widget in a sentence. The assistant picks a local widget, a widget for one of your own
 * collectors, or says what is missing; the proposal is checked in Rust and shown before anything
 * is saved. Pro; the form below it is the way without the assistant.
 */
export function WidgetAssistant({ refresh }: { refresh: () => Promise<void> }) {
  const t = useT();
  const pro = useEntitlementStore((state) => state.status) === "pro";
  const openSheet = useApp((state) => state.openSheet);
  const [open, setOpen] = useState(false);
  const [message, setMessage] = useState("");
  const [text, setText] = useState("");
  const [proposal, setProposal] = useState<WidgetProposal | null>(null);
  const [payload, setPayload] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [saved, setSaved] = useState(false);

  async function run(action: () => Promise<void>) {
    setBusy(true);
    setError("");
    try {
      await action();
    } catch (reason) {
      setError(appError(reason));
    } finally {
      setBusy(false);
    }
  }

  async function send() {
    setSaved(false);
    setPayload(null);
    await run(async () => {
      const reply = await collectors.widgetAuthorSend(message.trim(), previousOf(proposal));
      setText(reply.text);
      if (reply.proposal) setProposal(reply.proposal);
      setMessage("");
    });
  }

  async function accept() {
    if (!proposal || proposal.kind === "cannot") return;
    await run(async () => {
      if (proposal.kind === "local") {
        await collectors.widgetsLocalSave(proposal.widget);
      } else {
        await collectors.widgetAuthorAcceptCollector(proposal.collectorId, proposal.widget);
      }
      setSaved(true);
      setProposal(null);
      await refresh();
    });
  }

  if (!open) {
    return (
      <button
        className={primaryBlockButton}
        onClick={() => {
          if (pro) setOpen(true);
          else openSheet("paywall");
        }}
      >
        {t("collectors.widgetAssistant.open")}
      </button>
    );
  }
  return (
    <section className="space-y-3 rounded-2xl border border-hair p-4">
      <h2 className="text-lg font-semibold">{t("collectors.widgetAssistant.title")}</h2>
      <p className="text-sm text-paper/70">{t("collectors.widgetAssistant.explainer")}</p>
      {!proposal && !text && (
        <div className="flex flex-wrap gap-2">
          {EXAMPLES.map((key) => (
            <button
              key={key}
              className="min-h-9 rounded-full border border-hair px-3 text-sm"
              onClick={() => setMessage(t(key))}
            >
              {t(key)}
            </button>
          ))}
        </div>
      )}
      <textarea
        rows={3}
        aria-label={t("collectors.widgetAssistant.title")}
        placeholder={
          proposal
            ? t("collectors.widgetAssistant.changeIt")
            : t("collectors.widgetAssistant.placeholder")
        }
        className="block w-full rounded-xl border border-hair bg-paper/5 px-3 py-2"
        value={message}
        onChange={(event) => setMessage(event.target.value)}
      />
      <details
        onToggle={(event) => {
          if (event.currentTarget.open && message.trim()) {
            void run(async () =>
              setPayload(
                await collectors.widgetAuthorPreview(message.trim(), previousOf(proposal)),
              ),
            );
          }
        }}
      >
        <summary className="min-h-9 cursor-pointer text-sm text-paper/70">
          {t("collectors.widgetAssistant.willSend")}
        </summary>
        <pre className="mt-2 max-h-48 overflow-auto whitespace-pre-wrap rounded-xl bg-paper/5 p-3 text-xs">
          {payload ?? t("collectors.widgetAssistant.typeFirst")}
        </pre>
      </details>
      <div className="flex gap-2">
        <button
          className={primaryBlockButton}
          disabled={busy || !message.trim()}
          onClick={() => void send()}
        >
          {t("collectors.widgetAssistant.send")}
        </button>
        <button className={quietBlockButton} onClick={() => setOpen(false)}>
          {t("common.done")}
        </button>
      </div>
      {error && (
        <p role="alert" className="text-sm text-danger">
          {error}
        </p>
      )}
      {text && <p className="text-sm">{text}</p>}
      {saved && <p className="text-sm text-good">{t("collectors.widgetAssistant.saved")}</p>}
      {proposal && proposal.kind !== "cannot" && (
        <div className="space-y-3">
          {proposal.kind === "collector" && (
            <p className="text-sm text-paper/70">
              {t("collectors.widgetAssistant.forCollector", { name: proposal.collectorName })}
            </p>
          )}
          <WidgetPreview widget={proposal.preview} size="medium" />
          <div className="flex gap-2">
            <button className={primaryBlockButton} disabled={busy} onClick={() => void accept()}>
              {t("collectors.widgetAssistant.add")}
            </button>
            <button
              className={quietBlockButton}
              disabled={busy}
              onClick={() => {
                setProposal(null);
                setText("");
              }}
            >
              {t("collectors.widgetAssistant.discard")}
            </button>
          </div>
        </div>
      )}
      {proposal?.kind === "cannot" && (
        <div role="status" className="space-y-1 rounded-xl border border-hair p-3 text-sm">
          <p className="font-semibold">{t("collectors.widgetAssistant.cannot")}</p>
          <p>{proposal.reason}</p>
          {proposal.suggestion && <p className="text-paper/70">{proposal.suggestion}</p>}
        </div>
      )}
    </section>
  );
}
