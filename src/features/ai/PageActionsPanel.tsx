import { useEffect, useRef, useState } from "react";
import { useT } from "../../i18n/useT";
import { Chevron } from "../../shared/Chevron";
import { assistant, type PageActionCard, type PreparedPageAction } from "./ipc";

const button = "min-h-10 rounded-xl px-3 text-sm font-semibold disabled:opacity-40";
const targetName = (card: PageActionCard) =>
  card.target?.label ?? card.target?.text ?? card.target?.role ?? card.target?.tag ?? "page";

export function PageActionsPanel({
  session,
  disabled,
}: {
  session: string | null;
  disabled: boolean;
}) {
  const t = useT();
  const [goal, setGoal] = useState("");
  const [prepared, setPrepared] = useState<PreparedPageAction | null>(null);
  const [card, setCard] = useState<PageActionCard | null>(null);
  const [runId, setRunId] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(false);
  const [finished, setFinished] = useState(false);
  const [expanded, setExpanded] = useState(false);
  const runRef = useRef<string | null>(null);

  useEffect(() => () => {
    if (runRef.current) void assistant.stopPageAction(runRef.current).catch(() => {});
  });

  const start = async () => {
    if (!session || !goal.trim()) return;
    setBusy(true);
    setError(false);
    setFinished(false);
    try {
      const request = await assistant.preparePageAction(session, goal.trim());
      setPrepared(request);
      setRunId(request.id);
      runRef.current = request.id;
    } catch {
      setError(true);
    } finally {
      setBusy(false);
    }
  };

  const send = async () => {
    if (!prepared) return;
    setBusy(true);
    setError(false);
    try {
      setCard(await assistant.sendPageAction(prepared.id));
      setPrepared(null);
    } catch {
      setError(true);
    } finally {
      setBusy(false);
    }
  };

  const advance = async (approve: boolean) => {
    if (!runId) return;
    setBusy(true);
    setError(false);
    try {
      const next = approve
        ? await assistant.approvePageAction(runId)
        : await assistant.skipPageAction(runId);
      setCard(null);
      setPrepared(next);
      if (!next) {
        setRunId(null);
        runRef.current = null;
        setFinished(true);
      }
    } catch {
      setError(true);
      setCard(null);
      setPrepared(null);
      setRunId(null);
      runRef.current = null;
    } finally {
      setBusy(false);
    }
  };

  const stop = async () => {
    if (runId) await assistant.stopPageAction(runId).catch(() => {});
    runRef.current = null;
    setRunId(null);
    setPrepared(null);
    setCard(null);
    setFinished(false);
  };

  const inUse = runId !== null || prepared !== null || card !== null || finished;
  const shown = expanded || inUse;

  return (
    <section className="flex flex-col gap-3 rounded-2xl border border-hair bg-paper/[0.04] p-3">
      <button
        type="button"
        aria-expanded={shown}
        disabled={inUse}
        className="flex min-h-8 items-center justify-between gap-2 text-start"
        onClick={() => setExpanded((open) => !open)}
      >
        <h3 className="text-sm font-semibold text-paper">{t("pageActions.title")}</h3>
        {!inUse && <Chevron open={shown} />}
      </button>
      {shown && <p className="text-xs leading-5 text-paper/65">{t("pageActions.notice")}</p>}
      {shown && !runId && !finished && (
        <>
          <label className="flex flex-col gap-1.5 text-xs text-paper/75">
            {t("pageActions.goal")}
            <textarea
              value={goal}
              maxLength={500}
              rows={2}
              disabled={disabled || busy || !session}
              onChange={(event) => setGoal(event.currentTarget.value)}
              className="min-h-16 resize-y rounded-xl border border-hair bg-paper/[0.06] px-3 py-2 text-sm text-paper outline-none focus:border-accent"
            />
          </label>
          <div className="flex justify-end">
            <button
              type="button"
              className={`${button} bg-accent text-on-accent`}
              disabled={disabled || busy || !session || !goal.trim()}
              onClick={() => void start()}
            >
              {t("pageActions.start")}
            </button>
          </div>
        </>
      )}
      {prepared && (
        <div className="flex flex-col gap-2 rounded-xl border border-hair bg-black/10 p-3">
          <p className="text-xs text-paper/70">
            {t("pageActions.preview", {
              provider: prepared.providerName,
              model: prepared.model ?? t("pageActions.defaultModel"),
            })}
          </p>
          <pre className="max-h-48 overflow-auto whitespace-pre-wrap break-words rounded-lg bg-black/15 p-2 text-[11px] leading-4 text-paper/75">
            {prepared.payload}
          </pre>
          <p className="text-xs text-paper/60">
            {t("pageActions.step", { step: prepared.step, limit: 15 })}
          </p>
          <div className="flex flex-wrap justify-end gap-2">
            <button
              type="button"
              className={`${button} border border-hair text-paper`}
              disabled={busy}
              onClick={() => void stop()}
            >
              {t("pageActions.stop")}
            </button>
            <button
              type="button"
              className={`${button} bg-accent text-on-accent`}
              disabled={busy}
              onClick={() => void send()}
            >
              {t("pageActions.send")}
            </button>
          </div>
        </div>
      )}
      {card && (
        <div className="flex flex-col gap-2 rounded-xl border border-accent/35 bg-accent/[0.06] p-3">
          <p className="text-xs font-semibold text-paper">
            {t("pageActions.step", { step: card.step, limit: 15 })}
          </p>
          {card.action.kind === "click" && (
            <p className="text-sm text-paper">
              {t("pageActions.click", { target: targetName(card) })}
            </p>
          )}
          {card.action.kind === "type" && (
            <>
              <p className="text-sm text-paper">
                {t("pageActions.type", { target: targetName(card) })}
              </p>
              <pre
                dir="auto"
                className="max-h-32 overflow-auto whitespace-pre-wrap break-words rounded-lg bg-black/15 p-2 text-sm text-paper"
              >
                {card.action.text}
              </pre>
            </>
          )}
          {card.action.kind === "scroll" && (
            <p className="text-sm text-paper">
              {t(
                card.action.direction === "up" ? "pageActions.scrollUp" : "pageActions.scrollDown",
              )}
            </p>
          )}
          <p className="text-xs text-paper/60">
            {t("pageActions.remaining", { count: card.remaining })}
          </p>
          <div className="flex flex-wrap justify-end gap-2">
            <button
              type="button"
              className={`${button} border border-hair text-paper`}
              disabled={busy}
              onClick={() => void stop()}
            >
              {t("pageActions.stop")}
            </button>
            <button
              type="button"
              className={`${button} border border-hair text-paper`}
              disabled={busy}
              onClick={() => void advance(false)}
            >
              {t("pageActions.skip")}
            </button>
            <button
              type="button"
              className={`${button} bg-accent text-on-accent`}
              disabled={busy}
              onClick={() => void advance(true)}
            >
              {t("pageActions.approve")}
            </button>
          </div>
        </div>
      )}
      {finished && <p className="text-xs text-paper/70">{t("pageActions.finished")}</p>}
      {error && (
        <p role="alert" className="text-xs text-danger">
          {t("pageActions.error")}
        </p>
      )}
      {runId && !card && !prepared && (
        <div className="flex justify-end">
          <button
            type="button"
            className={`${button} border border-hair text-paper`}
            disabled={busy}
            onClick={() => void stop()}
          >
            {t("pageActions.stop")}
          </button>
        </div>
      )}
    </section>
  );
}
