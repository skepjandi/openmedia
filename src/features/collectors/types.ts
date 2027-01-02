import type { WidgetThemeValue } from "./widgetTheme";

export type AlertComparison = "below" | "atOrBelow" | "above" | "atOrAbove";
export interface CollectorAlertRule {
  field: string;
  comparison: AlertComparison;
  threshold: number;
  frequencyMinutes: number;
  enabled: boolean;
}
export type Origin = "official" | "community" | "local";
export type Delta = { text: string; tone: "good" | "bad" | "neutral" };
export interface BackgroundSettings {
  /** Whether this platform can refresh collectors with the app closed. */
  supported: boolean;
  enabled: boolean;
  /** Background App Refresh is off for the app in the system settings (iOS). */
  osBlocked: boolean;
  /** Collectors the user kept out of background refresh. */
  off: string[];
}

export interface CollectorItem {
  id: string;
  /** On the My collectors page: your own collectors always are. */
  added: boolean;
  name: string;
  summary: string;
  homepage: string | null;
  version: string;
  tags: string[];
  origin: Origin;
  hosts: string[];
  maxRequests: number;
  hasRender: boolean;
  defaultMinutes: number;
  minMinutes: number;
  intervalMinutes: number;
  enabled: boolean;
  available: boolean;
  running: boolean;
  lastRun: number | null;
  nextDue: number | null;
  lastStatus: "ok" | "partial" | "failed" | null;
  failures: number;
  paused: boolean;
  lastError: string | null;
  itemCount: number;
  watchCount: number;
  runCount: number;
  firstRun: number | null;
  sparkline: number[];
  headline: { label: string; value: string; delta: Delta | null } | null;
  pages: { id: string; title: string }[];
  widgets: { id: string; name: string; template: string }[];
  fields: {
    name: string;
    label: string;
    type: string;
    unit: string | null;
    track: boolean;
    sensitive: boolean;
  }[];
}
export interface Extract {
  css?: string;
  attr?: string;
  path?: string;
  context?: string;
  pageUrl?: boolean;
  const?: string | number | boolean;
  parse?: { op: string; [key: string]: unknown }[];
  optional?: boolean;
  default?: string | number | boolean;
  join?: string;
  concat?: Extract[];
}
export interface CollectorFieldDef {
  name: string;
  type: "text" | "number" | "bool" | "url" | "image" | "date";
  label: string;
  unit?: string;
  format?: "plain" | "money" | "percent" | "compact";
  sensitive?: boolean;
  track?: boolean;
}
export interface CollectorStep {
  id: string;
  from: "seed" | string;
  urls?: string[];
  format: "html" | "json";
  embedded?: { css?: string; regex?: string; group?: number; all?: boolean };
  links?: {
    css?: string;
    attr?: string;
    path?: string;
    match?: string;
    template?: string;
    limit: number;
  };
  paginate?: {
    next?: Extract;
    param?: string;
    start?: number;
    resume?: { wrapAt: number; endAfterErrors?: number };
    maxPages: number;
  };
  context?: Record<string, Extract>;
  render?: { waitFor: string; timeoutMs: number };
  records?: {
    css?: string;
    path?: string;
    empty?: { css?: string; path?: string };
    extract: Record<string, Extract>;
  };
}
export interface CollectorMetric {
  id: string;
  label: string;
  agg: string;
  field?: string;
  groupBy?: string;
  groupLimit?: number;
  unit?: string;
  format?: string;
  where?: Predicate[];
}
export interface Predicate {
  field: string;
  op: string;
  value?: unknown;
}
export interface DashboardPanelDef {
  id: string;
  type: string;
  title: string;
  span?: number;
  hint?: string;
  [key: string]: unknown;
}
export interface DashboardPageDef {
  id: string;
  title: string;
  panels: DashboardPanelDef[];
}
export interface Collector {
  schema: 2;
  id: string;
  name: string;
  version: string;
  meta: { summary: string; homepage?: string; tags?: string[] };
  source: {
    hosts: string[];
    delayMs?: number;
    maxRequests: number;
    minRecords?: number;
    maxItems?: number;
    window?: boolean;
    steps: CollectorStep[];
  };
  record: { key: string; title?: string; fields: CollectorFieldDef[] };
  schedule: { everyMinutes: number };
  retention?: { days: number };
  metrics: CollectorMetric[];
  dashboard: { pages: DashboardPageDef[]; item?: { chart?: string[]; facts?: string[] } };
  widgets: WidgetDefinition[];
}
export type WidgetTemplate =
  "stat" | "spark" | "metrics" | "list" | "watchlist" | "progress" | "status";
