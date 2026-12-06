import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type SinkKind = "http" | "postgres" | "mysql";
export interface SinkConfig {
  id: string;
  collectorId: string;
  kind: SinkKind;
  host: string;
  port: number;
  database: string;
  username: string;
  table: string;
  fields: string[];
  includeSensitive: boolean;
  headerName: string | null;
}
export interface SinkState {
  config: SinkConfig;
  enabled: boolean;
  lastError: string | null;
  retryAt: number;
  droppedCount: number;
}
export interface OpenTab {
  id: string;
  title: string | null;
  host: string;
}
export interface CollectorProposal {
  id: string;
  payloadPreview: string;
  preview: {
    collector: {
      id: string;
      name: string;
      version: string;
      source: unknown;
      extract: { name: string; label: string | null; unit: string | null; sensitive: boolean }[];
      schedule: unknown;
      meta: { summary: string; homepage: string | null };
    };
    hosts: string[];
    scripts: { code: string; powers: { code: string; message: string; line: number }[] }[];
    readings: { field: string; value: number | string }[];
    failureReason: string | null;
  };
}

export interface CollectorField {
  name: string;
  label: string;
  unit: string | null;
  sensitive: boolean;
}
export interface CollectorSample {
  field: string;
  at: number;
  value: number | string;
}
export interface Collector {
  id: string;
  name: string;
  summary: string;
  homepage: string | null;
  version: string;
  origin: "official" | "community" | "local";
  source: "http" | "page";
  hosts: string[];
  everyMinutes: number;
  hasScript: boolean;
  widget: {
    field: string;
    label: string;
    placement: string;
    selector: string | null;
    on: string[];
    crossHost: boolean;
  } | null;
  crossHostAck: string[];
  fields: CollectorField[];
  enabled: boolean;
  lastRun: number | null;
  failures: number;
  paused: boolean;
  lastError: string | null;
  showOnPage: boolean;
  latest: CollectorSample[];
  available: boolean;
}
export interface HistorySample {
  at: number;
  value: number | string;
}

export interface DashboardItem {
  id: string;
  name: string;
  summary: string;
  origin: "official" | "community" | "local";
  collectors: string[];
}
export interface DashboardRender {
  html: string;
  collectors: string[];
  missing: string[];
}
export interface Dashboard {
  schema: number;
  id: string;
  name: string;
  version: string;
  collectors: string[];
  html: string;
  css: string;
  meta: { summary: string; homepage: string | null };
}
export interface DashboardPreview extends DashboardRender {
  errors: string[];
}
export interface DashboardProposal {
  id: string;
  preview: { dashboard: Dashboard; html: string; collectors: string[]; off: string[] };
}
export const dashboardAuthoring = {
  propose: (request: string, attached: string[], chatContext: string) =>
    invoke<DashboardProposal>("dashboard_propose", { request, attached, chatContext }),
  repair: (id: string, attached: string[], chatContext: string) =>
    invoke<DashboardProposal>("dashboard_repair", { id, attached, chatContext }),
  accept: (id: string) => invoke<unknown>("dashboard_accept", { id }),
  discard: (id: string) => invoke<unknown>("dashboard_discard", { id }),
};
export const dashboards = {
  list: () => invoke<DashboardItem[]>("dashboards_list"),
  get: (id: string) => invoke<Dashboard>("dashboard_get", { id }),
  render: (id: string) => invoke<DashboardRender>("dashboard_render", { id }),
  preview: (draft: Dashboard) => invoke<DashboardPreview>("dashboard_preview", { draft }),
  save: (dashboard: Dashboard) => invoke<unknown>("dashboard_save_local", { dashboard }),
  duplicate: (id: string) => invoke<Dashboard>("dashboard_duplicate", { id }),
  deleteLocal: (id: string) => invoke<unknown>("dashboard_delete_local", { id }),
  sharePreview: (dashboardId: string) =>
    invoke<string>("dashboards_share_preview", { dashboardId }),
  shareStart: (dashboardJson: string) =>
    invoke<{ id: string }>("dashboards_share_start", { dashboardJson }),
};
export const collectors = {
  list: () => invoke<Collector[]>("collectors_list"),
  setEnabled: (id: string, enabled: boolean) =>
    invoke<unknown>("collectors_set_enabled", { id, enabled }),
  setShowOnPage: (id: string, show: boolean) =>
    invoke<unknown>("collectors_set_show_on_page", { id, show }),
  acknowledgeHost: (id: string, host: string, ack: boolean) =>
    invoke<unknown>("collectors_widget_ack_host", { id, host, ack }),
  resume: (id: string) => invoke<unknown>("collectors_resume", { id }),
  run: (id: string) => invoke<unknown>("collectors_run", { id }),
  tick: () => invoke<string[]>("collectors_tick"),
  history: (id: string, field: string, limit: number) =>
    invoke<HistorySample[]>("collectors_history", { id, field, limit }),
  clearHistory: (id: string) => invoke<unknown>("collectors_clear_history", { id }),
  removeLocal: (id: string) => invoke<unknown>("collectors_remove_local", { id }),
  export: (id: string, format: "csv" | "json", includeSensitive: boolean) =>
    invoke<string>("collectors_export", { id, format, includeSensitive }),
  sinksList: () => invoke<SinkState[]>("collector_sinks_list"),
  sinkSave: (config: SinkConfig, credential: string) =>
    invoke<unknown>("collector_sink_save", { config, credential }),
  sinkDelete: (id: string) => invoke<unknown>("collector_sink_delete", { id }),
  sinkTest: (config: SinkConfig, credential: string) =>
    invoke<unknown>("collector_sink_test", { config, credential }),
  sharePreview: (collectorId: string) =>
    invoke<string>("collectors_share_preview", { collectorId }),
  shareStart: (collectorJson: string) =>
    invoke<{ id: string }>("collectors_share_start", { collectorJson }),
  tabsList: () => invoke<OpenTab[]>("collector_tabs_list"),
  tabsAttach: (chatId: string, sessionIds: string[]) =>
    invoke<unknown>("collector_tabs_attach", { chatId, sessionIds }),
  tabsEnd: (chatId: string) => invoke<unknown>("collector_tabs_end", { chatId }),
  propose: (request: string, chatId: string | null) =>
    invoke<CollectorProposal>("collector_propose", { request, chatId }),
  repair: (collectorId: string, chatId: string | null) =>
    invoke<CollectorProposal>("collector_repair", { collectorId, chatId }),
  accept: (id: string) => invoke<unknown>("collector_accept", { id }),
  discard: (id: string) => invoke<unknown>("collector_discard", { id }),
  onChanged: (handler: (ids: string[]) => void): Promise<UnlistenFn> =>
    listen<string[]>("collectors:changed", (event) => handler(event.payload)),
};
