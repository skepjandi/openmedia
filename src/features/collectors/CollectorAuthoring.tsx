import { useEffect, useState } from "react";
import { useT } from "../../i18n/useT";
import { collectors, type CollectorProposal, type OpenTab } from "./ipc";
import { useEntitlementStore } from "../paywall/store";
export function CollectorAuthoring({
  chatId,
  repairId,
}: {
  chatId: string | null;
  repairId?: string;
}) {
  const t = useT();
  const isPro = useEntitlementStore((state) => state.status === "pro");
  const [open, setOpen] = useState(Boolean(repairId));
  const [request, setRequest] = useState("");
  const [tabs, setTabs] = useState<OpenTab[]>([]);
  const [attached, setAttached] = useState<string[]>([]);
  const [proposal, setProposal] = useState<CollectorProposal | null>(null);
  const [error, setError] = useState("");
  const [generatedChatId] = useState(() => crypto.randomUUID());
  const grantChatId = chatId ?? generatedChatId;
  useEffect(
    () => () => {
      void collectors.tabsEnd(grantChatId).catch(() => undefined);
    },
    [grantChatId],
  );
  async function updateAttached(ids: string[]) {
    setAttached(ids);
    try {
      await collectors.tabsAttach(grantChatId, ids);
    } catch (reason) {
      setError(String(reason));
    }
  }
  async function start() {
    try {
      const result = repairId
        ? await collectors.repair(repairId, grantChatId)
        : await collectors.propose(request, grantChatId);
      setProposal(result);
      setError("");
    } catch (reason) {
      setError(String(reason));
    }
  }
  async function accept() {
    if (!proposal) return;
    try {
      await collectors.accept(proposal.id);
      setProposal(null);
      setRequest("");
    } catch (reason) {
      setError(String(reason));
    }
  }
  async function discard() {
    if (!proposal) return;
    try {
      await collectors.discard(proposal.id);
      setProposal(null);
    } catch (reason) {
      setError(String(reason));
    }
  }
  return (
    <section className="space-y-2 border-t border-hair pt-3">
      <button
        disabled={!isPro}
        className="text-sm text-accent disabled:opacity-50"
        onClick={() => setOpen((value) => !value)}
      >
        {t(repairId ? "collectors.repair" : "collectors.authoring")}
      </button>
      {!isPro && <p className="text-xs text-paper/55">{t("collectors.proRequired")}</p>}
      {open && isPro && !proposal && (
        <div className="space-y-2">
          <p className="text-xs text-paper/55">{t("collectors.currentTabNote")}</p>
          <textarea
            value={request}
            onChange={(event) => setRequest(event.currentTarget.value)}
            placeholder={t("collectors.authorPrompt")}
            className="min-h-20 w-full rounded-xl border border-hair bg-paper/[0.04] p-3 text-sm"
          />
          <div className="flex flex-wrap items-center gap-2">
            {attached.map((id) => {
              const tab = tabs.find((entry) => entry.id === id);
              return (
                <button
                  key={id}
                  className="rounded-full border border-hair px-2 py-1 text-xs"
                  onClick={() => void updateAttached(attached.filter((value) => value !== id))}
                >
                  {tab?.title || tab?.host || id} ×
                </button>
              );
            })}
            <button
              className="rounded-full border border-hair px-3 py-1 text-sm"
              onClick={() =>
                void collectors
                  .tabsList()
                  .then(setTabs)
                  .catch((reason) => setError(String(reason)))
              }
            >
              +
            </button>
          </div>
          {tabs
            .filter((tab) => !attached.includes(tab.id))
            .map((tab) => (
              <button
                key={tab.id}
                className="mr-2 rounded-full border border-hair px-2 py-1 text-xs"
                onClick={() => void updateAttached([...attached, tab.id])}
              >
                {tab.title || tab.host} +
              </button>
            ))}
          <button
            disabled={!request.trim()}
            className="rounded-lg bg-accent px-3 py-2 text-sm font-medium text-on-accent disabled:opacity-40"
            onClick={() => void start()}
          >
            {t("collectors.previewProposal")}
          </button>
        </div>
      )}
      {proposal && (
        <div className="space-y-2 rounded-xl border border-hair p-3">
          <h3 className="font-semibold">{proposal.preview.collector.name}</h3>
          <p className="text-sm text-paper/60">{proposal.preview.collector.meta.summary}</p>
          <p className="text-xs text-paper/60">
            {t("collectors.contacts")}: {proposal.preview.hosts.join(", ")}
          </p>
          <p className="whitespace-pre-wrap text-xs text-paper/65">{proposal.payloadPreview}</p>
          {proposal.preview.scripts.map((script, index) => (
            <div key={index} className="space-y-1">
              <pre className="overflow-auto rounded-lg bg-paper/[0.04] p-2 text-xs">
                {script.code}
              </pre>
              <ul className="list-disc pl-5 text-xs">
                {script.powers.map((power) => (
                  <li key={`${power.code}-${power.line}`}>{power.message}</li>
                ))}
              </ul>
            </div>
          ))}
          {proposal.preview.failureReason ? (
            <p className="text-sm text-red-300">{proposal.preview.failureReason}</p>
          ) : (
            proposal.preview.readings.map((reading) => (
              <p key={reading.field} className="text-sm">
                {reading.field}: {reading.value}
              </p>
            ))
          )}
          <div className="flex gap-2">
            <button
              className="rounded-lg bg-accent px-3 py-2 text-sm text-on-accent"
              onClick={() => void accept()}
            >
              {t("assistant.accept")}
            </button>
            <button
              className="rounded-lg border border-hair px-3 py-2 text-sm"
              onClick={() => void discard()}
            >
              {t("common.cancel")}
            </button>
          </div>
        </div>
      )}
      {error && (
        <p role="alert" className="text-xs text-red-300">
          {error}
        </p>
      )}
    </section>
  );
}