export interface WidgetDefinition {
  id: string;
  name: string;
  description?: string;
  template: WidgetTemplate;
  [key: string]: unknown;
}
export type LocalWidget =
  | {
      kind: "countdown";
      schema: 1;
      id: string;
      name: string;
      label: string;
      target: string;
      showDays: boolean;
      showTime: boolean;
    }
  | {
      kind: "counter";
      schema: 1;
      id: string;
      name: string;
      counters: { id: string; label: string; step: number; goal: number | null }[];
      resetEvery: "never" | "day" | "week";
      /** Buttons on the home-screen widget; false makes it display-only. Default true. */
      interactive?: boolean;
    }
  | {
      kind: "checklist";
      schema: 1;
      id: string;
      name: string;
      items: { id: string; label: string }[];
      resetEvery: "never" | "day" | "week";
      interactive?: boolean;
    };
export type DashboardTarget = { kind: "collector" | "proposal"; id: string };
export interface DashboardPage {
  collectorId: string;
  page: { id: string; title: string };
  pages: { id: string; title: string }[];
  generatedAt: number;
  stale: boolean;
  panels: { id: string; span: number; hint: string | null; result: PanelResult }[];
}
export type Tone = "good" | "bad" | "neutral";
export interface Column {
  field: string | null;
  label: string;
  kind:
    | "text"
    | "number"
    | "money"
    | "percent"
    | "link"
    | "image"
    | "badge"
    | "trend"
    | "change"
    | "date";
  align: "start" | "end";
  sortable: boolean;
}
export type Cell =
  string | number | boolean | null | number[] | { abs: string; pct: string | null; tone: Tone };
export interface RankRow {
  key: string;
  title: string;
  subtitle: string | null;
  image: string | null;
  value: string;
  from: string | null;
  deltaText: string | null;
  tone: Tone;
  at: number;
}
export interface EventRow {
  key: string;
  title: string;
  kind: string;
  field: string | null;
  old: string | null;
  new: string | null;
  date: boolean;
  deltaText: string | null;
  tone: Tone;
  at: number;
  image: string | null;
}
export interface RunRow {
  at: number;
  durationMs: number;
  status: string;
  requests: number;
  records: number;
  new: number;
  changed: number;
  gone: number;
  error: string | null;
}
export type PanelResult =
  | {
      type: "stat";
      title: string;
      value: string | null;
      label: string | null;
      delta: Delta | null;
      spark: number[];
    }
  | {
      type: "chart";
      title: string;
      kind: "line" | "area" | "bar";
      unit: string | null;
      format: string;
      series: { label: string; points: [number, number][] }[];
    }
  | {
      type: "bars";
      title: string;
      unit: string | null;
      format: string;
      rows: { label: string; text: string; value: number; count: number }[];
    }
  | {
      type: "histogram";
      title: string;
      unit: string | null;
      format: string;
      bins: { from: number; to: number; count: number }[];
    }
  | {
      type: "table";
      title: string;
      columns: Column[];
      rows: { key: string; cells: Cell[] }[];
      total: number;
      offset: number;
      pageSize: number;
      facets: { field: string; label: string; options: { value: string; count: number }[] }[];
      searchable: boolean;
      sort: { field: string; dir: "asc" | "desc" } | null;
    }
  | { type: "ranking"; title: string; rows: RankRow[] }
  | { type: "events"; title: string; rows: EventRow[] }
  | { type: "runs"; title: string; rows: RunRow[] }
  | { type: "info"; title: string; rows: { label: string; value: string }[] }
  | { type: "text"; title: string; body: string }
  | { type: "error"; title: string; message: string };
