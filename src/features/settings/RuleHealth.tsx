import { useEffect, useReducer, useRef, useState } from "react";
import { selectLocale, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { describeError } from "../../i18n/errors";
import type { RuleHealthStatus, SiteSettings } from "../../shared/ipc";
import { library } from "../../shared/ipc";
import { ruleRepair, type RepairProposal } from "../ai/ipc";
import {
  canRepair,
  idleRepair,
  pendingRepairId,
  repairReducer,
  visibleWarnings,
} from "./ruleRepair";
import { primaryButton, quietButton } from "./ui";

const diffClass = {
  same: "text-paper/55",
  removed: "bg-danger/15 text-danger",
  added: "bg-accent/15 text-accent",
} as const;

const diffMark = { same: " ", removed: "-", added: "+" } as const;

function Diff({ proposal }: { proposal: RepairProposal }) {
  const t = useT();
  return (
    <pre
      aria-label={t("ruleHealth.diffLabel")}
      tabIndex={0}
      className="max-h-[30vh] overflow-auto rounded-xl border border-hair bg-paper/[0.05] p-3 text-[11px] leading-snug select-text"
    >
      {proposal.diff.map((line, index) => (
        <div key={index} className={`whitespace-pre-wrap break-words ${diffClass[line.kind]}`}>
          {diffMark[line.kind]} {line.text}
        </div>
      ))}
    </pre>
  );
}

/** One rule's warning, with the choices that never need an assistant and the reviewed repair. */
function Warning({
  site,
  status,
  onInspect,
}: {
  site: SiteSettings;
  status: RuleHealthStatus;
  onInspect: () => void;
}) {
  const t = useT();
  const locale = useApp(selectLocale);
  const loadSites = useApp((state) => state.loadSites);
  const [repair, dispatch] = useReducer(repairReducer, idleRepair);
  const [error, setError] = useState<string | null>(null);
  const pending = useRef<string | null>(null);
  useEffect(() => {
    pending.current = pendingRepairId(repair);
  }, [repair]);

  // Leaving with a preview on the page removes it and keeps the recipe as it was.
  useEffect(
    () => () => {
      if (pending.current) void ruleRepair.reject(pending.current).catch(() => {});
    },
    [],
  );

  const fail = (failure: unknown) =>
    dispatch({ type: "failed", message: describeError(failure, t) });

  const update = async (action: () => Promise<void>) => {
    try {
      await action();
      await loadSites();
      setError(null);
    } catch (failure) {
      setError(describeError(failure, t));
    }
  };

  const ask = async () => {
    dispatch({ type: "ask" });
    try {
      dispatch({
        type: "prepared",
        prepared: await ruleRepair.prepare(site.recipeId, status.ruleId),
      });
    } catch (failure) {
      fail(failure);
    }
  };

  const send = async (id: string) => {
    dispatch({ type: "send" });
    try {
      dispatch({ type: "proposed", proposal: await ruleRepair.send(id) });
    } catch (failure) {
      fail(failure);
    }
  };

  const leave = async () => {
    const id = pendingRepairId(repair);
    dispatch({ type: "leave" });
    if (id) await ruleRepair.reject(id).catch(() => {});
  };

  const accept = async (id: string) => {
    dispatch({ type: "accept" });
    try {
      await ruleRepair.accept(id);
      dispatch({ type: "saved" });
      await loadSites();
    } catch (failure) {
      fail(failure);
    }
  };

  const busy = repair.step === "preparing" || repair.step === "sending" || repair.step === "saving";

  return (
    <div
      role="status"
      className="flex flex-col gap-2 rounded-xl border border-amber-300/20 bg-amber-300/[0.06] p-3"
    >
      <p className="text-sm text-paper/80">
        {t("ruleHealth.stale", {
          rule: status.ruleLabel,
          count: status.zeroes,
          scope: status.scope,
        })}
      </p>
      {status.disabled && <p className="text-xs text-paper/55">{t("ruleHealth.off")}</p>}
      {repair.step === "idle" || repair.step === "failed" ? (
        <div className="flex flex-wrap gap-3 text-sm font-medium">
          <button type="button" className="text-accent" onClick={onInspect}>
            {t("ruleHealth.inspect")}
          </button>
          <button
            type="button"
            className="text-accent"
            onClick={() =>
              void update(() =>
                status.disabled
                  ? library.enableRule(site.recipeId, status.ruleId)
                  : library.disableRule(site.recipeId, status.ruleId),
              )
            }
          >
            {status.disabled ? t("ruleHealth.turnOn") : t("ruleHealth.turnOff")}
          </button>
          {!status.dismissed && (
            <button
              type="button"
              className="text-paper/60"
              onClick={() =>
                void update(() =>
                  library.dismissRuleHealth(site.recipeId, status.ruleId, status.scopeIndex),
                )
              }
            >
              {t("usage.dismiss")}
            </button>
          )}
          {canRepair(site.recipeId) && (
            <button type="button" className="text-accent" onClick={() => void ask()}>
              {t("ruleHealth.propose")}
            </button>
          )}
        </div>
      ) : null}
      {busy && <p className="text-sm text-paper/60">{t("ruleHealth.working")}</p>}
      {repair.step === "preview" && (
        <div className="flex flex-col gap-2">
          <p className="text-sm font-medium text-paper">
            {t("assistant.payloadIntro", { provider: repair.prepared.providerName })}
          </p>
          <p className="text-xs text-paper/55">
            {t("assistant.payloadNote", {
              count: repair.prepared.tokenEstimate.toLocaleString(locale),
            })}
          </p>
          <pre
            aria-label={t("assistant.payloadLabel")}
            tabIndex={0}
            className="max-h-[30vh] overflow-auto rounded-xl border border-hair bg-paper/[0.05] p-3 text-[11px] leading-snug break-words whitespace-pre-wrap text-paper/80 select-text"
          >
            {repair.prepared.payload}
          </pre>
          <div className="flex gap-2">
            <button type="button" className={quietButton} onClick={() => void leave()}>
              {t("common.cancel")}
            </button>
            <button
              type="button"
              className={primaryButton}
              onClick={() => void send(repair.prepared.id)}
            >
              {t("assistant.send")}
            </button>
          </div>
        </div>
      )}
      {(repair.step === "proposal" || repair.step === "saving") && (
        <div className="flex flex-col gap-2">
          <p className="text-sm font-medium text-paper">
            {t("ruleHealth.proposed", { rule: repair.proposal.ruleLabel })}
          </p>
          <p className="text-sm text-paper/80">{repair.proposal.summary}</p>
          <p className="text-xs text-paper/55">
            {t("ruleHealth.matchesNow", {
              before: repair.proposal.beforeMatches,
              after: repair.proposal.afterMatches,
            })}
          </p>
          <Diff proposal={repair.proposal} />
          <p className="text-xs text-paper/55">{t("ruleHealth.previewNote")}</p>
          <div className="flex gap-2">
            <button
              type="button"
              className={quietButton}
              disabled={repair.step === "saving"}
              onClick={() => void leave()}
            >
              {t("ruleHealth.reject")}
            </button>
            <button
              type="button"
              className={primaryButton}
              disabled={repair.step === "saving"}
              onClick={() => void accept(repair.proposal.id)}
            >
              {t("ruleHealth.accept")}
            </button>
          </div>
        </div>
      )}
      {repair.step === "failed" && <p className="text-sm text-paper/70">{repair.message}</p>}
      {error && <p className="text-sm text-paper/70">{error}</p>}
    </div>
  );
}

/** Stale-rule warnings and undo links for one recipe; renders nothing when all is well. */
export function RuleHealth({ site, onInspect }: { site: SiteSettings; onInspect: () => void }) {
  const t = useT();
  const loadSites = useApp((state) => state.loadSites);
  const warnings = visibleWarnings(site.health);
  const undo = async (ruleId: string) => {
    try {
      await library.undoRuleRepair(site.recipeId, ruleId);
      await loadSites();
    } catch {
      // The recipe was edited meanwhile; the list refreshes on the next load.
    }
  };
  return (
    <>
      {warnings.map((status) => (
        <Warning
          key={`${status.ruleId}:${status.scopeIndex}`}
          site={site}
          status={status}
          onInspect={onInspect}
        />
      ))}
      {site.repairedRules.map((ruleId) => (
        <div key={ruleId} className="flex items-center gap-3 px-1 text-sm text-paper/60">
          <span>{t("ruleHealth.repaired", { rule: ruleId })}</span>
          <button
            type="button"
            className="font-medium text-accent"
            onClick={() => void undo(ruleId)}
          >
            {t("ruleHealth.undo")}
          </button>
        </div>
      ))}
    </>
  );
}
