//! The collector format (schema 2): a closed, validated grammar. A collector is data: where to
//! read, what an item is, what to keep per run, what to show and what a phone widget shows. There
//! is no script. Design and every field: `docs/wiki/collectors.md`.

use std::collections::{BTreeMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use super::locate;
use crate::error::{Error, Result};

pub const SCHEMA: u32 = 2;
pub const MARKET_ID_PREFIX: &str = "market.";
pub const OFFICIAL_ID_PREFIX: &str = "market.official.";
pub const LOCAL_ID_PREFIX: &str = "local.";

pub const MIN_INTERVAL_MINUTES: u32 = 15;
pub const CRAWL_MIN_INTERVAL_MINUTES: u32 = 60;
pub const MAX_INTERVAL_MINUTES: u32 = 43_200;
/// A collector that may send more requests than this per run is a crawl and gets the longer floor.
pub const CRAWL_REQUEST_THRESHOLD: u32 = 3;
pub const MIN_DELAY_MS: u32 = 250;
pub const MAX_DELAY_MS: u32 = 5_000;
pub const MAX_REQUESTS: u32 = 1_000;
pub const MAX_ITEMS: u32 = 50_000;
pub const DEFAULT_MAX_ITEMS: u32 = 20_000;
pub const MAX_STEPS: usize = 6;
pub const MAX_FIELDS: usize = 24;
pub const MAX_TRACKED: usize = 8;
pub const MAX_METRICS: usize = 24;
pub const MAX_PAGES: usize = 6;
pub const MAX_PANELS_PER_PAGE: usize = 16;
pub const MAX_PANELS: usize = 40;
pub const MAX_WIDGETS: usize = 4;
const MAX_HOSTS: usize = 4;
const MAX_URL_LEN: usize = 2_000;

static SLUG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:market\.official\.|market\.|local\.)[a-z0-9][a-z0-9-]{0,40}$")
        .unwrap_or_else(|_| unreachable!("static pattern"))
});
static VERSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d{1,4}\.\d{1,4}\.\d{1,4}$").unwrap_or_else(|_| unreachable!()));
static FIELD_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[a-z][a-z0-9_]{0,31}$").unwrap_or_else(|_| unreachable!("static pattern"))
});
static IDENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[a-z][a-z0-9_-]{0,31}$").unwrap_or_else(|_| unreachable!("static pattern"))
});
static HOST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)+$")
        .unwrap_or_else(|_| unreachable!("static pattern"))
});

fn invalid(path: &str, message: impl AsRef<str>) -> Error {
    Error::Collector(format!("{path}: {}", message.as_ref()))
}