export interface ItemDetail {
  collectorId: string;
  key: string;
  title: string;
  subtitle: string | null;
  image: string | null;
  link: string | null;
  watched: boolean;
  firstSeen: number;
  lastSeen: number;
  gone: boolean;
  facts: { label: string; value: string; date: boolean }[];
  series: {
    field: string;
    label: string;
    unit: string | null;
    format: string;
    points: [number, number][];
    first: string | null;
    latest: string | null;
    min: string | null;
    max: string | null;
    changes: number;
  }[];
  events: EventRow[];
}
export interface PanelContext {
  search?: string;
  sort?: { field: string; dir: "asc" | "desc" };
  facets?: Record<string, string>;
  offset?: number;
}
export interface WidgetEntry {
  collectorId: string;
  collectorName: string;
  widgetId: string;
  name: string;
  template: WidgetDefinition["template"] | LocalWidget["kind"];
  status: "ok" | "stale" | "off" | "error" | "empty";
  updatedAt: number | null;
  nextRunAt: number | null;
  headline: { label: string; value: string; unit: string | null; delta: Delta | null } | null;
  spark: number[];
  tiles: { label: string; value: string; unit: string | null; delta: Delta | null }[];
  rows: {
    title: string;
    subtitle: string | null;
    value: string;
    delta: Delta | null;
    checked?: boolean | null;
    openTarget?: string | null;
  }[];
  /** `progress`: how full the gauge is, 0 to 1, drawn as a bar or a ring. */
  gauge?: { fraction: number; style: "bar" | "ring" } | null;
  /** `status`: the tone of the headline value. */
  tone?: "good" | "bad" | "neutral" | null;
  /** Local counters and checklists: buttons on the home-screen widget (false is display-only). */
  interactive?: boolean | null;
  /** Local counters and checklists: when the numbers reset. */
  resetEvery?: "never" | "day" | "week" | null;
  /** The look the widget asked for, every part filled in; absent for local widgets. */
  theme?: WidgetThemeValue | null;
  target?: string | null;
  showDays?: boolean | null;
  showTime?: boolean | null;
  openTarget?: string | null;
}
export interface WidgetSnapshot {
  schema: number;
  generatedAt: number;
  widgets: WidgetEntry[];
  default: { collectorId: string; widgetId: string } | null;
}
export interface AuthorRequest {
  chatId: string;
  message: string;
  editId: string | null;
  tabIds: string[];
  url: string | null;
}
export interface Proposal {
  id: string;
  collector: Collector;
  editOf: string | null;
  summary: string;
  hosts: string[];
  test: {
    ok: boolean;
    requests: number;
    records: number;
    skipped: number;
    partial: boolean;
    notes: string[];
    error: string | null;
  };
  pages: { id: string; title: string }[];
  widgets: WidgetEntry[];
  warnings: string[];
}
export interface AuthorReply {
  chatId: string;
  text: string;
  proposal: Proposal | null;
}
/** A question about the data one collector has gathered. */
export interface DataRequest {
  chatId: string;
  collectorId: string;
  message: string;
  /** Data the collector read with the signed-in session may be sent to the provider. */
  sessionDataOk: boolean;
}
export interface DataReply {
  chatId: string;
  text: string;
}
export interface ShareStart {
  id: string;
}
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
export interface AuthorStep {
  id: string;
  chatId: string;
  label: string;
  status: "running" | "done" | "failed";
  detail: string | null;
}
export interface CollectorTab {
  id: string;
  title: string | null;
  host: string;
}

/** What the widget assistant proposes: validated in Rust, with a preview over the stored data. */
export type WidgetProposal =
  | { kind: "local"; summary: string; widget: LocalWidget; preview: WidgetEntry }
  | {
      kind: "collector";
      summary: string;
      collectorId: string;
      collectorName: string;
      widget: WidgetDefinition;
      preview: WidgetEntry;
    }
  | { kind: "cannot"; reason: string; suggestion: string | null };
export interface WidgetReply {
  text: string;
  proposal: WidgetProposal | null;
}
