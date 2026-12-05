import { useEffect, useState } from "react";
import { useEntitlementStore } from "../paywall/store";
import { useT } from "../../i18n/useT";
import { collectors, type Collector, type SinkConfig, type SinkKind, type SinkState } from "./ipc";

const blankConfig = (collectorId: string): SinkConfig => ({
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
});

export function CollectorControls({ item, onChange }: { item: Collector; onChange: () => void }) {
  const t = useT();
  const isPro = useEntitlementStore((state) => state.status === "pro");
  const [includeSensitive, setIncludeSensitive] = useState(false);
  const [sinks, setSinks] = useState<SinkState[]>([]);
  const [config, setConfig] = useState(() => blankConfig(item.id));
  const [credential, setCredential] = useState("");
  const [preview, setPreview] = useState<string | null>(null);
  const [error, setError] = useState("");
  const mobile = ["ios", "android"].includes(document.documentElement.dataset.platform ?? "");
  useEffect(() => {
    if (isPro)
      void collectors
        .sinksList()
        .then(setSinks)
        .catch((reason) => setError(String(reason)));
  }, [isPro]);

  async function exportData(format: "csv" | "json") {
    try {
      const data = await collectors.export(item.id, format, includeSensitive);
      const file = new File([data], `${item.id}.${format}`, {
        type: format === "json" ? "application/json" : "text/csv",
      });
      if (navigator.canShare?.({ files: [file] }) && navigator.share)
        await navigator.share({ files: [file] });
      else {
        const url = URL.createObjectURL(file);
        const link = document.createElement("a");
        link.href = url;
        link.download = file.name;
        link.click();
        URL.revokeObjectURL(url);
      }
      setError("");
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function saveSink(test = false) {
    if (
      !window.confirm(
        `${t("collectors.sinkContacts")} ${config.host}. ${t("collectors.sinkDisclosure")}`,
      )
    )
      return;
    try {
      if (test) {
        await collectors.sinkTest(config, credential);
        setError("");
        return;
      }
      await collectors.sinkSave(config, credential);
      setCredential("");
      setConfig(blankConfig(item.id));
      setSinks(await collectors.sinksList());
      setError("");
      onChange();
    } catch (reason) {
      setError(String(reason));
    }
  }

  return (
    <section className="space-y-4 border-t border-hair pt-4">
      {!isPro ? (
        <p className="text-sm text-paper/55">{t("collectors.exportProRequired")}</p>
      ) : (
        <>
          <div className="space-y-2">
            <h3 className="font-medium">{t("collectors.export")}</h3>
            <label className="flex items-center gap-2 text-sm">
              <input
                type="checkbox"
                checked={includeSensitive}
                onChange={(event) => setIncludeSensitive(event.currentTarget.checked)}
              />
              {t("collectors.includeSensitive")}
            </label>
            <div className="flex gap-2">
              <button
                className="rounded-lg border border-hair px-3 py-2"
                onClick={() => void exportData("csv")}
              >
                {t("collectors.exportCsv")}
              </button>
              <button
                className="rounded-lg border border-hair px-3 py-2"
                onClick={() => void exportData("json")}
              >
                {t("collectors.exportJson")}
              </button>
            </div>
          </div>
          <div className="space-y-2">
            <h3 className="font-medium">{t("collectors.sinks")}</h3>
            {sinks
              .filter((sink) => sink.config.collectorId === item.id)
              .map((sink) => (
                <div
                  key={sink.config.id}
                  className="flex items-center justify-between gap-2 rounded-lg border border-hair p-2 text-sm"
                >
                  <span>
                    {t(`collectors.kind.${sink.config.kind}`)} · {sink.config.host}
                    {sink.lastError ? ` · ${sink.lastError}` : ""}
                  </span>
                  <span className="flex gap-2">
                    <button
                      onClick={() => {
                        setConfig(sink.config);
                        setCredential("");
                      }}
                    >
                      {t("collectors.editSink")}
                    </button>
                    <button
                      onClick={() =>
                        void collectors
                          .sinkDelete(sink.config.id)
                          .then(() => collectors.sinksList())
                          .then(setSinks)
                          .catch((reason) => setError(String(reason)))
                      }
                    >
                      {t("collectors.deleteSink")}
                    </button>
                  </span>
                </div>
              ))}
            {mobile ? (
              <p className="text-xs text-paper/55">{t("collectors.databaseUnavailable")}</p>
            ) : null}
            <form
              className="grid gap-2 rounded-xl border border-hair p-3"
              onSubmit={(event) => {
                event.preventDefault();
                void saveSink();
              }}
            >
              <select
                value={config.kind}
                onChange={(event) =>
                  setConfig((current) => ({
                    ...current,
                    kind: event.currentTarget.value as SinkKind,
                  }))
                }
                className="rounded-lg border border-hair bg-paper/5 p-2"
              >
                <option value="http">{t("collectors.kind.http")}</option>
                {!mobile && (
                  <>
                    <option value="postgres">{t("collectors.kind.postgres")}</option>
                    <option value="mysql">{t("collectors.kind.mysql")}</option>
                  </>
                )}
              </select>
              <input
                required
                placeholder={t("collectors.host")}
                value={config.host}
                onChange={(event) =>
                  setConfig((current) => ({ ...current, host: event.currentTarget.value }))
                }
                className="rounded-lg border border-hair bg-paper/5 p-2"
              />
              <input
                type="number"
                min="1"
                max="65535"
                value={config.port}
                onChange={(event) =>
                  setConfig((current) => ({ ...current, port: Number(event.currentTarget.value) }))
                }
                className="rounded-lg border border-hair bg-paper/5 p-2"
              />
              <input
                placeholder={t("collectors.database")}
                value={config.database}
                onChange={(event) =>
                  setConfig((current) => ({ ...current, database: event.currentTarget.value }))
                }
                className="rounded-lg border border-hair bg-paper/5 p-2"
              />
              <input
                placeholder={t("collectors.username")}
                value={config.username}
                onChange={(event) =>
                  setConfig((current) => ({ ...current, username: event.currentTarget.value }))
                }
                className="rounded-lg border border-hair bg-paper/5 p-2"
              />
              <input
                placeholder={t("collectors.table")}
                value={config.table}
                onChange={(event) =>
                  setConfig((current) => ({ ...current, table: event.currentTarget.value }))
                }
                className="rounded-lg border border-hair bg-paper/5 p-2"
              />
              <input
                placeholder={t("collectors.headerName")}
                value={config.headerName ?? ""}
                onChange={(event) =>
                  setConfig((current) => ({
                    ...current,
                    headerName: event.currentTarget.value || null,
                  }))
                }
                className="rounded-lg border border-hair bg-paper/5 p-2"
              />
              <input
                placeholder={t("collectors.fieldsCommaSeparated")}
                value={config.fields.join(", ")}
                onChange={(event) =>
                  setConfig((current) => ({
                    ...current,
                    fields: event.currentTarget.value
                      .split(",")
                      .map((field) => field.trim())
                      .filter(Boolean),
                  }))
                }
                className="rounded-lg border border-hair bg-paper/5 p-2"
              />
              <label className="flex items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  checked={config.includeSensitive}
                  onChange={(event) =>
                    setConfig((current) => ({
                      ...current,
                      includeSensitive: event.currentTarget.checked,
                    }))
                  }
                />
                {t("collectors.includeSensitive")}
              </label>
              <input
                type="password"
                autoComplete="new-password"
                value={credential}
                onChange={(event) => setCredential(event.currentTarget.value)}
                placeholder={t("collectors.sinkSecretWriteOnly")}
                required
                className="rounded-lg border border-hair bg-paper/5 p-2"
              />
              <div className="flex gap-2">
                <button
                  type="button"
                  className="rounded-lg border border-hair px-3 py-2"
                  onClick={() => void saveSink(true)}
                >
                  {t("collectors.testSink")}
                </button>
                <button type="submit" className="rounded-lg border border-hair px-3 py-2">
                  {t("collectors.saveSink")}
                </button>
              </div>
            </form>
          </div>
          {item.origin === "local" && (
            <div className="space-y-2">
              <h3 className="font-medium">{t("collectors.share")}</h3>
              {preview === null ? (
                <button
                  className="rounded-lg border border-hair px-3 py-2"
                  onClick={() =>
                    void collectors
                      .sharePreview(item.id)
                      .then(setPreview)
                      .catch((reason) => setError(String(reason)))
                  }
                >
                  {t("collectors.share")}
                </button>
              ) : (
                <>
                  <pre className="max-h-48 overflow-auto rounded-xl border border-hair p-3 text-xs">
                    {preview}
                  </pre>
                  <button
                    className="rounded-lg border border-hair px-3 py-2"
                    onClick={() =>
                      void collectors
                        .shareStart(preview)
                        .then(() => setPreview(null))
                        .catch((reason) => setError(String(reason)))
                    }
                  >
                    {t("collectors.shareStart")}
                  </button>
                  <button className="ml-2 text-sm" onClick={() => setPreview(null)}>
                    {t("common.cancel")}
                  </button>
                </>
              )}
            </div>
          )}
        </>
      )}
      {error && (
        <p role="alert" className="text-sm text-red-300">
          {error}
        </p>
      )}
    </section>
  );
}
