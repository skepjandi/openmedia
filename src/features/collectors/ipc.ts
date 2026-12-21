import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AuthorReply,
  CollectorAlertRule,
  AuthorRequest,
  AuthorStep,
  Collector,
  CollectorItem,
  CollectorTab,
  DataReply,
  DataRequest,
  DashboardPage,
  DashboardTarget,
  ItemDetail,
  PanelContext,
  PanelResult,
  BackgroundSettings,
  SinkConfig,
  SinkState,
  ShareStart,
  WidgetReply,
  WidgetSnapshot,
  LocalWidget,
} from "./types";

export const collectors = {
  list: () => invoke<CollectorItem[]>("collectors_list"),
  get: (id: string) =>
    invoke<{ definition: Collector; item: CollectorItem }>("collector_get", { id }),
  add: (id: string) => invoke<null>("collector_add", { id }),
  alertRule: (id: string) => invoke<CollectorAlertRule | null>("collector_alert_rule", { id }),
  setAlertRule: (id: string, rule: CollectorAlertRule) =>
    invoke<null>("collector_set_alert_rule", { id, rule }),
  onAlert: (handler: (id: string) => void): Promise<UnlistenFn> =>
    listen<string>("collectors:alert", (event) => handler(event.payload)),
  setEnabled: (id: string, enabled: boolean) =>
    invoke<null>("collector_set_enabled", { id, enabled }),
  setInterval: (id: string, minutes: number) =>
    invoke<null>("collector_set_interval", { id, minutes }),
  run: (id: string) =>
    invoke<{
      status: string;
      requests: number;
      records: number;
      new: number;
      changed: number;
      gone: number;
    }>("collector_run", { id }),
  background: () => invoke<BackgroundSettings>("collectors_background_get"),
  setBackground: (enabled: boolean) =>
    invoke<null>("collectors_background_set_enabled", { enabled }),
  setCollectorBackground: (id: string, enabled: boolean) =>
    invoke<null>("collector_set_background", { id, enabled }),
  tick: () => invoke<string[]>("collectors_tick"),
  resume: (id: string) => invoke<null>("collector_resume", { id }),
  clearData: (id: string) => invoke<null>("collector_clear_data", { id }),
  remove: (id: string) => invoke<null>("collector_remove", { id }),
  fork: (id: string) => invoke<{ id: string }>("collector_fork", { id }),
  dashboardPage: (target: DashboardTarget, pageId?: string) =>
    invoke<DashboardPage>("dashboard_page", { target, pageId }),
  dashboardPanel: (target: DashboardTarget, panelId: string, ctx: PanelContext) =>
    invoke<{ result: PanelResult }>("dashboard_panel", { target, panelId, ctx }).then(
      (panel) => panel.result,
    ),
  itemDetail: (target: DashboardTarget, key: string) =>
    invoke<ItemDetail>("item_detail", { target, key }),
  itemWatch: (id: string, key: string, watched: boolean) =>
    invoke<null>("item_watch", { id, key, watched }),
  export: (
    id: string,
    scope: "items" | "history",
    format: "csv" | "json",
    includeSensitive: boolean,
  ) => invoke<string>("collector_export", { id, scope, format, includeSensitive }),
  sinksList: () => invoke<SinkState[]>("collector_sinks_list"),
  sinkSave: (config: SinkConfig, credential: string) =>
    invoke<null>("collector_sink_save", { config, credential }),
  sinkDelete: (id: string) => invoke<null>("collector_sink_delete", { id }),
  sinkTest: (config: SinkConfig, credential: string) =>
    invoke<null>("collector_sink_test", { config, credential }),
  widgetsList: () => invoke<WidgetSnapshot>("widgets_list"),
  widgetsSetDefault: (collectorId: string, widgetId: string) =>
    invoke<null>("widgets_set_default", { collectorId, widgetId }),
  widgetsPin: (collectorId: string, widgetId: string) =>
    invoke<null>("widgets_pin", { collectorId, widgetId }),
  widgetsLocalList: () => invoke<LocalWidget[]>("widgets_local_list"),
  widgetsLocalSave: (widget: LocalWidget) =>
    invoke<null>("widgets_local_save", { json: JSON.stringify(widget) }),
  widgetsLocalDelete: (id: string) => invoke<null>("widgets_local_delete", { id }),
  widgetsLocalReorder: (ids: string[]) => invoke<null>("widgets_local_reorder", { ids }),
  sharePreview: (collectorId: string) =>
    invoke<string>("collectors_share_preview", { collectorId }),
  shareStart: (collectorJson: string) =>
    invoke<ShareStart>("collectors_share_start", { collectorJson }),
  tabsList: () => invoke<CollectorTab[]>("collector_tabs_list"),
  tabsAttach: (chatId: string, sessionIds: string[]) =>
    invoke<null>("collector_tabs_attach", { chatId, sessionIds }),
  tabsEnd: (chatId: string) => invoke<null>("collector_tabs_end", { chatId }),
  authorSend: (request: AuthorRequest) => invoke<AuthorReply>("collector_author_send", { request }),
  widgetAuthorSend: (message: string, previous: unknown) =>
    invoke<WidgetReply>("widget_author_send", { request: { message, previous } }),
  widgetAuthorPreview: (message: string, previous: unknown) =>
    invoke<string>("widget_author_preview", { request: { message, previous } }),
  widgetAuthorAcceptCollector: (collectorId: string, widget: unknown) =>
    invoke<null>("widget_author_accept_collector", { collectorId, widget }),
  authorAccept: (proposalId: string) =>
    invoke<{ id: string }>("collector_author_accept", { proposalId }),
  authorDiscard: (proposalId: string) => invoke<null>("collector_author_discard", { proposalId }),
  authorReset: (chatId: string) => invoke<null>("collector_author_reset", { chatId }),
  authorPreview: (request: AuthorRequest) =>
    invoke<{ payload: string; tokenEstimate: number }>("collector_author_preview", { request }),
  onChanged: (handler: (ids: string[]) => void): Promise<UnlistenFn> =>
    listen<string[]>("collectors:changed", (event) => handler(event.payload)),
  onProgress: (
    handler: (progress: {
      id: string;
      requests: number;
      maxRequests: number;
      records: number;
    }) => void,
  ): Promise<UnlistenFn> =>
    listen<{ id: string; requests: number; maxRequests: number; records: number }>(
      "collectors:progress",
      (event) => handler(event.payload),
    ),
  onAuthorStep: (handler: (step: AuthorStep) => void): Promise<UnlistenFn> =>
    listen<AuthorStep>("collector-author:step", (event) => handler(event.payload)),
  onAuthorStepFor: async (chatId: string, handler: (step: AuthorStep) => void) => {
    const unlisten = await listen<AuthorStep>("collector-author:step", (event) => {
      if (event.payload.chatId === chatId) handler(event.payload);
    });
    return unlisten;
  },
  dataAsk: (request: DataRequest) => invoke<DataReply>("collector_data_ask", { request }),
  dataPreview: (request: DataRequest) =>
    invoke<{ payload: string; tokenEstimate: number }>("collector_data_preview", { request }),
  dataReset: (chatId: string) => invoke<null>("collector_data_reset", { chatId }),
  onDataStepFor: async (chatId: string, handler: (step: AuthorStep) => void) => {
    const unlisten = await listen<AuthorStep>("collector-data:step", (event) => {
      if (event.payload.chatId === chatId) handler(event.payload);
    });
    return unlisten;
  },
};
export type {
  AuthorReply,
  AuthorRequest,
  AuthorStep,
  Collector,
  CollectorItem,
  CollectorTab,
  DataReply,
  DataRequest,
  DashboardPage,
  DashboardTarget,
  ItemDetail,
  PanelContext,
  PanelResult,
  Proposal,
  SinkConfig,
  SinkState,
  ShareStart,
  WidgetSnapshot,
  LocalWidget,
} from "./types";