fn default_delay() -> u32 {
    400
}
fn default_min_records() -> u32 {
    1
}
fn default_max_items() -> u32 {
    DEFAULT_MAX_ITEMS
}
fn default_retention_days() -> u32 {
    730
}
fn is_false(value: &bool) -> bool {
    !*value
}
fn is_empty<T>(value: &[T]) -> bool {
    value.is_empty()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Collector {
    pub schema: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    pub meta: Meta,
    pub source: Source,
    pub record: Record,
    pub schedule: Schedule,
    #[serde(default)]
    pub retention: Retention,
    #[serde(default, skip_serializing_if = "is_empty")]
    pub metrics: Vec<Metric>,
    pub dashboard: Dashboard,
    #[serde(default, skip_serializing_if = "is_empty")]
    pub widgets: Vec<Widget>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Meta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homepage: Option<String>,
    #[serde(default, skip_serializing_if = "is_empty")]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Source {
    pub hosts: Vec<String>,
    #[serde(default = "default_delay")]
    pub delay_ms: u32,
    pub max_requests: u32,
    #[serde(default = "default_min_records")]
    pub min_records: u32,
    #[serde(default = "default_max_items")]
    pub max_items: u32,
    /// A list that rotates or never ends, read through a bounded window: reaching `maxPages` or
    /// the run budget is the normal end of a run, and no item is ever marked gone.
    #[serde(default, skip_serializing_if = "is_false")]
    pub window: bool,
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    Html,
    Json,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Step {
    pub id: String,
    pub from: String,
    #[serde(default, skip_serializing_if = "is_empty")]
    pub urls: Vec<String>,
    pub format: Format,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub render: Option<Render>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embedded: Option<Embedded>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub links: Option<Links>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paginate: Option<Paginate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub records: Option<StepRecords>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub context: BTreeMap<String, Extract>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Render {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wait_for: Option<String>,
    pub timeout_ms: u32,
}

/// Where the JSON a `json` step reads lives inside the fetched HTML: the text of a `<script>`
/// (`css`), or the first capture group of a pattern (`regex`) such as `window.__STATE__ = (\{.*\});`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Embedded {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub css: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<u32>,
    /// With `css`: every matching element that holds JSON, read as one array (JSON-LD blocks).
    #[serde(default, skip_serializing_if = "is_false")]
    pub all: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Links {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub css: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attr: Option<String>,
    #[serde(default, rename = "match", skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    /// Builds each address from what was read: `{value}` is replaced by the percent-encoded text,
    /// so a list of ids becomes the addresses of their detail pages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    pub limit: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Paginate {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<Next>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub param: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<u32>,
    /// Continue where the last run stopped instead of starting over (`param` pagination of a
    /// `window` collector): the offset reached is kept between runs and starts over at `wrapAt`
    /// or when the list ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume: Option<Resume>,
    pub max_pages: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Resume {
    pub wrap_at: u32,
    /// The site answers an error (a 404 or a 502) instead of an empty page past the last page:
    /// a page that fails in this many runs in a row ends the list and the next run starts over.
    /// Without it the run retries the same page next time, so a passing error costs no progress.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_after_errors: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Next {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub css: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attr: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StepRecords {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub css: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Proof that the page is the real one even with no records (an element the site shows for an
    /// empty list, or a value every genuine answer carries). Zero records beside it is a real
    /// empty result, not a changed layout.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub empty: Option<EmptyMarker>,
    pub extract: BTreeMap<String, Extract>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EmptyMarker {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub css: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

/// Where one value comes from. Exactly one locator: `css` (with an optional `attr`), `attr` alone
/// (an attribute of the record element itself), `path`, `context`, `pageUrl` or `const`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Extract {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub css: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attr: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_url: Option<bool>,
    #[serde(default, rename = "const", skip_serializing_if = "Option::is_none")]
    pub constant: Option<Json>,
    /// Reads every match (every element `css` finds, every value a `[*]` path reaches) and joins
    /// the texts with this separator.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub join: Option<String>,
    /// Builds one text from several extracts (2 to 4), joined with `join` (1 to 8 characters):
    /// a key made of a provider and an id. Only inside `records.extract`; a part that has no
    /// value leaves the whole extract without one.
    #[serde(default, skip_serializing_if = "is_empty")]
    pub concat: Vec<Extract>,
    #[serde(default, skip_serializing_if = "is_empty")]
    pub parse: Vec<Op>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub optional: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<Json>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Decimal {
    Dot,
    Comma,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum Op {
    Trim,
    Collapse,
    Lower,
    Upper,
    #[serde(rename_all = "camelCase")]
    Number {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        decimal: Option<Decimal>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max: Option<f64>,
    },
    Regex {
        pattern: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        group: Option<u32>,
    },
    Replace {
        from: String,
        to: String,
    },
    Map {
        cases: Vec<Case>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        default: Option<Json>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Case {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contains: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equals: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts_with: Option<String>,
    pub to: Json,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Record {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub fields: Vec<FieldDef>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FieldType {
    Text,
    Number,
    Bool,
    Url,
    Image,
    /// A moment as Unix time in milliseconds, shown in the reader's own date format.
    Date,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Display {
    Plain,
    Money,
    Percent,
    Compact,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FieldDef {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: FieldType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<Display>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub track: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub sensitive: bool,
    /// Which direction of change is good news (`down` for a price), for the color of a change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub good_when: Option<Direction>,
}

impl FieldDef {
    pub fn label(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.name)
    }
    pub fn is_numeric(&self) -> bool {
        self.kind == FieldType::Number
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Schedule {
    pub every_minutes: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Retention {
    #[serde(default = "default_retention_days")]
    pub days: u32,
}

impl Default for Retention {
    fn default() -> Self {
        Self {
            days: default_retention_days(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Agg {
    Count,
    Sum,
    Avg,
    Min,
    Max,
    Median,
    Distinct,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SortDir {
    Asc,
    Desc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PredOp {
    Eq,
    Ne,
    Gt,
    Gte,
    Lt,
    Lte,
    Contains,
    StartsWith,
    In,
    Exists,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Predicate {
    pub field: String,
    pub op: PredOp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Json>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Metric {
    pub id: String,
    pub label: String,
    pub agg: Agg,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(default, rename = "where", skip_serializing_if = "is_empty")]
    pub conditions: Vec<Predicate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_limit: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<Display>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub good_when: Option<Direction>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Dashboard {
    pub pages: Vec<Page>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<ItemLayout>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemLayout {
    #[serde(default, skip_serializing_if = "is_empty")]
    pub chart: Vec<String>,
    #[serde(default, skip_serializing_if = "is_empty")]
    pub facts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Page {
    pub id: String,
    pub title: String,
    pub panels: Vec<Panel>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PanelType {
    Stat,
    Chart,
    Bars,
    Histogram,
    Table,
    Ranking,
    Events,
    Runs,
    Info,
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChartKind {
    Line,
    Area,
    Bar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Range {
    #[serde(rename = "7d")]
    Days7,
    #[serde(rename = "30d")]
    Days30,
    #[serde(rename = "90d")]
    Days90,
    #[serde(rename = "1y")]
    Year,
    #[serde(rename = "all")]
    All,
}

impl Range {
    /// Seconds the range reaches back; `None` for everything.
    pub fn seconds(self) -> Option<i64> {
        match self {
            Self::Days7 => Some(7 * 86_400),
            Self::Days30 => Some(30 * 86_400),
            Self::Days90 => Some(90 * 86_400),
            Self::Year => Some(365 * 86_400),
            Self::All => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Window {
    #[serde(rename = "1d")]
    Day,
    #[serde(rename = "7d")]
    Week,
    #[serde(rename = "30d")]
    Month,
    #[serde(rename = "90d")]
    Quarter,
}

impl Window {
    pub fn seconds(self) -> i64 {
        match self {
            Self::Day => 86_400,
            Self::Week => 7 * 86_400,
            Self::Month => 30 * 86_400,
            Self::Quarter => 90 * 86_400,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Rank {
    DropPct,
    RisePct,
    DropAbs,
    RiseAbs,
    AtLow,
    AtHigh,
    MostChanges,
    Highest,
    Lowest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EventKind {
    New,
    Changed,
    Gone,
    Back,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Order {
    Value,
    Label,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scale {
    Linear,
    Log,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sort {
    pub field: String,
    pub dir: SortDir,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ColumnKind {
    Trend,
    Change,
    Min,
    Max,
    Changes,
    FirstSeen,
    LastSeen,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ColumnSpec {
    Name(String),
    Full(ColumnDef),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ColumnDef {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ColumnKind>,
}

impl ColumnSpec {
    pub fn def(&self) -> ColumnDef {
        match self {
            Self::Name(name) => ColumnDef {
                field: Some(name.clone()),
                label: None,
                kind: None,
            },
            Self::Full(def) => def.clone(),
        }
    }
}

/// One element of a dashboard page. A single flat shape keeps the grammar easy to describe to a
/// model; `validate` rejects any field that does not belong to the panel's `type`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Panel {
    pub id: String,
    #[serde(rename = "type")]
    pub panel: PanelType,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metric: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compare: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub good_when: Option<Direction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agg: Option<Agg>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(default, rename = "where", skip_serializing_if = "is_empty")]
    pub conditions: Vec<Predicate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<Display>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ChartKind>,
    #[serde(default, skip_serializing_if = "is_empty")]
    pub metrics: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<Range>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_limit: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<Order>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dir: Option<SortDir>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bins: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<Scale>,
    #[serde(default, skip_serializing_if = "is_empty")]
    pub columns: Vec<ColumnSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<Sort>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<bool>,
    #[serde(default, skip_serializing_if = "is_empty")]
    pub facets: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rank: Option<Rank>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<Window>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    #[serde(default, skip_serializing_if = "is_empty")]
    pub kinds: Vec<EventKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<Direction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WidgetTemplate {
    Stat,
    Spark,
    Metrics,
    List,
    Watchlist,
    /// One metric against a fixed target, as a bar or a ring.
    Progress,
    /// One word for where a metric stands, from ordered thresholds.
    Status,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GaugeStyle {
    Bar,
    Ring,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LevelTone {
    Good,
    Bad,
    Neutral,
}

/// The named accents a widget may use; `auto` follows the platform (Material You on Android 12+,
/// the app's blue elsewhere). Colours come from `shared/widget-theme.json`, never from user text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Accent {
    #[default]
    Auto,
    Blue,
    Green,
    Orange,
    Purple,
    Pink,
    Teal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Density {
    #[default]
    Comfortable,
    Compact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WidgetBackground {
    #[default]
    Default,
    Transparent,
}

/// How a widget looks. A closed set: no free colours, fonts or layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WidgetTheme {
    #[serde(default)]
    pub accent: Accent,
    #[serde(default)]
    pub density: Density,
    #[serde(default)]
    pub background: WidgetBackground,
}

/// A threshold of a `status` widget: from `at` upwards (until the next level) the widget says
/// `label`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StatusLevel {
    pub at: f64,
    pub label: String,
    pub tone: LevelTone,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Tile {
    pub metric: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RankingQuery {
    pub field: String,
    pub rank: Rank,
    #[serde(default = "default_window")]
    pub window: Window,
    #[serde(default, rename = "where", skip_serializing_if = "is_empty")]
    pub conditions: Vec<Predicate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EventsQuery {
    #[serde(default, skip_serializing_if = "is_empty")]
    pub kinds: Vec<EventKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<Direction>,
    #[serde(default = "default_window")]
    pub window: Window,
    #[serde(default, rename = "where", skip_serializing_if = "is_empty")]
    pub conditions: Vec<Predicate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

fn default_window() -> Window {
    Window::Week
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WidgetSource {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ranking: Option<RankingQuery>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub events: Option<EventsQuery>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Widget {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub template: WidgetTemplate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metric: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<Range>,
    #[serde(default, skip_serializing_if = "is_empty")]
    pub tiles: Vec<Tile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<WidgetSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// `progress`: the value that fills the gauge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<f64>,
    /// `progress`: a bar (the default) or a ring.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<GaugeStyle>,
    /// `status`: one to four thresholds, ascending by `at`.
    #[serde(default, skip_serializing_if = "is_empty")]
    pub levels: Vec<StatusLevel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<WidgetTheme>,
}

/// Metric ids every collector has, read from the run summary.
pub const BUILTIN_METRICS: [&str; 6] = [
    "_items",
    "_new",
    "_changed",
    "_gone",
    "_requests",
    "_durationMs",
];

impl Collector {
    /// Parses and validates a collector. Errors name the JSON path of the first problem.
    pub fn parse(json: &str) -> Result<Self> {
        let mut deserializer = serde_json::Deserializer::from_str(json);
        let collector: Self =
            serde_path_to_error::deserialize(&mut deserializer).map_err(|error| {
                let path = error.path().to_string();
                Error::Collector(format!("{path}: {}", error.inner()))
            })?;
        deserializer
            .end()
            .map_err(|_| Error::Collector("unexpected text after the collector".into()))?;
        collector.validate()?;
        Ok(collector)
    }

    pub fn field(&self, name: &str) -> Option<&FieldDef> {
        self.record.fields.iter().find(|field| field.name == name)
    }

    pub fn title_field(&self) -> &str {
        self.record.title.as_deref().unwrap_or(&self.record.key)
    }

    pub fn tracked(&self) -> impl Iterator<Item = &FieldDef> {
        self.record.fields.iter().filter(|field| field.track)
    }

    /// The shortest interval the collector may run at.
    pub fn min_interval(&self) -> u32 {
        if self.source.max_requests > CRAWL_REQUEST_THRESHOLD {
            CRAWL_MIN_INTERVAL_MINUTES
        } else {
            MIN_INTERVAL_MINUTES
        }
    }

    pub fn metric(&self, id: &str) -> Option<&Metric> {
        self.metrics.iter().find(|metric| metric.id == id)
    }

    pub fn has_render(&self) -> bool {
        self.source.steps.iter().any(|step| step.render.is_some())
    }

    pub fn is_local(&self) -> bool {
        self.id.starts_with(LOCAL_ID_PREFIX)
    }

    pub fn validate(&self) -> Result<()> {
        if self.schema != SCHEMA {
            return Err(invalid("schema", format!("must be {SCHEMA}")));
        }
        if !SLUG.is_match(&self.id) {
            return Err(invalid(
                "id",
                "must be market.official.<slug>, market.<slug> or local.<slug> (lowercase letters, digits, dashes)",
            ));
        }
        text(&self.name, "name", 1, 60)?;
        if !VERSION.is_match(&self.version) {
            return Err(invalid("version", "must look like 1.0.0"));
        }
        self.validate_meta()?;
        self.validate_source()?;
        self.validate_record()?;
        if self.schedule.every_minutes < self.min_interval()
            || self.schedule.every_minutes > MAX_INTERVAL_MINUTES
        {
            return Err(invalid(
                "schedule.everyMinutes",
                format!(
                    "must be between {} and {MAX_INTERVAL_MINUTES}",
                    self.min_interval()
                ),
            ));
        }
        if !(90..=3650).contains(&self.retention.days) {
            return Err(invalid("retention.days", "must be between 90 and 3650"));
        }
        self.validate_metrics()?;
        self.validate_dashboard()?;
        self.validate_widgets()
    }

    fn validate_meta(&self) -> Result<()> {
        if let Some(summary) = &self.meta.summary {
            text(summary, "meta.summary", 1, 140)?;
        }
        if let Some(homepage) = &self.meta.homepage {
            let url = parse_https(homepage, "meta.homepage")?;
            if url.host_str().is_none() {
                return Err(invalid("meta.homepage", "needs a host"));
            }
        }
        if self.meta.tags.len() > 6
            || self
                .meta
                .tags
                .iter()
                .any(|tag| !IDENT.is_match(tag) || tag.len() > 24)
        {
            return Err(invalid(
                "meta.tags",
                "at most 6 lowercase tags of letters, digits, dashes",
            ));
        }
        Ok(())
    }

    fn validate_source(&self) -> Result<()> {
        let source = &self.source;
        if source.hosts.is_empty() || source.hosts.len() > MAX_HOSTS {
            return Err(invalid("source.hosts", "list 1 to 4 hostnames"));
        }
        for (index, host) in source.hosts.iter().enumerate() {
            if !host_is_public(host) {
                return Err(invalid(
                    &format!("source.hosts[{index}]"),
                    "must be a lowercase public hostname (no address, port or localhost)",
                ));
            }
        }
        if !(MIN_DELAY_MS..=MAX_DELAY_MS).contains(&source.delay_ms) {
            return Err(invalid(
                "source.delayMs",
                format!("must be between {MIN_DELAY_MS} and {MAX_DELAY_MS}"),
            ));
        }
        if source.max_requests == 0 || source.max_requests > MAX_REQUESTS {
            return Err(invalid(
                "source.maxRequests",
                format!("must be between 1 and {MAX_REQUESTS}"),
            ));
        }
        if source.min_records == 0 || source.min_records > source.max_items {
            return Err(invalid(
                "source.minRecords",
                "must be at least 1 and below maxItems",
            ));
        }
        if source.max_items == 0 || source.max_items > MAX_ITEMS {
            return Err(invalid(
                "source.maxItems",
                format!("must be between 1 and {MAX_ITEMS}"),
            ));
        }
        if source.steps.is_empty() || source.steps.len() > MAX_STEPS {
            return Err(invalid("source.steps", "use 1 to 6 steps"));
        }
        let mut seen: Vec<&str> = Vec::new();
        let mut producing_records = 0;
        for (index, step) in source.steps.iter().enumerate() {
            let path = format!("source.steps[{index}]");
            self.validate_step(step, &path, &seen)?;
            if step.records.is_some() {
                producing_records += 1;
            }
            seen.push(&step.id);
        }
        if producing_records == 0 {
            return Err(invalid("source.steps", "at least one step needs `records`"));
        }
        self.validate_resume_budget()?;
        Ok(())
    }

    /// A collector that resumes must read every input on every run, or the inputs listed last
    /// would never be reached: every step reads seed addresses, and the pages they may read
    /// together fit in `maxRequests`.
    fn validate_resume_budget(&self) -> Result<()> {
        let source = &self.source;
        let resumes = source
            .steps
            .iter()
            .any(|step| step.paginate.as_ref().is_some_and(|p| p.resume.is_some()));
        if !resumes {
            return Ok(());
        }
        let mut worst_case = 0u64;
        for step in &source.steps {
            if step.from != "seed" {
                return Err(invalid(
                    "source.steps",
                    "a collector that resumes reads seed addresses only",
                ));
            }
            let pages = step.paginate.as_ref().map_or(1, |p| u64::from(p.max_pages));
            worst_case += step.urls.len() as u64 * pages;
        }
        if worst_case > u64::from(source.max_requests) {
            return Err(invalid(
                "source.maxRequests",
                format!(
                    "a collector that resumes must fit every step's pages in one run: {worst_case} pages may be read"
                ),
            ));
        }
        Ok(())
    }

    fn validate_step(&self, step: &Step, path: &str, earlier: &[&str]) -> Result<()> {
        if !IDENT.is_match(&step.id) || step.id == "seed" || earlier.contains(&step.id.as_str()) {
            return Err(invalid(
                &format!("{path}.id"),
                "must be a unique lowercase identifier other than `seed`",
            ));
        }
        if step.from == "seed" {
            if step.urls.is_empty() || step.urls.len() > 100 {
                return Err(invalid(
                    &format!("{path}.urls"),
                    "a seed step lists 1 to 100 urls",
                ));
            }
            for (index, url) in step.urls.iter().enumerate() {
                self.check_url(url, &format!("{path}.urls[{index}]"))?;
            }
        } else {
            if !earlier.contains(&step.from.as_str()) {
                return Err(invalid(
                    &format!("{path}.from"),
                    "must be `seed` or the id of an earlier step",
                ));
            }
            if !step.urls.is_empty() {
                return Err(invalid(
                    &format!("{path}.urls"),
                    "only a seed step has urls",
                ));
            }
            let produces_links = self
                .source
                .steps
                .iter()
                .find(|other| other.id == step.from)
                .is_some_and(|other| other.links.is_some());
            if !produces_links {
                return Err(invalid(
                    &format!("{path}.from"),
                    format!("step `{}` has no `links` to read from", step.from),
                ));
            }
        }
        if step.links.is_none() && step.records.is_none() {
            return Err(invalid(path, "a step needs `links`, `records` or both"));
        }
        if let Some(embedded) = &step.embedded {
            if step.format != Format::Json {
                return Err(invalid(
                    &format!("{path}.embedded"),
                    "only a json step reads embedded JSON",
                ));
            }
            validate_embedded(embedded, &format!("{path}.embedded"))?;
        }
        if let Some(render) = &step.render {
            if step.format != Format::Html && step.embedded.is_none() {
                return Err(invalid(
                    &format!("{path}.render"),
                    "only html steps render, or json steps that read `embedded` data",
                ));
            }
            if !(1_000..=30_000).contains(&render.timeout_ms) {
                return Err(invalid(
                    &format!("{path}.render.timeoutMs"),
                    "must be between 1000 and 30000",
                ));
            }
            if let Some(selector) = &render.wait_for {
                locate::check_css(selector, &format!("{path}.render.waitFor"))?;
            }
        }
        if let Some(links) = &step.links {
            self.validate_links(links, step.format, &format!("{path}.links"))?;
        }
        if let Some(paginate) = &step.paginate {
            validate_paginate(paginate, step.format, &format!("{path}.paginate"))?;
            if paginate.resume.is_some() && !self.source.window {
                return Err(invalid(
                    &format!("{path}.paginate.resume"),
                    "only a source with `window: true` resumes",
                ));
            }
        }
        for (name, extract) in &step.context {
            if !FIELD_NAME.is_match(name) {
                return Err(invalid(&format!("{path}.context.{name}"), "bad name"));
            }
            validate_extract(
                extract,
                step.format,
                &format!("{path}.context.{name}"),
                false,
            )?;
            if extract.context.is_some() {
                return Err(invalid(
                    &format!("{path}.context.{name}"),
                    "cannot read context",
                ));
            }
        }
        if let Some(records) = &step.records {
            self.validate_step_records(records, step, &format!("{path}.records"))?;
        }
        Ok(())
    }

    fn check_url(&self, url: &str, path: &str) -> Result<()> {
        let parsed = parse_https(url, path)?;
        let host = parsed.host_str().unwrap_or_default();
        if !self.source.hosts.iter().any(|allowed| allowed == host) {
            return Err(invalid(
                path,
                format!("host `{host}` is not listed in source.hosts"),
            ));
        }
        Ok(())
    }

    fn validate_links(&self, links: &Links, format: Format, path: &str) -> Result<()> {
        match (format, &links.css, &links.path) {
            (Format::Html, Some(css), None) => locate::check_css(css, &format!("{path}.css"))?,
            (Format::Json, None, Some(json_path)) => {
                locate::parse_path(json_path, true)
                    .map_err(|error| invalid(&format!("{path}.path"), error.to_string()))?;
            }
            (Format::Html, ..) => return Err(invalid(path, "an html step's links use `css`")),
            (Format::Json, ..) => return Err(invalid(path, "a json step's links use `path`")),
        }
        if format == Format::Json && links.attr.is_some() {
            return Err(invalid(
                &format!("{path}.attr"),
                "only html links use `attr`",
            ));
        }
        if links.limit == 0 || links.limit > 500 {
            return Err(invalid(
                &format!("{path}.limit"),
                "must be between 1 and 500",
            ));
        }
        if let Some(pattern) = &links.pattern {
            locate::check_regex(pattern, &format!("{path}.match"))?;
        }
        if let Some(template) = &links.template {
            self.validate_link_template(template, &format!("{path}.template"))?;
        }
        Ok(())
    }

    /// A template names exactly one `{value}` and, filled, is a relative address or an HTTPS
    /// address on a declared host.
    fn validate_link_template(&self, template: &str, path: &str) -> Result<()> {
        if template.len() > 300 || template.matches("{value}").count() != 1 {
            return Err(invalid(
                path,
                "must be at most 300 characters and contain `{value}` exactly once",
            ));
        }
        let sample = template.replace("{value}", "x");
        if sample.starts_with('/') && !sample.starts_with("//") {
            return Ok(());
        }
        self.check_url(&sample, path)
    }

    fn validate_step_records(&self, records: &StepRecords, step: &Step, path: &str) -> Result<()> {
        match (step.format, &records.css, &records.path) {
            (Format::Html, Some(css), None) => locate::check_css(css, &format!("{path}.css"))?,
            (Format::Json, None, Some(json_path)) => {
                locate::parse_path(json_path, true)
                    .map_err(|error| invalid(&format!("{path}.path"), error.to_string()))?;
            }
            (Format::Html, ..) => return Err(invalid(path, "an html step's records use `css`")),
            (Format::Json, ..) => return Err(invalid(path, "a json step's records use `path`")),
        }
        if let Some(empty) = &records.empty {
            match (step.format, &empty.css, &empty.path) {
                (Format::Html, Some(css), None) => {
                    locate::check_css(css, &format!("{path}.empty.css"))?;
                }
                (Format::Json, None, Some(json_path)) => {
                    locate::parse_path(json_path, true).map_err(|error| {
                        invalid(&format!("{path}.empty.path"), error.to_string())
                    })?;
                }
                (Format::Html, ..) => {
                    return Err(invalid(
                        &format!("{path}.empty"),
                        "an html step's marker uses `css`",
                    ));
                }
                (Format::Json, ..) => {
                    return Err(invalid(
                        &format!("{path}.empty"),
                        "a json step's marker uses `path`",
                    ));
                }
            }
        }
        if !records.extract.contains_key(&self.record.key) {
            return Err(invalid(
                &format!("{path}.extract"),
                format!("must extract the key field `{}`", self.record.key),
            ));
        }
        for (name, extract) in &records.extract {
            let field_path = format!("{path}.extract.{name}");
            let Some(field) = self.field(name) else {
                return Err(invalid(&field_path, "is not declared in record.fields"));
            };
            validate_extract(extract, step.format, &field_path, true)?;
            if let Some(context) = &extract.context
                && !step.context.contains_key(context)
            {
                return Err(invalid(
                    &field_path,
                    format!("reads context `{context}` which the step does not define"),
                ));
            }
            if matches!(field.kind, FieldType::Number | FieldType::Date)
                && let Some(constant) = &extract.constant
                && !constant.is_number()
            {
                return Err(invalid(&field_path, "const must be a number"));
            }
        }
        Ok(())
    }

    fn validate_record(&self) -> Result<()> {
        let record = &self.record;
        if record.fields.is_empty() || record.fields.len() > MAX_FIELDS {
            return Err(invalid("record.fields", "declare 1 to 24 fields"));
        }
        let mut names = HashSet::new();
        let mut tracked = 0;
        for (index, field) in record.fields.iter().enumerate() {
            let path = format!("record.fields[{index}]");
            if !FIELD_NAME.is_match(&field.name) || !names.insert(field.name.as_str()) {
                return Err(invalid(
                    &format!("{path}.name"),
                    "must be unique, lowercase letters, digits, underscores, starting with a letter",
                ));
            }
            if let Some(label) = &field.label {
                text(label, &format!("{path}.label"), 1, 40)?;
            }
            if let Some(unit) = &field.unit {
                text(unit, &format!("{path}.unit"), 1, 12)?;
            }
            if field.format.is_some_and(|format| format != Display::Plain)
                && field.kind != FieldType::Number
            {
                return Err(invalid(
                    &format!("{path}.format"),
                    "only number fields have a format",
                ));
            }
            if field.track {
                tracked += 1;
                if matches!(field.kind, FieldType::Url | FieldType::Image) {
                    return Err(invalid(
                        &format!("{path}.track"),
                        "url and image fields cannot be tracked",
                    ));
                }
            }
        }
        if tracked > MAX_TRACKED {
            return Err(invalid("record.fields", "track at most 8 fields"));
        }
        let key = self
            .field(&record.key)
            .ok_or_else(|| invalid("record.key", "must name a declared field"))?;
        if !matches!(key.kind, FieldType::Text | FieldType::Number) || key.sensitive {
            return Err(invalid(
                "record.key",
                "must be a non-sensitive text or number field",
            ));
        }
        if let Some(title) = &record.title
            && self
                .field(title)
                .is_none_or(|field| field.kind != FieldType::Text)
        {
            return Err(invalid("record.title", "must name a text field"));
        }
        Ok(())
    }

    fn validate_metrics(&self) -> Result<()> {
        if self.metrics.len() > MAX_METRICS {
            return Err(invalid("metrics", "at most 24 metrics"));
        }
        let mut seen = HashSet::new();
        for (index, metric) in self.metrics.iter().enumerate() {
            let path = format!("metrics[{index}]");
            if !FIELD_NAME.is_match(&metric.id) || !seen.insert(metric.id.as_str()) {
                return Err(invalid(
                    &format!("{path}.id"),
                    "must be a unique lowercase identifier",
                ));
            }
            text(&metric.label, &format!("{path}.label"), 1, 60)?;
            self.check_aggregate(metric.agg, metric.field.as_deref(), &path)?;
            self.check_predicates(&metric.conditions, &format!("{path}.where"))?;
            if let Some(group) = &metric.group_by {
                self.require_field(group, &format!("{path}.groupBy"), &[FieldType::Text])?;
                if metric.agg == Agg::Distinct {
                    return Err(invalid(
                        &format!("{path}.groupBy"),
                        "distinct cannot be grouped",
                    ));
                }
            }
            if metric
                .group_limit
                .is_some_and(|limit| limit == 0 || limit > 20)
            {
                return Err(invalid(
                    &format!("{path}.groupLimit"),
                    "must be between 1 and 20",
                ));
            }
            if metric.group_limit.is_some() && metric.group_by.is_none() {
                return Err(invalid(&format!("{path}.groupLimit"), "needs groupBy"));
            }
        }
        Ok(())
    }

    fn check_aggregate(&self, agg: Agg, field: Option<&str>, path: &str) -> Result<()> {
        match (agg, field) {
            (Agg::Count, None) => Ok(()),
            (Agg::Count, Some(_)) => Err(invalid(&format!("{path}.field"), "count takes no field")),
            (_, None) => Err(invalid(
                &format!("{path}.field"),
                "this aggregate needs a field",
            )),
            (Agg::Distinct, Some(name)) => self.require_field(
                name,
                &format!("{path}.field"),
                &[FieldType::Text, FieldType::Number, FieldType::Bool],
            ),
            (_, Some(name)) => {
                self.require_field(name, &format!("{path}.field"), &[FieldType::Number])
            }
        }
    }

    fn require_field(&self, name: &str, path: &str, kinds: &[FieldType]) -> Result<()> {
        match self.field(name) {
            None => Err(invalid(path, format!("`{name}` is not a declared field"))),
            Some(field) if !kinds.contains(&field.kind) => Err(invalid(
                path,
                format!(
                    "`{name}` is a {:?} field, which is not allowed here",
                    field.kind
                ),
            )),
            Some(_) => Ok(()),
        }
    }

    fn require_tracked(&self, name: &str, path: &str) -> Result<()> {
        self.require_field(name, path, &[FieldType::Number])?;
        if self.field(name).is_some_and(|field| !field.track) {
            return Err(invalid(path, format!("`{name}` must have track: true")));
        }
        Ok(())
    }

    fn check_predicates(&self, predicates: &[Predicate], path: &str) -> Result<()> {
        if predicates.len() > 8 {
            return Err(invalid(path, "at most 8 conditions"));
        }
        for (index, predicate) in predicates.iter().enumerate() {
            let at = format!("{path}[{index}]");
            let field = self
                .field(&predicate.field)
                .ok_or_else(|| invalid(&format!("{at}.field"), "is not a declared field"))?;
            let numeric = matches!(field.kind, FieldType::Number | FieldType::Date);
            match (predicate.op, &predicate.value) {
                (PredOp::Exists | PredOp::Missing, None) => {}
                (PredOp::Exists | PredOp::Missing, Some(_)) => {
                    return Err(invalid(
                        &format!("{at}.value"),
                        "exists/missing take no value",
                    ));
                }
                (_, None) => return Err(invalid(&format!("{at}.value"), "is required")),
                (PredOp::In, Some(Json::Array(values)))
                    if !values.is_empty() && values.len() <= 50 =>
                {
                    if values
                        .iter()
                        .any(|value| value.is_number() != numeric && !value.is_string())
                    {
                        return Err(invalid(&format!("{at}.value"), "wrong value type"));
                    }
                }
                (PredOp::In, Some(_)) => {
                    return Err(invalid(
                        &format!("{at}.value"),
                        "`in` takes a list of 1 to 50 values",
                    ));
                }
                (PredOp::Gt | PredOp::Gte | PredOp::Lt | PredOp::Lte, Some(value)) => {
                    if !numeric || !value.is_number() {
                        return Err(invalid(&at, "comparisons need a number field and a number"));
                    }
                }
                (PredOp::Contains | PredOp::StartsWith, Some(value)) => {
                    if !value.is_string() || numeric {
                        return Err(invalid(
                            &at,
                            "contains/startsWith need a text field and a string",
                        ));
                    }
                }
                (PredOp::Eq | PredOp::Ne, Some(value)) => {
                    let fits = match field.kind {
                        FieldType::Number | FieldType::Date => value.is_number(),
                        FieldType::Bool => value.is_boolean(),
                        _ => value.is_string(),
                    };
                    if !fits {
                        return Err(invalid(
                            &format!("{at}.value"),
                            "does not match the field's type",
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    fn metric_ids(&self) -> HashSet<&str> {
        self.metrics
            .iter()
            .map(|metric| metric.id.as_str())
            .chain(BUILTIN_METRICS)
            .collect()
    }

    fn validate_dashboard(&self) -> Result<()> {
        let pages = &self.dashboard.pages;
        if pages.is_empty() || pages.len() > MAX_PAGES {
            return Err(invalid("dashboard.pages", "use 1 to 6 pages"));
        }
        let mut page_ids = HashSet::new();
        let mut panel_ids = HashSet::new();
        let mut total = 0;
        for (index, page) in pages.iter().enumerate() {
            let path = format!("dashboard.pages[{index}]");
            if !IDENT.is_match(&page.id) || !page_ids.insert(page.id.as_str()) {
                return Err(invalid(
                    &format!("{path}.id"),
                    "must be a unique lowercase identifier",
                ));
            }
            text(&page.title, &format!("{path}.title"), 1, 30)?;
            if page.panels.is_empty() || page.panels.len() > MAX_PANELS_PER_PAGE {
                return Err(invalid(
                    &format!("{path}.panels"),
                    "use 1 to 16 panels per page",
                ));
            }
            total += page.panels.len();
            for (at, panel) in page.panels.iter().enumerate() {
                let panel_path = format!("{path}.panels[{at}]");
                if !panel_ids.insert(panel.id.as_str()) {
                    return Err(invalid(
                        &format!("{panel_path}.id"),
                        "panel ids are unique across pages",
                    ));
                }
                self.validate_panel(panel, &panel_path)?;
            }
        }
        if total > MAX_PANELS {
            return Err(invalid("dashboard.pages", "at most 40 panels in all"));
        }
        if let Some(item) = &self.dashboard.item {
            for name in &item.chart {
                self.require_tracked(name, "dashboard.item.chart")?;
            }
            for name in &item.facts {
                if self.field(name).is_none() {
                    return Err(invalid(
                        "dashboard.item.facts",
                        format!("`{name}` is not a declared field"),
                    ));
                }
            }
        }
        Ok(())
    }

    fn validate_panel(&self, panel: &Panel, path: &str) -> Result<()> {
        if !IDENT.is_match(&panel.id) {
            return Err(invalid(
                &format!("{path}.id"),
                "must be a lowercase identifier",
            ));
        }
        text(&panel.title, &format!("{path}.title"), 1, 60)?;
        if let Some(hint) = &panel.hint {
            text(hint, &format!("{path}.hint"), 1, 140)?;
        }
        if panel.span.is_some_and(|span| !(1..=12).contains(&span)) {
            return Err(invalid(&format!("{path}.span"), "must be between 1 and 12"));
        }
        let allowed = allowed_panel_fields(panel.panel);
        let present = match serde_json::to_value(panel) {
            Ok(Json::Object(map)) => map,
            _ => return Err(invalid(path, "could not be read")),
        };
        for key in present.keys() {
            if !["id", "type", "title", "span", "hint"].contains(&key.as_str())
                && !allowed.contains(&key.as_str())
            {
                return Err(invalid(
                    &format!("{path}.{key}"),
                    format!("is not valid for a {:?} panel", panel.panel).to_lowercase(),
                ));
            }
        }
        self.check_predicates(&panel.conditions, &format!("{path}.where"))?;
        match panel.panel {
            PanelType::Stat => self.validate_stat(panel, path),
            PanelType::Chart => self.validate_chart(panel, path),
            PanelType::Bars => self.validate_bars(panel, path),
            PanelType::Histogram => self.validate_histogram(panel, path),
            PanelType::Table => self.validate_table(panel, path),
            PanelType::Ranking => {
                let (field, limit) = (required(&panel.field, path, "field")?, panel.limit);
                self.require_tracked(field, &format!("{path}.field"))?;
                check_limit(limit, 25, path)?;
                required(&panel.rank, path, "rank")?;
                Ok(())
            }
            PanelType::Events => {
                if let Some(field) = &panel.field {
                    self.require_tracked_any(field, &format!("{path}.field"))?;
                }
                check_limit(panel.limit, 50, path)
            }
            PanelType::Runs => check_limit(panel.limit, 30, path),
            PanelType::Info => Ok(()),
            PanelType::Text => text(
                required(&panel.body, path, "body")?,
                &format!("{path}.body"),
                1,
                1_000,
            ),
        }
    }

    fn require_tracked_any(&self, name: &str, path: &str) -> Result<()> {
        match self.field(name) {
            Some(field) if field.track => Ok(()),
            Some(_) => Err(invalid(path, format!("`{name}` must have track: true"))),
            None => Err(invalid(path, format!("`{name}` is not a declared field"))),
        }
    }

    fn validate_stat(&self, panel: &Panel, path: &str) -> Result<()> {
        match (&panel.metric, panel.agg) {
            (Some(metric), None) => {
                if !self.metric_ids().contains(metric.as_str()) {
                    return Err(invalid(
                        &format!("{path}.metric"),
                        format!("`{metric}` is not a metric"),
                    ));
                }
                if panel.field.is_some() || !panel.conditions.is_empty() {
                    return Err(invalid(path, "a metric stat takes no field or where"));
                }
                if self
                    .metric(metric)
                    .is_some_and(|metric| metric.group_by.is_some())
                {
                    return Err(invalid(
                        &format!("{path}.metric"),
                        "a stat shows one number; use a chart for a grouped metric",
                    ));
                }
                Ok(())
            }
            (None, Some(agg)) => {
                if panel.compare == Some(true) {
                    return Err(invalid(
                        &format!("{path}.compare"),
                        "only a metric stat can compare",
                    ));
                }
                self.check_aggregate(agg, panel.field.as_deref(), path)
            }
            _ => Err(invalid(
                path,
                "a stat has either `metric` or `agg` (+ field)",
            )),
        }
    }

    fn validate_chart(&self, panel: &Panel, path: &str) -> Result<()> {
        if panel.metrics.is_empty() || panel.metrics.len() > 4 {
            return Err(invalid(
                &format!("{path}.metrics"),
                "list 1 to 4 metric ids",
            ));
        }
        let known = self.metric_ids();
        for metric in &panel.metrics {
            if !known.contains(metric.as_str()) {
                return Err(invalid(
                    &format!("{path}.metrics"),
                    format!("`{metric}` is not a metric"),
                ));
            }
        }
        if panel
            .group_limit
            .is_some_and(|limit| limit == 0 || limit > 10)
        {
            return Err(invalid(
                &format!("{path}.groupLimit"),
                "must be between 1 and 10",
            ));
        }
        Ok(())
    }

    fn validate_bars(&self, panel: &Panel, path: &str) -> Result<()> {
        let group = required(&panel.group_by, path, "groupBy")?;
        self.require_field(group, &format!("{path}.groupBy"), &[FieldType::Text])?;
        let agg = *required(&panel.agg, path, "agg")?;
        self.check_aggregate(agg, panel.field.as_deref(), path)?;
        check_limit(panel.limit, 30, path)
    }

    fn validate_histogram(&self, panel: &Panel, path: &str) -> Result<()> {
        let field = required(&panel.field, path, "field")?;
        self.require_field(field, &format!("{path}.field"), &[FieldType::Number])?;
        if panel.bins.is_some_and(|bins| !(3..=30).contains(&bins)) {
            return Err(invalid(&format!("{path}.bins"), "must be between 3 and 30"));
        }
        Ok(())
    }

    fn validate_table(&self, panel: &Panel, path: &str) -> Result<()> {
        if panel.columns.is_empty() || panel.columns.len() > 10 {
            return Err(invalid(&format!("{path}.columns"), "list 1 to 10 columns"));
        }
        for (index, column) in panel.columns.iter().enumerate() {
            self.validate_column(&column.def(), &format!("{path}.columns[{index}]"))?;
        }
        if let Some(sort) = &panel.sort {
            let virtual_sort = matches!(sort.field.as_str(), "firstSeen" | "lastSeen");
            if !virtual_sort && self.field(&sort.field).is_none() {
                return Err(invalid(
                    &format!("{path}.sort.field"),
                    "is not a declared field",
                ));
            }
        }
        if panel.page_size.is_some_and(|size| size == 0 || size > 50) {
            return Err(invalid(
                &format!("{path}.pageSize"),
                "must be between 1 and 50",
            ));
        }
        if panel.facets.len() > 3 {
            return Err(invalid(&format!("{path}.facets"), "at most 3 facets"));
        }
        for facet in &panel.facets {
            self.require_field(facet, &format!("{path}.facets"), &[FieldType::Text])?;
        }
        Ok(())
    }

    fn validate_column(&self, column: &ColumnDef, path: &str) -> Result<()> {
        if let Some(label) = &column.label {
            text(label, &format!("{path}.label"), 1, 40)?;
        }
        match (column.kind, &column.field) {
            (None, Some(field)) => {
                if self.field(field).is_none() {
                    return Err(invalid(
                        &format!("{path}.field"),
                        format!("`{field}` is not a declared field"),
                    ));
                }
                Ok(())
            }
            (None, None) => Err(invalid(path, "a column needs a field or a kind")),
            (Some(ColumnKind::FirstSeen | ColumnKind::LastSeen), None) => Ok(()),
            (Some(ColumnKind::FirstSeen | ColumnKind::LastSeen), Some(_)) => {
                Err(invalid(path, "firstSeen/lastSeen take no field"))
            }
            (Some(_), None) => Err(invalid(
                &format!("{path}.field"),
                "this kind needs a tracked number field",
            )),
            (Some(_), Some(field)) => self.require_tracked(field, &format!("{path}.field")),
        }
    }

    fn validate_widgets(&self) -> Result<()> {
        if self.widgets.len() > MAX_WIDGETS {
            return Err(invalid("widgets", "at most 4 widgets"));
        }
        let mut seen = HashSet::new();
        for (index, widget) in self.widgets.iter().enumerate() {
            let path = format!("widgets[{index}]");
            if !IDENT.is_match(&widget.id) || !seen.insert(widget.id.as_str()) {
                return Err(invalid(
                    &format!("{path}.id"),
                    "must be a unique lowercase identifier",
                ));
            }
            text(&widget.name, &format!("{path}.name"), 1, 40)?;
            if let Some(description) = &widget.description {
                text(description, &format!("{path}.description"), 1, 140)?;
            }
            self.validate_widget(widget, &path)?;
        }
        Ok(())
    }

    fn validate_widget(&self, widget: &Widget, path: &str) -> Result<()> {
        let known = self.metric_ids();
        let metric_ok = |metric: &str, at: &str| {
            if known.contains(metric) {
                Ok(())
            } else {
                Err(invalid(at, format!("`{metric}` is not a metric")))
            }
        };
        let stray = |present: bool, name: &str| {
            if present {
                Err(invalid(
                    &format!("{path}.{name}"),
                    "is not valid for this template",
                ))
            } else {
                Ok(())
            }
        };
        if widget.template != WidgetTemplate::Progress {
            stray(widget.target.is_some(), "target")?;
            stray(widget.style.is_some(), "style")?;
        }
        if widget.template != WidgetTemplate::Status {
            stray(!widget.levels.is_empty(), "levels")?;
        }
        match widget.template {
            WidgetTemplate::Progress => {
                metric_ok(
                    required(&widget.metric, path, "metric")?,
                    &format!("{path}.metric"),
                )?;
                let target = required(&widget.target, path, "target")?;
                if !target.is_finite() || *target <= 0.0 || *target > 1e12 {
                    return Err(invalid(
                        &format!("{path}.target"),
                        "must be a number above 0",
                    ));
                }
                stray(!widget.tiles.is_empty(), "tiles")?;
                stray(widget.source.is_some(), "source")?;
                stray(widget.field.is_some(), "field")?;
                stray(widget.limit.is_some(), "limit")?;
                stray(widget.range.is_some(), "range")?;
            }
            WidgetTemplate::Status => {
                metric_ok(
                    required(&widget.metric, path, "metric")?,
                    &format!("{path}.metric"),
                )?;
                if !(1..=4).contains(&widget.levels.len()) {
                    return Err(invalid(&format!("{path}.levels"), "list 1 to 4 levels"));
                }
                for (index, level) in widget.levels.iter().enumerate() {
                    let at = format!("{path}.levels[{index}]");
                    if !level.at.is_finite() || level.at.abs() > 1e12 {
                        return Err(invalid(&format!("{at}.at"), "must be a number"));
                    }
                    if index > 0 && level.at <= widget.levels[index - 1].at {
                        return Err(invalid(&format!("{at}.at"), "levels ascend by `at`"));
                    }
                    text(&level.label, &format!("{at}.label"), 1, 24)?;
                }
                stray(!widget.tiles.is_empty(), "tiles")?;
                stray(widget.source.is_some(), "source")?;
                stray(widget.field.is_some(), "field")?;
                stray(widget.limit.is_some(), "limit")?;
                stray(widget.range.is_some(), "range")?;
            }
            WidgetTemplate::Stat | WidgetTemplate::Spark => {
                metric_ok(
                    required(&widget.metric, path, "metric")?,
                    &format!("{path}.metric"),
                )?;
                stray(!widget.tiles.is_empty(), "tiles")?;
                stray(widget.source.is_some(), "source")?;
                stray(widget.field.is_some(), "field")?;
                stray(widget.limit.is_some(), "limit")?;
                stray(
                    widget.range.is_some() && widget.template == WidgetTemplate::Stat,
                    "range",
                )?;
                if widget.range == Some(Range::All) || widget.range == Some(Range::Year) {
                    return Err(invalid(&format!("{path}.range"), "use 7d, 30d or 90d"));
                }
            }
            WidgetTemplate::Metrics => {
                if !(2..=4).contains(&widget.tiles.len()) {
                    return Err(invalid(&format!("{path}.tiles"), "list 2 to 4 tiles"));
                }
                for tile in &widget.tiles {
                    metric_ok(&tile.metric, &format!("{path}.tiles"))?;
                }
                stray(widget.metric.is_some(), "metric")?;
                stray(widget.source.is_some(), "source")?;
                stray(widget.field.is_some(), "field")?;
                stray(widget.range.is_some(), "range")?;
                stray(widget.limit.is_some(), "limit")?;
            }
            WidgetTemplate::List => {
                let source = required(&widget.source, path, "source")?;
                match (&source.ranking, &source.events) {
                    (Some(ranking), None) => {
                        self.require_tracked(
                            &ranking.field,
                            &format!("{path}.source.ranking.field"),
                        )?;
                        self.check_predicates(
                            &ranking.conditions,
                            &format!("{path}.source.ranking.where"),
                        )?;
                        check_limit(ranking.limit, 25, path)?;
                    }
                    (None, Some(events)) => {
                        if let Some(field) = &events.field {
                            self.require_tracked_any(
                                field,
                                &format!("{path}.source.events.field"),
                            )?;
                        }
                        self.check_predicates(
                            &events.conditions,
                            &format!("{path}.source.events.where"),
                        )?;
                        check_limit(events.limit, 50, path)?;
                    }
                    _ => {
                        return Err(invalid(
                            &format!("{path}.source"),
                            "give exactly one of `ranking` or `events`",
                        ));
                    }
                }
                if widget.limit.is_some_and(|limit| limit == 0 || limit > 8) {
                    return Err(invalid(&format!("{path}.limit"), "must be between 1 and 8"));
                }
                stray(widget.metric.is_some(), "metric")?;
                stray(!widget.tiles.is_empty(), "tiles")?;
                stray(widget.field.is_some(), "field")?;
                stray(widget.range.is_some(), "range")?;
            }
            WidgetTemplate::Watchlist => {
                self.require_tracked(
                    required(&widget.field, path, "field")?,
                    &format!("{path}.field"),
                )?;
                if widget.limit.is_some_and(|limit| limit == 0 || limit > 8) {
                    return Err(invalid(&format!("{path}.limit"), "must be between 1 and 8"));
                }
                stray(widget.metric.is_some(), "metric")?;
                stray(!widget.tiles.is_empty(), "tiles")?;
                stray(widget.source.is_some(), "source")?;
                stray(widget.range.is_some(), "range")?;
            }
        }
        Ok(())
    }

    /// Checks everything a shared collector needs on top of being valid: a community id, a
    /// summary and a homepage.
    pub fn validate_for_share(&self) -> Result<()> {
        if !self.id.starts_with(MARKET_ID_PREFIX) || self.id.starts_with(OFFICIAL_ID_PREFIX) {
            return Err(invalid("id", "a shared collector has a market.<slug> id"));
        }
        if self.meta.summary.as_deref().is_none_or(str::is_empty) {
            return Err(invalid("meta.summary", "is required to share"));
        }
        if self.meta.homepage.as_deref().is_none_or(str::is_empty) {
            return Err(invalid("meta.homepage", "is required to share"));
        }
        self.validate()
    }
}

fn allowed_panel_fields(panel: PanelType) -> &'static [&'static str] {
    match panel {
        PanelType::Stat => &[
            "metric", "compare", "goodWhen", "agg", "field", "where", "format",
        ],
        PanelType::Chart => &["kind", "metrics", "range", "groupLimit"],
        PanelType::Bars => &[
            "groupBy", "agg", "field", "where", "order", "dir", "limit", "format",
        ],
        PanelType::Histogram => &["field", "bins", "scale", "where"],
        PanelType::Table => &["columns", "where", "sort", "pageSize", "search", "facets"],
        PanelType::Ranking => &["field", "rank", "window", "where", "limit"],
        PanelType::Events => &["kinds", "field", "direction", "window", "where", "limit"],
        PanelType::Runs => &["limit"],
        PanelType::Info => &[],
        PanelType::Text => &["body"],
    }
}

fn required<'a, T>(value: &'a Option<T>, path: &str, name: &str) -> Result<&'a T> {
    value
        .as_ref()
        .ok_or_else(|| invalid(&format!("{path}.{name}"), "is required"))
}

fn check_limit(limit: Option<u32>, max: u32, path: &str) -> Result<()> {
    if limit.is_some_and(|limit| limit == 0 || limit > max) {
        return Err(invalid(
            &format!("{path}.limit"),
            format!("must be between 1 and {max}"),
        ));
    }
    Ok(())
}

fn text(value: &str, path: &str, min: usize, max: usize) -> Result<()> {
    let count = value.chars().count();
    if count < min || count > max || value.chars().any(|char| char.is_control() && char != '\n') {
        return Err(invalid(
            path,
            format!("must be {min} to {max} plain characters"),
        ));
    }
    Ok(())
}

fn parse_https(value: &str, path: &str) -> Result<url::Url> {
    let url = url::Url::parse(value).map_err(|_| invalid(path, "is not a valid URL"))?;
    if value.len() > MAX_URL_LEN
        || url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || url.fragment().is_some()
    {
        return Err(invalid(
            path,
            "must be an https URL without credentials, port or fragment",
        ));
    }
    Ok(url)
}

/// A lowercase DNS name with at least one dot. Addresses, `localhost` and local-network suffixes
/// are refused here; the fetcher also refuses names that resolve to a private address.
pub fn host_is_public(host: &str) -> bool {
    HOST.is_match(host)
        && host.len() <= 253
        && host.parse::<std::net::IpAddr>().is_err()
        && !host.ends_with(".local")
        && !host.ends_with(".internal")
        && !host.ends_with(".lan")
        && !host.ends_with(".localhost")
        && !host
            .chars()
            .all(|char| char.is_ascii_digit() || char == '.')
}

fn validate_paginate(paginate: &Paginate, format: Format, path: &str) -> Result<()> {
    if paginate.max_pages == 0 || paginate.max_pages > 100 {
        return Err(invalid(
            &format!("{path}.maxPages"),
            "must be between 1 and 100",
        ));
    }
    match (&paginate.next, &paginate.param) {
        (Some(next), None) => {
            if paginate.start.is_some() {
                return Err(invalid(
                    &format!("{path}.start"),
                    "only `param` pagination has start",
                ));
            }
            if paginate.resume.is_some() {
                return Err(invalid(
                    &format!("{path}.resume"),
                    "only `param` pagination resumes",
                ));
            }
            match (format, &next.css, &next.path) {
                (Format::Html, Some(css), None) => {
                    locate::check_css(css, &format!("{path}.next.css"))
                }
                (Format::Json, None, Some(json_path)) => locate::parse_path(json_path, false)
                    .map(|_| ())
                    .map_err(|error| invalid(&format!("{path}.next.path"), error.to_string())),
                (Format::Html, ..) => Err(invalid(
                    &format!("{path}.next"),
                    "html pagination uses `css`",
                )),
                (Format::Json, ..) => Err(invalid(
                    &format!("{path}.next"),
                    "json pagination uses `path`",
                )),
            }
        }
        (None, Some(param)) => {
            if !IDENT.is_match(param) {
                return Err(invalid(
                    &format!("{path}.param"),
                    "must be a plain query parameter name",
                ));
            }
            if paginate.start.is_some_and(|start| start > 1_000_000) {
                return Err(invalid(&format!("{path}.start"), "is too large"));
            }
            if let Some(resume) = &paginate.resume
                && !(2..=100_000).contains(&resume.wrap_at)
            {
                return Err(invalid(
                    &format!("{path}.resume.wrapAt"),
                    "must be between 2 and 100000",
                ));
            }
            if let Some(resume) = &paginate.resume
                && resume
                    .end_after_errors
                    .is_some_and(|runs| !(1..=10).contains(&runs))
            {
                return Err(invalid(
                    &format!("{path}.resume.endAfterErrors"),
                    "must be between 1 and 10",
                ));
            }
            Ok(())
        }
        _ => Err(invalid(path, "give exactly one of `next` or `param`")),
    }
}

fn validate_embedded(embedded: &Embedded, path: &str) -> Result<()> {
    match (&embedded.css, &embedded.regex) {
        (Some(css), None) => locate::check_css(css, &format!("{path}.css"))?,
        (None, Some(pattern)) => {
            let regex = locate::check_regex(pattern, &format!("{path}.regex"))?;
            if regex.captures_len() < 2 {
                return Err(invalid(
                    &format!("{path}.regex"),
                    "needs a capture group around the JSON",
                ));
            }
            if embedded
                .group
                .is_some_and(|group| group == 0 || group as usize >= regex.captures_len())
            {
                return Err(invalid(
                    &format!("{path}.group"),
                    "the pattern has no such group",
                ));
            }
        }
        _ => return Err(invalid(path, "give exactly one of css or regex")),
    }
    if embedded.all && embedded.css.is_none() {
        return Err(invalid(&format!("{path}.all"), "only works with css"));
    }
    if embedded.group.is_some() && embedded.regex.is_none() {
        return Err(invalid(&format!("{path}.group"), "only works with regex"));
    }
    Ok(())
}

fn validate_extract(extract: &Extract, format: Format, path: &str, in_record: bool) -> Result<()> {
    if !extract.concat.is_empty() {
        return validate_concat(extract, format, path, in_record);
    }
    let locators = [
        extract.css.is_some() || (extract.attr.is_some() && extract.css.is_none()),
        extract.path.is_some(),
        extract.context.is_some(),
        extract.page_url == Some(true),
        extract.constant.is_some(),
    ]
    .into_iter()
    .filter(|present| *present)
    .count();
    if locators != 1 {
        return Err(invalid(
            path,
            "give exactly one of css (with optional attr), attr, path, context, pageUrl or const",
        ));
    }
    if extract.page_url == Some(false) {
        return Err(invalid(
            &format!("{path}.pageUrl"),
            "use true or leave it out",
        ));
    }
    if extract.attr.is_some() && extract.path.is_some() {
        return Err(invalid(
            &format!("{path}.attr"),
            "cannot be combined with path",
        ));
    }
    match (
        format,
        extract.css.is_some() || extract.attr.is_some(),
        extract.path.is_some(),
    ) {
        (Format::Json, true, _) => {
            return Err(invalid(
                path,
                "a json step reads values with `path`, not css/attr",
            ));
        }
        (Format::Html, _, true) => {
            return Err(invalid(
                path,
                "an html step reads values with css/attr, not `path`",
            ));
        }
        _ => {}
    }
    if extract.attr.is_some() && extract.css.is_none() && !in_record {
        return Err(invalid(
            path,
            "an attribute of the element itself only works inside records",
        ));
    }
    if let Some(css) = &extract.css {
        locate::check_css(css, &format!("{path}.css"))?;
    }
    if let Some(attr) = &extract.attr
        && (attr.is_empty()
            || attr.len() > 40
            || !attr
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ':'))
    {
        return Err(invalid(
            &format!("{path}.attr"),
            "must be a plain attribute name",
        ));
    }
    if let Some(json_path) = &extract.path {
        locate::parse_path(json_path, extract.join.is_some())
            .map_err(|error| invalid(&format!("{path}.path"), error.to_string()))?;
    }
    if let Some(join) = &extract.join {
        if extract.css.is_none() && extract.path.is_none() {
            return Err(invalid(
                &format!("{path}.join"),
                "only works with css or path",
            ));
        }
        if join.is_empty() || join.chars().count() > 8 {
            return Err(invalid(
                &format!("{path}.join"),
                "must be 1 to 8 characters",
            ));
        }
    }
    if extract.parse.len() > 8 {
        return Err(invalid(&format!("{path}.parse"), "at most 8 operations"));
    }
    for (index, op) in extract.parse.iter().enumerate() {
        validate_op(op, &format!("{path}.parse[{index}]"))?;
    }
    Ok(())
}

fn validate_concat(extract: &Extract, format: Format, path: &str, in_record: bool) -> Result<()> {
    if !in_record {
        return Err(invalid(
            &format!("{path}.concat"),
            "only works inside records.extract",
        ));
    }
    let others = [
        extract.css.is_some(),
        extract.attr.is_some(),
        extract.path.is_some(),
        extract.context.is_some(),
        extract.page_url.is_some(),
        extract.constant.is_some(),
    ];
    if others.into_iter().any(|present| present) {
        return Err(invalid(
            path,
            "concat cannot be combined with another locator",
        ));
    }
    if !(2..=4).contains(&extract.concat.len()) {
        return Err(invalid(&format!("{path}.concat"), "list 2 to 4 parts"));
    }
    match extract.join.as_deref() {
        Some(join) if join.chars().count() == 1 && join != "\\" && !join.trim().is_empty() => {}
        _ => {
            return Err(invalid(
                &format!("{path}.join"),
                "concat needs a separator of one character that is neither a backslash nor whitespace",
            ));
        }
    }
    for (index, part) in extract.concat.iter().enumerate() {
        if !part.concat.is_empty() {
            return Err(invalid(
                &format!("{path}.concat[{index}]"),
                "a part cannot itself be a concat",
            ));
        }
        validate_extract(part, format, &format!("{path}.concat[{index}]"), in_record)?;
    }
    if extract.parse.len() > 8 {
        return Err(invalid(&format!("{path}.parse"), "at most 8 operations"));
    }
    for (index, op) in extract.parse.iter().enumerate() {
        validate_op(op, &format!("{path}.parse[{index}]"))?;
    }
    Ok(())
}

fn validate_op(op: &Op, path: &str) -> Result<()> {
    match op {
        Op::Regex { pattern, group } => {
            let regex = locate::check_regex(pattern, &format!("{path}.pattern"))?;
            if group.is_some_and(|group| group as usize >= regex.captures_len()) {
                return Err(invalid(
                    &format!("{path}.group"),
                    "the pattern has no such group",
                ));
            }
            Ok(())
        }
        Op::Replace { from, .. } => {
            if from.is_empty() || from.len() > 100 {
                return Err(invalid(
                    &format!("{path}.from"),
                    "must be 1 to 100 characters",
                ));
            }
            Ok(())
        }
        Op::Map { cases, .. } => {
            if cases.is_empty() || cases.len() > 20 {
                return Err(invalid(&format!("{path}.cases"), "list 1 to 20 cases"));
            }
            for (index, case) in cases.iter().enumerate() {
                let matchers = [&case.contains, &case.equals, &case.starts_with]
                    .iter()
                    .filter(|matcher| matcher.is_some())
                    .count();
                if matchers != 1 {
                    return Err(invalid(
                        &format!("{path}.cases[{index}]"),
                        "give exactly one of contains, equals, startsWith",
                    ));
                }
            }
            Ok(())
        }
        Op::Number { min, max, .. } => {
            if let (Some(min), Some(max)) = (min, max)
                && min > max
            {
                return Err(invalid(path, "min is above max"));
            }
            Ok(())
        }
        _ => Ok(()),
    }
}
