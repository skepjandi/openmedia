import { useEffect, useState } from "react";
import { appError, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { useEntitlementStore } from "../paywall/store";
import { collectors } from "./ipc";
import type { SinkConfig, SinkKind, SinkState } from "./types";
import { Screen } from "../../shared/Screen";
import { Picker } from "../settings/Picker";
import { Segmented } from "../settings/Segmented";
import { Switch } from "../settings/Switch";
import { field, Group, primaryBlockButton, quietBlockButton, quietButton } from "../settings/ui";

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
      setError(appError(reason));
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
        if (active) setError(appError(reason));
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
      setError(appError(reason));
    } finally {
      setBusy(false);
    }
  }
  function requirePro() {
    if (pro) return true;
    openSheet("paywall");
    return false;
  }
  const blankSink = (): SinkConfig => ({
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
  const caption = "block space-y-1.5 text-sm text-paper/60";
  return (
    <Screen title={t("collectors.toolsTitle")} closeLabel={t("common.back")} onClose={onClose} back>
      <div className="space-y-5">
        {error && (
          <p role="alert" className="rounded-xl border border-danger/40 p-3 text-sm text-danger">
            {error}
          </p>
        )}
        {!pro ? (
          <div className="space-y-3">
            <p className="text-paper/75">{t("collectors.toolsPro")}</p>
            <button className={`${primaryBlockButton}`} onClick={() => openSheet("paywall")}>
              {t("collectors.seePlans")}
            </button>
          </div>
        ) : (
          <>
            <Segmented
              label={t("collectors.toolsTitle")}
              value={panel}
              options={[
                { value: "export", label: t("collectors.export") },
                { value: "sinks", label: t("collectors.sinks") },
              ]}
              onChange={(next) => {
                setPanel(next);
                if (next === "sinks") void refreshSinks();
              }}
            />
            {panel === "export" ? (
              <div className="space-y-4">
                <div className={caption}>
                  <span>{t("collectors.exportScope")}</span>
                  <Segmented
                    label={t("collectors.exportScope")}
                    value={scope}
                    options={[
                      { value: "items", label: t("collectors.items") },
                      { value: "history", label: t("collectors.history") },
                    ]}
                    onChange={setScope}
                  />
                </div>
                <div className={caption}>
                  <span>{t("collectors.exportFormat")}</span>
                  <Segmented
                    label={t("collectors.exportFormat")}
                    value={format}
                    options={[
                      { value: "csv", label: "CSV" },
                      { value: "json", label: "JSON" },
                    ]}
                    onChange={setFormat}
                  />
                </div>
                <Group>
                  <Switch
                    label={t("collectors.includeSensitive")}
                    checked={includeSensitive}
                    onChange={setIncludeSensitive}
                  />
                </Group>
                <button
                  disabled={busy}
                  className={primaryBlockButton}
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
                      className={`${field} min-h-48 font-mono text-xs`}
                    />
                    <button
                      className={quietBlockButton}
                      onClick={() =>
                        void navigator.clipboard
                          .writeText(output)
                          .catch((reason: unknown) => setError(appError(reason)))
                      }
                    >
                      {t("collectors.copyExport")}
                    </button>
                  </>
                )}
              </div>
            ) : (
              <div className="space-y-5">
                {sinks.length > 0 && (
                  <Group>
                    {sinks.map((sink) => (
                      <div
                        key={sink.config.id}
                        className="flex flex-wrap items-center justify-between gap-3 px-4 py-3.5"
                      >
                        <span className="min-w-0 text-base">
                          {sink.config.kind} · {sink.config.host}
                          <span className="block text-sm text-paper/55">
                            {sink.enabled
                              ? t("collectors.enabledStatus")
                              : t("collectors.disabledStatus")}
                          </span>
                          {sink.lastError && (
                            <span className="block text-sm text-danger">{sink.lastError}</span>
                          )}
                        </span>
                        <div className="flex gap-2">
                          <button
                            className={`${quietButton} min-h-11`}
                            onClick={() => {
                              setConfig(sink.config);
                              setCredential("");
                            }}
                          >
                            {t("common.edit")}
                          </button>
                          <button
                            className={`${quietButton} min-h-11`}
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
                      </div>
                    ))}
                  </Group>
                )}
                <form
                  className="space-y-4"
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
                  <div className={caption}>
                    <span>{t("collectors.transport")}</span>
                    <Picker
                      label={t("collectors.transport")}
                      value={config.kind}
                      options={[
                        { value: "http", label: "HTTP" },
                        { value: "postgres", label: "Postgres" },
                        { value: "mysql", label: "MySQL" },
                      ]}
                      onChange={(kind) => setConfig({ ...config, kind: kind as SinkKind })}
                    />
                  </div>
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
                    <label key={key} className={caption}>
                      <span>{t(label)}</span>
                      <input
                        className={field}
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
                  <label className={caption}>
                    <span>{t("collectors.fields")}</span>
                    <input
                      className={field}
                      value={config.fields.join(", ")}
                      onChange={(event) =>
                        setConfig({
                          ...config,
                          fields: event.target.value
                            .split(",")
                            .map((name) => name.trim())
                            .filter(Boolean),
                        })
                      }
                    />
                  </label>
                  <label className={caption}>
                    <span>{t("collectors.credential")}</span>
                    <input
                      className={field}
                      type="password"
                      autoComplete="new-password"
                      value={credential}
                      onChange={(event) => setCredential(event.target.value)}
                    />
                  </label>
                  <Group>
                    <Switch
                      label={t("collectors.includeSensitive")}
                      checked={config.includeSensitive}
                      onChange={(checked) => setConfig({ ...config, includeSensitive: checked })}
                    />
                  </Group>
                  <div className="space-y-2">
                    <button className={primaryBlockButton} type="submit">
                      {t("collectors.saveSink")}
                    </button>
                    <button
                      className={quietBlockButton}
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
                      className={quietBlockButton}
                      type="button"
                      onClick={() => setConfig(blankSink())}
                    >
                      {t("collectors.newSink")}
                    </button>
                  </div>
                </form>
              </div>
            )}
          </>
        )}
      </div>
    </Screen>
  );
}
