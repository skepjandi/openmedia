import { useEffect, useState } from "react";
import { useEntitlementStore } from "../paywall/store";
import {
  collectors,
  dashboards,
  dashboardAuthoring,
  type Collector,
  type DashboardItem,
  type DashboardProposal,
} from "./ipc";

export function DashboardAuthoring({ chatContext }: { chatContext: string }) {
  const isPro = useEntitlementStore((state) => state.status === "pro");
  const [items, setItems] = useState<Collector[]>([]);
  const [locals, setLocals] = useState<DashboardItem[]>([]);
  const [attached, setAttached] = useState<string[]>([]);
  const [request, setRequest] = useState("");
  const [proposal, setProposal] = useState<DashboardProposal | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    void collectors
      .list()
      .then((all) => setItems(all.filter((item) => item.enabled)))
      .catch((reason: unknown) => setError(String(reason)));
  }, []);
  useEffect(() => {
    void dashboards
      .list()
      .then((all) => setLocals(all.filter((item) => item.origin === "local")))
      .catch((reason: unknown) => setError(String(reason)));
  }, []);
  const propose = async () => {
    try {
      setError("");
      setProposal(await dashboardAuthoring.propose(request, attached, chatContext));
    } catch (reason) {
      setError(String(reason));
    }
  };
  const accept = async () => {
    if (!proposal) return;
    try {
      await dashboardAuthoring.accept(proposal.id);
      setProposal(null);
    } catch (reason) {
      setError(String(reason));
    }
  };
  const discard = async () => {
    if (!proposal) return;
    try {
      await dashboardAuthoring.discard(proposal.id);
      setProposal(null);
    } catch (reason) {
      setError(String(reason));
    }
  };
  return (
    <section className="space-y-2 border-t border-hair pt-3">
      <h3 className="text-sm font-semibold">Dashboard assistant</h3>
      {!isPro ? (
        <p className="text-xs text-paper/55">Dashboard authoring requires Pro.</p>
      ) : (
        <>
          {locals.length > 0 && (
            <label className="flex items-center gap-2 text-xs">
              Repair local dashboard
              <select
                className="rounded bg-paper/10 p-1"
                onChange={(event) => {
                  const id = event.target.value;
                  if (id)
                    void dashboardAuthoring
                      .repair(id, attached, chatContext)
                      .then(setProposal)
                      .catch((reason: unknown) => setError(String(reason)));
                }}
              >
                <option value="">Choose…</option>
                {locals.map((item) => (
                  <option key={item.id} value={item.id}>
                    {item.name}
                  </option>
                ))}
              </select>
            </label>
          )}
          {!proposal && (
            <>
              <textarea
                aria-label="Describe a dashboard"
                className="min-h-16 w-full rounded border border-paper/15 bg-paper/5 p-2 text-sm"
                value={request}
                onChange={(event) => setRequest(event.target.value)}
                placeholder="Describe the dashboard you want"
              />
              <div className="flex flex-wrap gap-2">
                {items.map((item) => (
                  <label key={item.id} className="text-xs">
                    <input
                      type="checkbox"
                      checked={attached.includes(item.id)}
                      onChange={(event) =>
                        setAttached((ids) =>
                          event.target.checked
                            ? [...ids, item.id]
                            : ids.filter((id) => id !== item.id),
                        )
                      }
                    />{" "}
                    {item.name}
                  </label>
                ))}
              </div>
              <button
                type="button"
                disabled={!request.trim() || !attached.length}
                className="rounded bg-paper/10 px-3 py-2 text-sm disabled:opacity-50"
                onClick={() => void propose()}
              >
                Propose dashboard
              </button>
            </>
          )}
          {proposal && (
            <div className="space-y-2 rounded border border-paper/15 p-2">
              <h4 className="font-medium">{proposal.preview.dashboard.name}</h4>
              <p className="text-xs text-paper/60">
                Uses: {proposal.preview.collectors.join(", ") || "none"}
              </p>
              {proposal.preview.off.length > 0 && (
                <p className="text-xs text-amber-300">Off: {proposal.preview.off.join(", ")}</p>
              )}
              <iframe
                title="Assistant dashboard preview"
                sandbox=""
                srcDoc={proposal.preview.html}
                className="h-48 w-full border-0 bg-paper"
              />
              <pre className="max-h-24 overflow-auto whitespace-pre-wrap text-xs">
                {proposal.preview.dashboard.html}
              </pre>
              <div className="flex gap-2">
                <button
                  className="rounded bg-accent px-3 py-2 text-sm text-ink"
                  onClick={() => void accept()}
                >
                  Accept
                </button>
                <button
                  className="rounded bg-paper/10 px-3 py-2 text-sm"
                  onClick={() => void discard()}
                >
                  Discard
                </button>
              </div>
            </div>
          )}
        </>
      )}
      {error && (
        <p className="text-xs text-red-300" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}
