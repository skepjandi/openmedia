import { useEffect, useState } from "react";
import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { useEntitlementStore } from "../paywall/store";
import { collectors } from "./ipc";
import type { SinkConfig, SinkKind, SinkState } from "./types";

export function CollectorTools({
  collectorId,
  initialPanel,
  onClose,
}: {
  collectorId: string;
  initialPanel: "export" | "sinks";
  onClose: () => void;
}) {
  const t = useT();
  const entitlement = useEntitlementStore((state) => state.status);
  const openSheet = useApp((state) => state.openSheet);
  const pro = entitlement === "pro";
  const [panel, setPanel] = useState(initialPanel);
  const [scope, setScope] = useState<"items" | "history">("items");
  const [format, setFormat] = useState<"csv" | "json">("csv");
  const [includeSensitive, setIncludeSensitive] = useState(false);
  const [output, setOutput] = useState("");
  const [sinks, setSinks] = useState<SinkState[]>([]);
  const [config, setConfig] = useState<SinkConfig>(() => ({
    id: crypto.randomUUID(),
    collectorId,
    kind: "http",
    host: "",
    port: 443,
    database: "",
    username: "",
    table: "",
    fields: [],
    includeSensitive: false,
    headerName: null,
  }));
  const [credential, setCredential] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  async function refreshSinks() {
    try {
      setSinks(
        (await collectors.sinksList()).filter((sink) => sink.config.collectorId === collectorId),
      );
    } catch (reason) {
      setError(String(reason));
    }
  }
  useEffect(() => {
    if (!pro || initialPanel !== "sinks") return;
    let active = true;
    collectors
      .sinksList()
      .then((all) => {
        if (active) setSinks(all.filter((sink) => sink.config.collectorId === collectorId));
      })
      .catch((reason: unknown) => {
        if (active) setError(String(reason));
      });
    return () => {
      active = false;
    };
  }, [pro, collectorId, initialPanel]);
  async function perform(action: () => Promise<unknown>) {
    setBusy(true);
    setError("");
    try {
      await action();
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  }
  function requirePro() {
    if (pro) return true;
    openSheet("paywall");
    return false;
  }
  return (
    <section
      role="dialog"
      aria-modal="true"
      aria-labelledby="collector-tools-title"
      className="absolute inset-0 z-40 overflow-auto bg-paper p-4 text-ink"
    >
      <div className="mx-auto max-w-2xl space-y-4">
        <header className="flex items-center justify-between">
          <h2 id="collector-tools-title" className="text-xl font-semibold">
            {t("collectors.toolsTitle")}
          </h2>
          <button className="min-h-11 rounded-xl border border-hair px-4" onClick={onClose}>
            {t("collectors.close")}
          </button>
        </header>
        {!pro ? (
          <section className="rounded-2xl border border-hair p-4">
            <p>{t("collectors.toolsPro")}</p>
            <button
              className="mt-3 min-h-11 rounded-xl bg-accent px-4 text-on-accent"
              onClick={() => openSheet("paywall")}
            >
              {t("collectors.seePlans")}
            </button>
          </section>
        ) : (
          <>
            <nav className="flex gap-2">
              <button
                className={`min-h-11 rounded-xl px-4 ${panel === "export" ? "bg-accent text-on-accent" : "border border-hair"}`}
                onClick={() => setPanel("export")}
              >
                {t("collectors.export")}
              </button>
              <button
                className={`min-h-11 rounded-xl px-4 ${panel === "sinks" ? "bg-accent text-on-accent" : "border border-hair"}`}
                onClick={() => {
                  setPanel("sinks");
                  void refreshSinks();
                }}
              >
                {t("collectors.sinks")}
              </button>
            </nav>
            {panel === "export" ? (
              <div className="space-y-3 rounded-2xl border border-hair p-4">
                <label className="block">
                  {t("collectors.exportScope")}
                  <select
                    className="ml-2 min-h-11 rounded-lg border border-hair bg-paper px-2"
                    value={scope}
                    onChange={(event) => setScope(event.target.value as "items" | "history")}
                  >
                    <option value="items">{t("collectors.items")}</option>
                    <option value="history">{t("collectors.history")}</option>
                  </select>
                </label>
                <label className="block">
                  {t("collectors.exportFormat")}
                  <select
                    className="ml-2 min-h-11 rounded-lg border border-hair bg-paper px-2"
                    value={format}
                    onChange={(event) => setFormat(event.target.value as "csv" | "json")}
                  >
                    <option value="csv">CSV</option>
                    <option value="json">JSON</option>
                  </select>
                </label>
                <label className="flex min-h-11 items-center gap-2">
                  <input
                    type="checkbox"
                    checked={includeSensitive}
                    onChange={(event) => setIncludeSensitive(event.target.checked)}
                  />
                  {t("collectors.includeSensitive")}
                </label>
                <button
                  disabled={busy}
                  className="min-h-11 rounded-xl bg-accent px-4 text-on-accent disabled:opacity-50"
                  onClick={() => {
                    if (requirePro())
                      void perform(async () =>
                        setOutput(
                          await collectors.export(collectorId, scope, format, includeSensitive),
                        ),
                      );
                  }}
                >
                  {t("collectors.generateExport")}
                </button>
                {output && (
                  <>
                    <textarea
                      aria-label={t("collectors.export")}
                      readOnly
                      value={output}
                      className="min-h-48 w-full rounded-xl border border-hair bg-transparent p-3 font-mono text-xs"
                    />
                    <button
                      className="min-h-11 rounded-xl border border-hair px-4"
                      onClick={() =>
                        void navigator.clipboard
                          .writeText(output)
                          .catch((reason: unknown) => setError(String(reason)))
                      }
                    >
                      {t("collectors.copyExport")}
                    </button>
                  </>
                )}
              </div>
            ) : (
              <div className="space-y-4 rounded-2xl border border-hair p-4">
                <ul className="divide-y divide-hair">
                  {sinks.map((sink) => (
                    <li
                      key={sink.config.id}
                      className="flex flex-wrap items-center justify-between gap-2 py-3"
                    >
                      <span>
                        {sink.config.kind} · {sink.config.host} ·{" "}
                        {sink.enabled
                          ? t("collectors.enabledStatus")
                          : t("collectors.disabledStatus")}
                        {sink.lastError && (
                          <span className="block text-sm text-danger">{sink.lastError}</span>
                        )}
                      </span>
                      <div className="flex gap-2">
                        <button
                          className="min-h-11 rounded-lg border border-hair px-3"
                          onClick={() => {
                            setConfig(sink.config);
                            setCredential("");
                          }}
                        >
                          {t("common.edit")}
                        </button>
                        <button
                          className="min-h-11 rounded-lg border border-hair px-3"
                          onClick={() =>
                            void perform(async () => {
                              await collectors.sinkDelete(sink.config.id);
                              await refreshSinks();
                            })
                          }
                        >
                          {t("collectors.remove")}
                        </button>
                      </div>
                    </li>
                  ))}
                </ul>
                <form
                  className="grid grid-cols-1 gap-3 sm:grid-cols-2"
                  onSubmit={(event) => {
                    event.preventDefault();
                    if (!requirePro()) return;
                    void perform(async () => {
                      await collectors.sinkSave({ ...config, collectorId }, credential);
                      setCredential("");
                      await refreshSinks();
                    });
                  }}
                >
                  <label>
                    {t("collectors.transport")}
                    <select
                      className="mt-1 min-h-11 w-full rounded-lg border border-hair bg-paper px-2"
                      value={config.kind}
                      onChange={(event) =>
                        setConfig({ ...config, kind: event.target.value as SinkKind })
                      }
                    >
                      <option value="http">HTTP</option>
                      <option value="postgres">Postgres</option>
                      <option value="mysql">MySQL</option>
                    </select>
                  </label>
                  {(
                    [
                      ["host", "collectors.host"],
                      ["port", "collectors.port"],
                      ["database", "collectors.database"],
                      ["username", "collectors.username"],
                      ["table", "collectors.table"],
                      ["headerName", "collectors.headerName"],
                    ] as const
                  ).map(([key, label]) => (
                    <label key={key}>
                      {t(label)}
                      <input
                        className="mt-1 min-h-11 w-full rounded-lg border border-hair bg-transparent px-3"
                        value={config[key] ?? ""}
                        type={key === "port" ? "number" : "text"}
                        onChange={(event) =>
                          setConfig({
                            ...config,
                            [key]:
                              key === "port"
                                ? Number(event.target.value)
                                : key === "headerName"
                                  ? event.target.value || null
                                  : event.target.value,
                          })
                        }
                      />
                    </label>
                  ))}
                  <label className="sm:col-span-2">
                    {t("collectors.fields")}
                    <input
                      className="mt-1 min-h-11 w-full rounded-lg border border-hair bg-transparent px-3"
                      value={config.fields.join(", ")}
                      onChange={(event) =>
                        setConfig({
                          ...config,
                          fields: event.target.value
                            .split(",")
                            .map((field) => field.trim())
                            .filter(Boolean),
                        })
                      }
                    />
                  </label>
                  <label className="sm:col-span-2">
                    {t("collectors.credential")}
                    <input
                      className="mt-1 min-h-11 w-full rounded-lg border border-hair bg-transparent px-3"
                      type="password"
                      autoComplete="new-password"
                      value={credential}
                      onChange={(event) => setCredential(event.target.value)}
                    />
                  </label>
                  <label className="flex min-h-11 items-center gap-2 sm:col-span-2">
                    <input
                      type="checkbox"
                      checked={config.includeSensitive}
                      onChange={(event) =>
                        setConfig({ ...config, includeSensitive: event.target.checked })
                      }
                    />
                    {t("collectors.includeSensitive")}
                  </label>
                  <div className="flex gap-2 sm:col-span-2">
                    <button
                      className="min-h-11 rounded-xl bg-accent px-4 text-on-accent"
                      type="submit"
                    >
                      {t("collectors.saveSink")}
                    </button>
                    <button
                      className="min-h-11 rounded-xl border border-hair px-4"
                      type="button"
                      onClick={() =>
                        void perform(async () =>
                          collectors.sinkTest({ ...config, collectorId }, credential),
                        )
                      }
                    >
                      {t("collectors.testSink")}
                    </button>
                    <button
                      className="min-h-11 rounded-xl border border-hair px-4"
                      type="button"
                      onClick={() =>
                        setConfig({
                          id: crypto.randomUUID(),
                          collectorId,
                          kind: "http",
                          host: "",
                          port: 443,
                          database: "",
                          username: "",
                          table: "",
                          fields: [],
                          includeSensitive: false,
                          headerName: null,
                        })
                      }
                    >
                      {t("collectors.newSink")}
                    </button>
                  </div>
                </form>
              </div>
            )}
          </>
        )}
        {error && (
          <p role="alert" className="rounded-xl border border-danger/40 p-3">
            {error}
          </p>
        )}
      </div>
    </section>
  );
}
