# Collectors

> **Status: Rebuilt (v3, schema 2).** This page replaces the first collector design (single-value readings, injected page widgets, HTML dashboards). Nothing from that design is kept except the Pro sink transports, the share Worker hand-off and the native plugin plumbing. The verification record at the end says what has and has not been run.

## What it is

A **collector** is a data scraper that lives in the app like a recipe does. It reads a website or an API **while the app is open**, on an interval the user picks (every 15 minutes up to every 30 days, for example every 5 hours or every 24 hours), keeps what it reads on the device, and shows it as its own **dashboard**: charts, tables, rankings, a feed of what changed, and a page for every item with its full history. Examples: every product on a computer shop with its price history, a crypto price board, a job board's new postings.

Every collector is one JSON file with six parts: `source` (where and how to read), `record` (what an item is), `metrics` (aggregates kept per run), `dashboard` (what to show), `widgets` (what a phone home-screen widget shows) and `schedule`. Like recipes, collectors are **data, not code**: a closed grammar, parsed and validated in Rust, no script.

| Tier | Where it lives | Who checks | Who may use it |
|---|---|---|---|
| Official | `collectors/official/`, bundled in the app | Maintainer, in the pull request; fixture test required | Everyone |
| Community | `collectors/community/`, bundled in the app | Maintainer, in the pull request | Everyone |
| Local | the profile's `collectors.db`, written after the user accepts the assistant's preview | The user | Pro on iOS, Android and macOS; free on Windows and Linux |

There is no catalogue server. A shared collector reaches everyone through a reviewed pull request and the next release. Collected data never leaves the device except through a Pro sink the user configured, a Pro export, or, when the user asks a question in the dashboard's chat, the rows that question needs, sent to the user's own AI provider (never fields flagged `sensitive`; see [AI Assistant: questions about collected data](./ai-assistant.md#questions-about-collected-data)).

## Decisions

1. **Local storage, for everyone.** One SQLite file per profile (`collectors.db`). No account, no database of ours.
2. **Collect while the app is open, and in a short OS background slice.** A timer ticks once a minute while the app runs and the shell asks for a tick when it comes to the foreground; every due collector runs once, with no back-fill. A refresh the OS starts without a window (the Android WorkManager job; the iOS task is issue #625), only when the user switched **Keep widgets fresh in the background** on (off by default, with a per-collector switch), calls `background::run_due` (`src-tauri/src/background.rs`), which runs the due collectors of the **active profile** through `BackgroundRuntime` within the time the OS granted. Collectors with a `render` step are skipped there (they need the app's hidden page view), as a skip and not a failure, so they never count towards the three-failures pause; they refresh on the next foreground run (`Item.hasRender` tells the widget why such data is old). Sinks and their credentials are never touched in the background: rows stay in the outbox and leave on the next foreground run. The plan is the last answer the store gave, kept in `entitlement.cache` in the app data folder; none known means the free tier. A run cut off by its time limit keeps what it read and is stored as `Partial`. Home-screen widgets show the last data the app saved and say how old it is.
3. **Collectors are Pro.** Without Pro on iOS, Android and macOS a Free user cannot add or switch on any collector (library or their own), open its dashboard, run it, use the assistant, the data chat, export or sinks; stored data is kept untouched and returns with Pro. The Pro cap is 25 active. Windows and Linux are fully free. Local widgets (countdown, counter, checklist) are not collectors and keep their own 3 free / 8 Pro cap.
4. **Collectors read; they never act.** No click, submit, typing or form post. A crawl follows only links the page offers, on the hosts the collector declared.
5. **No script.** Extraction is CSS selectors and JSON paths plus a closed list of transforms. The assistant has full freedom inside the grammar (any number of steps, fields, metrics, panels and widgets) and none outside it.
6. **Changes, not copies.** The store keeps each item's latest values, a row only when a tracked field changes, and a per-run summary. A 2,000-item shop scanned daily costs a few thousand rows a month.
7. **Politeness is enforced in Rust**, not by the collector: a request floor of 250 ms between requests, a run budget, one crawl at a time, the 15 minute interval floor (60 minutes for a crawl of more than three requests), up to four tries of a page with a growing pause that honours `Retry-After`, and a stop when a site keeps turning pages away ([Blocked sites, retries and stuck runs](#blocked-sites-retries-and-stuck-runs)).

## Format (schema 2)

The complete first official collector is `collectors/official/nanotek-lk.json` (Nanotek, a computer shop in Sri Lanka: ~2,000 products, price history per item). It is the reference example for the assistant and is embedded in its prompt.

### Reviewed source expansion

The bundled catalog includes `market.official.usgs-significant-earthquakes`, a one-request JSON
reader for the USGS significant-earthquakes GeoJSON feed. The USGS documents the GeoJSON summary
format and provides a stable feed URL without authentication. The collector keeps event id,
location, magnitude, event time and depth and links to USGS's event page. Its saved fixture is
synthetic, not a captured event. The source was selected for public science and safety utility,
documented availability, and a no-account/no-cookie feed.

The collector (version 1.3.0) also keeps each event's significance, felt reports, PAGER alert, review status (automatic or reviewed), tsunami flag, region and expected impact, tracks the ones that change as an event is reviewed, shows them on an Insights page (magnitude histogram, regions, alert levels, most-felt, revisions) and declares `records.empty` (`metadata`) so a month with no significant event is an empty result and not a failure. It offers four widgets: `strongest` (a `list` of the month's five strongest events by current magnitude, with the expected damage from the PAGER alert as the subtitle; it fills from the first run), `latest` (a `list` of newly reported events of the past 7 days with their magnitude; the first run is a baseline, so it fills from the second run on), `strength` (a `status` of the month's largest magnitude: Moderate below 6, Strong from 6, Major from 7, Great from 8) and `summary` (a `metrics` grid of quakes, strongest magnitude, damage alerts and felt reports).

RSS/Atom is not added to schema 2. Feed formats have extension points and namespace/XHTML behavior
that would expand the parser grammar; secure XML additionally needs explicit entity/DTD policy,
depth and byte/item caps, feed-specific link resolution and matching Rust/Worker validators. The
USGS feed has a documented JSON representation, so XML would add a larger attack surface without
an added useful source in this review. Revisit only with a specific feed whose value and terms
justify a strict bounded RSS 2.0/Atom subset and Worker parity.
The second, `collectors/official/tecroot-lk.json` (TecRoot, a game and audio store in Sri Lanka), is the reference for a site behind a browser check and for `render`: Cloudflare turns its plain reads away, so both steps render, and a collector that renders cannot run on Windows or Linux. On macOS the hidden view clears the check by itself within seconds, because it sends the web engine's own user agent (see below); where it does not, open the site once in a tab of the profile first. The shop lists about 4,100 products on 211 category pages (December 2026), so the run is budgeted at 260 requests and 100 pages per category.


The next, `reelfren-catalogue.json` (ReelFren, an aggregator of about 60 short-drama providers), is the reference for **a catalogue too big for one run**, for **lists that never end**, and for **keys that need two values**. `reelfren.net` itself answers a plain `GET` with a Cloudflare challenge, but `https://api.reelfren.net/api/home?provider=<name>&offset=<n>` (plus `&category=<id>`; the category ids of a provider are in `/api/explore?provider=<name>`), the address the site's own pages call, answers one without a browser (no cookie, no key; `/api/search` and `/api/detail` answer 401 and are not used). Measured in December 2026 with plain reads: about 40 providers end their list with an empty page (36 of them within 100 pages, about 11,800 titles); three more (`flextv`, `loveshots`, `sereal`) answer a 502 past their last page, which cannot be told from an outage; the rest never end, because the API answers any offset (even 20,000) with filler or a repeat, and some resume with new titles after pages with nothing new. A provider list can run to 590 pages and DramaBox's own list holds only 30 titles while its 60 categories hold well over 1,500, so the whole catalogue is several thousand requests, more than the 1,000 a run may make. The collector is therefore one **window** (see below) of 181 lists (59 provider lists, DramaBox's 60 categories, 62 categories of 13 other providers): each run reads the next stretch of every list (934 requests a run, daily) and carries on from there, so the titles only accumulate and nothing is marked gone; *Last seen* says when a title was last in a list it read. A list that ends starts over; the three that end in an error (`flextv`, `sereal`, `loveshots`) start over after the same page fails in two runs in a row (`endAfterErrors`), so a run that reaches one of those ends is still `ok` (the collector declared the error to be that list's end; the failed request is noted), and a list that grows is still read; the others stop at an offset ceiling (`wrapAt`: 2,000 for the long lists, 600 for categories, 200 for the loops), which is a measured guess, not something the site says, so this is **as much as the format allows, not everything**. Not read: `/api/search` and `/api/detail` (they need an authorisation we do not have) and the 18 `flareflow` categories (they repeat its default list). The same id often appears under two providers: sometimes the same drama (same id and title), sometimes a different one (`candyjar`, `joyreels`, `sarostv` reuse small numbers), so the key is `provider:id`, built with `concat`. The `robots.txt` of `reelfren.net` and of the API host sit behind the same challenge and could not be read; the mirror `reelfren.com/robots.txt` allows every path for every agent and sets `Content-Signal: search=yes, ai-train=no`. Pictures (about 56 provider CDNs, many signed) and page links (the address carries a slug the API does not give) are not kept; the synopsis is kept up to the engine's 500 characters.

```json
{
  "schema": 2,
  "id": "market.official.nanotek-lk",
  "name": "Nanotek price tracker",
  "version": "1.0.0",
  "meta": { "summary": "Price and stock history for every product on nanotek.lk.", "homepage": "https://www.nanotek.lk/", "tags": ["shopping", "prices"] },
  "source": { "hosts": ["www.nanotek.lk"], "delayMs": 400, "maxRequests": 320, "minRecords": 100, "steps": [ ... ] },
  "record": { "key": "id", "title": "name", "fields": [ ... ] },
  "schedule": { "everyMinutes": 1440 },
  "retention": { "days": 730 },
  "metrics": [ ... ],
  "dashboard": { "pages": [ ... ], "item": { ... } },
  "widgets": [ ... ]
}
```

Ids: `market.official.<slug>` (bundled, official), `market.<slug>` (bundled, community), `local.<slug>` (the user's). Names ≤ 60 chars, `meta.summary` 1 to 140 characters (required for shared collectors), `meta.homepage` an HTTPS URL (required for shared collectors). Every object is `deny_unknown_fields`.

### `source`: a small crawl

```json
{
  "hosts": ["www.nanotek.lk"],
  "delayMs": 400,
  "maxRequests": 320,
  "minRecords": 100,
  "steps": [
    { "id": "categories", "from": "seed", "urls": ["https://www.nanotek.lk/"], "format": "html",
      "links": { "css": "a[href*='/category/']", "attr": "href", "match": "/category/[a-z0-9-]+$", "limit": 60 } },
    { "id": "products", "from": "categories", "format": "html",
      "paginate": { "next": { "css": "a[rel=next]", "attr": "href" }, "maxPages": 40 },
      "records": { "css": "li.ty-catPage-productListItem", "extract": { "id": { "css": "button[data-product-id]", "attr": "data-product-id" }, "...": "..." } } }
  ]
}
```

- `hosts`: 1 to 4 lower-case hostnames. Every request URL must be HTTPS and on one of them, checked in Rust for seed URLs, discovered links and pagination alike. They are shown to the user before the collector is switched on (the host sees the device's address).
- `delayMs` (250 to 5000, default 400), `maxRequests` (1 to 1000: the run's hard budget; a run that hits it is `partial`), `minRecords` (default 1: fewer records fails the run, the guard against a layout change).
- `steps` (1 to 6) run in order. A step's input is `from: "seed"` (its literal `urls`, 1 to 100) or the URLs another earlier step's `links` produced. A step may have `links`, `records` or both.
- `format`: `html` (CSS selectors, parsed with `scraper`) or `json` (paths).
- `embedded` (a `json` step only): the fetched page is HTML and the JSON is inside it: `{ "css": "script#__NEXT_DATA__" }` (the text of a script block; `all: true` with a selector reads every block that parses, as one array, for JSON-LD) or `{ "regex": "...", "group": 1 }` (the capture group of a pattern, which must be plain JSON). Everything else the step declares (`records`, `links`, `paginate`, `context`) then reads that JSON. It may carry `render` when the block only exists in the rendered page. `locate::embedded_json`.
- `links` (`css`+`attr` for HTML, `path` for JSON; optional `match` regex that must match the resolved URL; optional `template`; `limit` ≤ 500): URLs for later steps. Resolved against the page URL, fragment removed, de-duplicated, host-checked. A `template` (`"https://host/api/items/{value}.json"` or `"/items/{value}"`, `{value}` exactly once) builds each address from the text or number read, percent-encoded so a value cannot add path segments or a query; the finished address goes through the same https and host checks, and `match` tests it. This is how a list of ids becomes the pages a later step reads, and how a page's own build id (`links.path` `buildId`) is read at run time instead of being copied into a URL that rotates.
- `paginate`: `{ "next": <Extract>, "maxPages": 1..100 }` follows the next-page URL the page offers, or `{ "param": "page", "start": 1, "maxPages": N }` appends `?page=N` with a counter (never collected data). Stops at a page with no records, no next link or a 404. A next link on a host outside `source.hosts` is not followed and leaves the list not complete. A list that still has a next page when `maxPages` is reached is **not complete**: the run is `partial` with a note and marks nothing gone, unless the source is a `window`. `resume: { "wrapAt": N, "endAfterErrors": R }` (with `param`, only in a `window` source) keeps, per list, the offset the run reached and starts the next run there; at the end of the list or at offset `N` the next run starts over. A page that cannot be read is retried by the next run; only with `endAfterErrors` does the same page failing in `R` runs in a row (1 to 10) end the list, for a site that answers an error past its last page; such a failed request past the list's first page is the declared end of that list, so it does not make the run `partial`; a failure on the first page is never an end and still does. See [Windows](#windows).
- `context`: named page-level values (`"context": {"category": {"css":"h1"}}`) read once per page and available to its records as `{"context":"category"}`.
- `render` (HTML only): `{ "waitFor": "css", "timeoutMs": 15000 }` loads the page in a hidden webview of the active profile (cookies and all; it can read pages the user is logged in to) and parses the rendered DOM with the same selectors. Available on macOS, iOS and Android; Windows and Linux fail the run with "this collector needs a rendered page".
- `records`: `css` (HTML) or `path` (JSON, one record per array element, `[*]` allowed) selects record elements; `extract` maps each field name in `record.fields` to an **Extract**. Each record is scoped to its element. Optional `empty` (`{ "css" }` or `{ "path" }`) names something every genuine answer carries or the site shows instead of a list. A page with no records and no skipped elements that has it is a real empty result: when every page was answered, none had records and every one of them carries the marker, the run is `ok` with zero records (`minRecords` does not apply and items present before are marked gone); without the marker, zero records still fails as a changed layout.

**Extract** (exactly one locator):

| Locator | Meaning |
|---|---|
| `{"css": "sel", "attr": "href"}` | first match under the record (or the document for `context`/`links`); `attr` omitted means the element's text, whitespace collapsed. `url` and `image` fields are resolved against the page URL |
| `{"path": "a.b[0].c"}` | JSON path under the record (dot keys, `[n]`, `["quoted"]`; `[*]` only in `records.path` and `links.path`) |
| `{"context": "name"}` | a value from the step's `context` |
| `{"pageUrl": true}` | the URL of the page being read |
| `{"const": 1}` | a literal |

Plus `join` (a separator of 1 to 8 characters, with `css` or `path`: every match, at most 20, joined into one text; a JSON `path` may then use one `[*]`), `concat` (only in `records.extract`: 2 to 4 extracts, none of them a `concat`, joined with `join`, which for a concat is one character that is neither a backslash nor whitespace (the engine collapses whitespace in a text); a part without a value, or a joined text over 500 characters (the most a text value keeps), leaves the whole extract without one, so the record is skipped and counted instead of two long ids sharing a truncated key; inside a part every backslash and every copy of the separator is escaped with a backslash, so `a:b` + `c` and `a` + `b:c` never become the same text: `{ "concat": [ { "path": "provider" }, { "path": "id" } ], "join": ":" }` is a key that stays unique when two providers reuse an id), `parse` (an ordered list of ops), `optional` (a missing value leaves the field empty instead of skipping the record) and `default` (a literal used when empty).

**Parse ops** (`{"op": ...}`): `trim`, `collapse`, `lower`, `upper`; `number` (`decimal`: `dot` or `comma`, optional `min`, `max`; strips currency and thousands separators: `"199,000 LKR"` → `199000`); `regex` (`pattern`, `group`; the `regex` crate, linear time, ≤ 200 characters); `replace` (`from`, `to`, literal); `map` (`cases`: `[{"contains"|"equals"|"startsWith": "text", "to": <json>}]`, `default`; case-insensitive; `to` may be text, number or bool, which is how `bool` fields are made). The last op's result must fit the field's `type`.

A record whose key or required field cannot be extracted is skipped and counted. If more than half the records on a run are skipped, the run fails with "the page layout may have changed".

### `record`

```json
{
  "key": "id",
  "title": "name",
  "fields": [
    { "name": "id", "type": "text", "label": "Product ID" },
    { "name": "name", "type": "text", "label": "Product" },
    { "name": "category", "type": "text", "label": "Category" },
    { "name": "price", "type": "number", "label": "Price", "unit": "LKR", "format": "money", "track": true },
    { "name": "stock", "type": "text", "label": "Stock", "track": true },
    { "name": "url", "type": "url", "label": "Page" },
    { "name": "image", "type": "image", "label": "Image" }
  ]
}
```

- `key`: the field that identifies an item across runs (stringified). `title`: the field shown as the item's name (default `key`).
- Field `name` matches `^[a-z][a-z0-9_]{0,31}$`; at most 24 fields. `type`: `text`, `number`, `bool`, `url`, `image`, `date` (a moment as Unix time in milliseconds, shown in the reader's language and time zone; it sorts and compares as a number but takes no `format`, metric or chart). `label`, `unit` (shown after numbers; for `money` an ISO code or symbol), `format` (`plain`, `money`, `percent`, `compact`), `sensitive` (excluded from share, export, sinks, widgets and the assistant's samples), `goodWhen` (`up` or `down`: which direction of change is good news, for the color of a change; a price is `down`), and `track`.
- `track: true` keeps a history row when the value changes (at most 8 tracked fields; `text`, `number` and `bool` only). Untracked fields hold only their latest value.

### `metrics`: aggregates kept every run

```json
{ "id": "avg_price_by_category", "label": "Average price by category", "agg": "avg", "field": "price", "groupBy": "category", "groupLimit": 12, "unit": "LKR", "format": "money" }
```

`agg`: `count`, `sum`, `avg`, `min`, `max`, `median`, `distinct`. `field` is required except for `count`. `where` is a list of predicates (AND). `groupBy` (a text field) keeps one value per group, up to `groupLimit` (≤ 20, largest first). Computed over the items present in a complete run and stored per run; charts and stat panels read them. At most 24. The ids `_items`, `_new`, `_changed`, `_gone`, `_requests`, `_durationMs` always exist (from the run summary).

**Predicate:** `{ "field": "stock", "op": "eq", "value": "in_stock" }`; ops `eq`, `ne`, `gt`, `gte`, `lt`, `lte`, `contains`, `startsWith`, `in` (value is a list), `exists`, `missing`. The field is a record field.

### `dashboard`

```json
{ "pages": [ { "id": "overview", "title": "Overview", "panels": [ { "id": "items", "type": "stat", "title": "Products", "metric": "items", "span": 3 } ] } ],
  "item": { "chart": ["price"], "facts": ["category", "stock", "url"] } }
```

1 to 6 pages, at most 16 panels per page and 40 in all. Panel ids and page ids match `^[a-z][a-z0-9-]{0,31}$` and are unique. Every panel has `type`, `title`, optional `span` (1 to 12 columns of a 12-column grid; default 12; the shell collapses to one column on phones) and optional `hint` (one line of help, ≤ 140 chars). Every panel evaluates on its own: one that fails shows its message and does not break the page.

| `type` | Fields | Shows |
|---|---|---|
| `stat` | `metric` (an ungrouped metric; `compare`: bool, default true; `goodWhen`: `up`\|`down`) or live `agg`, `field`, `where`; `format` | One number, the change from the previous run, a sparkline |
| `chart` | `kind` (`line`\|`area`\|`bar`), `metrics` (1 to 4 metric ids), `range` (`7d`,`30d`,`90d`,`1y`,`all`), `groupLimit` | Metric history; grouped metrics draw one series per group |
| `bars` | `groupBy`, `agg`, `field`, `where`, `order` (`value`\|`label`), `dir` (`asc`\|`desc`), `limit` (≤ 30) | Horizontal bars over current items |
| `histogram` | `field`, `bins` (3 to 30), `scale` (`linear`\|`log`, for prices spread over orders of magnitude), `where` | Distribution of a number field |
| `table` | `columns`, `where`, `sort` (`{field,dir}`), `pageSize` (≤ 50), `search` (bool, default true), `facets` (≤ 3 text fields) | Searchable, sortable, paged items; a tap opens the item page |
| `ranking` | `field`, `rank` (`dropPct`\|`risePct`\|`dropAbs`\|`riseAbs`\|`atLow`\|`atHigh`\|`mostChanges`\|`highest`\|`lowest`), `window` (`1d`,`7d`,`30d`,`90d`), `where`, `limit` (≤ 25) | Items ranked by how a tracked field moved over the window, or (`highest`, `lowest`) by its current value |
| `events` | `kinds` (`new`,`changed`,`gone`,`back`), `field`, `direction` (`up`\|`down`), `window`, `where`, `limit` (≤ 50) | A feed of what happened |
| `runs` | `limit` (≤ 30) | Recent runs: when, how long, records, changes, errors |
| `info` | none | Hosts, interval, last and next run, counts |
| `text` | `body` (plain text, ≤ 1000 chars) | A note |

**Table columns:** a field name, or `{ "field": "price", "label": "Now", "kind": ... }` where `kind` is one of `trend` (sparkline of a tracked field), `change` (last change, absolute and percent), `min`, `max`, `changes` (count) for tracked fields, or `firstSeen`, `lastSeen`. A column without `kind` renders by the field's type (`image` as a thumbnail, `url` as a link, `number` with unit and format). Sortable: any record field, `firstSeen`, `lastSeen`.

`ranking` is computed from the history rows: for each item the value at the start of the window (the newest row at or before it; an item first recorded inside the window is compared with its first recorded value) against the current value. `atLow`/`atHigh` list items whose current value equals their lowest/highest recorded value and that have recorded at least two distinct values, sorted by the distance from the other extreme, relative to it (values below zero count like any other). `highest`/`lowest` list the current items with the largest or smallest value of the field, whatever their history and from the first run; the window does not apply, there is no change to show, and a list widget uses the field's own value as the row's number. A `list` widget over `events` shows, for a `new` or `back` item, its first tracked number field (a price, a magnitude) instead of a bare *New*.

**Item page.** Every item has a page without being declared: its fields, a history chart of each tracked number field with first, latest, lowest, highest and number of changes, and the item's events. `dashboard.item.chart` (tracked fields to chart, default all numbers) and `dashboard.item.facts` (fields listed, default all non-sensitive) tune it. The user can **watch** an item; watched items feed the `watchlist` widget and are listed first on the item feed.

### `widgets`: phone home-screen widgets

> **Status: Implemented (#619, #622).** Rust owns the replaceable `collectors-widget.json` snapshot; iOS and Android store widget-owned action state separately in `widgets-state.json`. Shell-only siteview plugin operations read state and apply `set`, `inc`, `toggle` and `reset`; refresh projects the state into the snapshot but never writes state. Native persistence, the projection, the shared operation vectors (`shared/widget-state-vectors.json`, run by Rust, Swift and Kotlin) and the refresh/state regression test (`refreshing_the_snapshot_never_changes_widget_state`) are implemented. What is not verified is device behaviour: App Group access from the widget extension while the app is not running, and a provisioning profile without the App Group entitlement (`yarn release doctor` checks the latter).

The widget state model is versioned JSON with a `schema` and values keyed by widget id. State is one per widget definition within its owning scope: local widgets are device-global; collector widgets are scoped to the active profile. When a definition disappears, native storage prunes its state on the next reconciliation. State stores only action values (`set`, `inc`, `toggle`, `reset`), never collector fields or sensitive values. Time-based resets compare their stored day/week key when read, so midnight does not depend on a timeline reload. The key counts days of local wall-clock time (`local_seconds` in Rust, `localSeconds` in Swift and Kotlin), so a day ends at local midnight.

The iOS App Group store uses a coordinated file (`widgets-state.json`) so app and extension updates cannot lose one another's operations; Android uses app-private `SharedPreferences` with serialized read-modify-write in the app process. Plugin calls are shell-only. A schema newer than the reader's is ignored without deletion. Definitions are user data and are included in export/restore; widget state is device-local and is not exported or restored.

**Buttons on the widget (#622).** Local counters (`+` and `−`, by the counter's step) and checklists (tap a row to tick it) have buttons on medium and large home-screen widgets; small stays display-only, and each local widget has an *interactive* switch (default on) to make it display-only. Collector widgets never have buttons: an action on them would be unasked automation (invariant 7). iOS: `AppIntent`s (`isDiscoverable = false`, so Shortcuts does not list them) in the widget extension; Android: broadcast `PendingIntent`s to the provider. Both apply the operation to `widgets-state.json` with the same reducer as the app (`LocalWidgetReducer` in Swift and Kotlin; `shared/widget-state-vectors.json` holds the cases that Rust, Swift and Kotlin must all pass) and then patch the numbers and ticks in the snapshot, so the tap shows at once with the app closed and the next app run agrees. Nothing is drawn before it is saved, so a failed write leaves the widget truthful instead of showing a lying toggle. Rapid taps do not lose increments: the iOS update runs inside the file coordinator and the Android one under the plugin's lock. A period (`day`, `week`) rolls over by UTC day, `day:<epoch day>` and `week:<(epoch day + 3) / 7>`, the same on all three platforms. A widget's body tap still opens the app. Countdowns have no state, so no restart or stop: out of scope.

The snapshot remains a replaceable projection owned by Rust. Schema 3 is additive; iOS and Android readers continue to accept schema 2. Refreshing or replacing `collectors-widget.json` cannot write widget-owned state.

A widget definition picks one of five native templates and binds it to collector data. Native widgets draw only what Rust precomputed into the widget snapshot (below), so Rust, Kotlin and Swift share no query logic.
**Widget destinations.** Each snapshot widget may carry an `openTarget` route to its collector dashboard; list rows may carry their own item-detail route. Native widgets use `openmedia://widget/page/<collector>/<page>`, `openmedia://widget/collector/<collector>`, and `openmedia://widget/item/<collector>/<item>`; local widgets route to the Widgets screen. The app parses bounded, percent-encoded IDs, then resolves them against the active profile before navigation. Invalid or unavailable routes fall back to the widget screen. No website URL or page-supplied text is accepted as a widget destination.

| `template` | Fields | Layout |
|---|---|---|
| `stat` | `metric` | One big number, label, change since the previous run |
| `spark` | `metric`, `range` (`7d`,`30d`,`90d`) | Number plus a sparkline |
| `metrics` | `tiles`: 2 to 4 of `{ "metric", "label" }` | A grid of numbers |
| `list` | `source`: `{ "ranking": <ranking fields> }` or `{ "events": <events fields> }`, `limit` (≤ 8) | Ranked rows with title, value and change |
| `watchlist` | `field` (tracked number), `limit` (≤ 8) | The user's watched items with current value and change |
| `progress` | `metric`, `target` (a number above 0), `style` (`bar` default, or `ring`) | The metric's number with a bar or ring filled to value ÷ target (0 to 1, clamped) |
| `status` | `metric`, `levels`: 1 to 4 of `{ "at", "label", "tone" }`, ascending by `at`, `label` ≤ 24 characters, `tone` `good`/`bad`/`neutral` | One word for where the metric stands: the highest level whose `at` the value has reached (below the first level, the first), coloured by its tone |

A widget may carry a closed `theme`: `accent` (`auto`, `blue`, `green`, `orange`, `purple`, `pink` or `teal`; `auto` follows the platform, Material You on Android 12+), `density` (`comfortable`, `compact`) and `background` (`default`, `transparent`). Every part is optional; the snapshot carries all three resolved (`theme` in each entry) so a renderer never knows the defaults. There are no free-form colours, fonts or sizes: they would need a style interpreter in Swift and Kotlin and widen the untrusted-input surface (invariant 4). The colours are in `shared/widget-theme.json`; a test checks each accent against the light and dark surface (contrast at least 3:1) and that the Swift and Kotlin renderers draw the same palette.

Every widget has `id` (unique in the collector, ≤ 4 per collector), `name` (what the user sees in the picker), optional `description`. Which widget a home-screen widget shows is the **user's choice**: Android asks when the widget is placed; iOS offers the list when the widget is edited; the app's Widgets screen also sets a default and (Android) pins one. The assistant decides which widgets a collector offers and can edit them when the user asks.

**The Widgets screen (`WidgetsScreen.tsx`).** Added widgets come first: the reader's local widgets in a section that folds, with the *Create widget* form folded below the list. Collector widgets follow, grouped by collector: the default widget's group first, then groups with a widget that is on, then groups that are off; within a group the order is default, on, off. **On** means the collector is switched on (any widget status but `off`, `state.enabled` in Rust); it does not mean a run is happening or that the last run worked, so a paused or failing collector is on and also *Needs attention* (`error`, `stale` and `empty`), and local widgets are always on. A group starts open only when it is the one group with a widget that is on; with several, all start folded, so the page is a list of collectors. A phone previews each widget in its medium size; wider screens add the small and large ones. The search field, Filters button (the shared `FilterSheet`, with Status and Type chips and a count per chip) and removable chips are the ones the two libraries use; chips of one kind widen the list, chips of different kinds narrow it, and a search matches every word against the widget name, collector and type. Turning a search or filter on opens every section, and the reader can still fold any of them; local widgets cannot be reordered while one is set, because a hidden neighbour would make the move invisible. A folded section keeps its contents mounted. The grouping and matching live in `widgetFilters.ts`; the screen has a rendered test (`WidgetsScreen.test.tsx`).

> **Status: Partial (#620).** `src-tauri/src/collectors/local_widgets.rs` validates and stores local `countdown`, `counter` and `checklist` definitions in SQLite; the Widgets screen supports authoring, editing, reordering and deleting them, including counter steps/goals and reset periods. Rust projects definitions and their native-owned action state into the shared snapshot. SwiftUI, Android and the shell preview render that snapshot; Android schedules a local-midnight redraw and refreshes after clock/time-zone changes. The 3-free / 8-Pro cap is enforced in Rust. Native interactive controls and iOS/Android device verification remain outstanding (#622).

| Local kind | Definition data | Bounds |
|---|---|---|
| `countdown` | `label`, ISO date or RFC 3339 date-time `target`, `showDays`, `showTime` | Display at least days or time |
| `counter` | 1 to 3 named counters (`id`, `label`, `step`, optional `goal`) | `step` is 1–1,000,000 |
| `checklist` | 1 to 8 `{ id, label }` items | Up to eight items |

The local grammar is separate from collectors and adds no source, network request or site-specific behavior. The `WidgetsState` reducer is applied to native-owned storage through shell-only siteview plugin commands. The shell preview and snapshot-based native rendering are implemented, but no local widget has been placed on a device; native interactive controls are tracked by #622.

### `schedule` and `retention`

`schedule.everyMinutes` is the author's default; the user can pick another interval per collector (presets 15 m, 30 m, 1 h, 2 h, 3 h, 5 h, 6 h, 12 h, 24 h, 48 h, 7 d, or a custom number of minutes). The floor is 15 minutes, 60 for a collector whose `maxRequests` is above 3; the ceiling is 43 200. `retention.days` (90 to 3650, default 730) prunes history rows, events and metric points older than that, but always keeps the newest row of every tracked field. At most 50,000 items per collector (`maxItems`, set it in `source` if needed, default 20,000); more records than that fails the run.

## Runtime

```mermaid
flowchart LR
  T[Timer tick / foreground] --> D{Due collectors}
  D --> R[Runner: one crawl at a time]
  R --> F[Fetch: HTTPS GET, cookie-free, size cap, retry]
  R --> V[Render: hidden webview]
  F --> P[Parse: css / json path / ops]
  V --> P
  P --> S[(SQLite per profile)]
  S --> M[Metrics + events]
  M --> U[Dashboard queries]
  M --> W[Widget snapshot file]
  M --> K[Pro: outbox to sinks]
```

- **Scheduler** (`collectors::run_due`): runs due, enabled, unpaused collectors one after another; after a good run `next_due = finished + interval`, after a failed one see [Blocked sites, retries and stuck runs](#blocked-sites-retries-and-stuck-runs). A manual *Run now* ignores the schedule but not the floors, and replaces a run of that collector that has stopped making progress. One run per collector at a time.
- **Run outcome:** `ok` (all requests fine), `partial` (some requests failed, a site turned pages away, the time cap ended it, the budget ended or a list was longer than its `maxPages`: records are stored, items are *not* marked gone), `failed` (nothing usable: first request failed, fewer than `minRecords`, a block with nothing read, or layout guard tripped). Three consecutive failures pause the collector with a *Broken* badge; *Resume* and *Repair with the assistant* are offered. Every run writes a `runs` row.
- **First run is the baseline:** `new` events are not emitted for the first successful run, so the feed is not flooded with the whole catalogue.
- **Gone / back:** an item absent from a complete run is marked gone (event `gone`) and returns with event `back`.
- **Progress:** `collectors:progress` events (`{ id, requests, maxRequests, records }`) while a crawl runs; `collectors:changed` (`string[]`) when data, state or definitions changed.

### Windows

A list that rotates or never ends cannot be read to its end, so `source.window: true` says so: reaching `maxPages` or the request budget is the normal end of a run (`ok`, not `partial`), and **no item is ever marked gone** (a title missing from a run may simply be further down the list). `paginate.resume` makes the window move: the engine keeps, per collector in `meta` (`cursors:<id>`), the offset each list reached, and the next run starts there. The cursors are written in the same SQLite transaction as the run's records, so a run whose records were not stored leaves them where they were. A run that fails (reads no record) stores no offset either; it keeps only what cannot skip anything unread: the count of runs in a row a page failed (`endAfterErrors`) and a list starting over. Two guards keep the lists listed last from being starved: a collector that resumes must read seed addresses only and the pages every step may read together (`urls × maxPages`) must fit `maxRequests` (checked when the collector is parsed), and a run that ends early (budget, wall-clock cap, a block, the short background slice) remembers which address it was in (`@unit`) and starts at the next unread one next time; such a run is `partial`. A window run that resumed or was cut short needs one record, not `minRecords` (a stretch near the end of a list is legitimately small); a run with no record, or one whose elements mostly cannot be read, still fails. What a window cannot do: tell that a list has no more new titles (the ceiling `wrapAt` is the only end), or hold the share Worker to it: `window`, `resume` and `concat` are not yet in the Worker's validator, so a shared collector that uses them is turned away there until it is updated (`shared/collector-vectors.json` has the cases).

### Blocked sites, retries and stuck runs

> **Status: Implemented** (`collectors/block.rs`, `fetch.rs`, `engine.rs`, `render.rs`, `mod.rs`). Unit-tested against fake pages and a fake runtime; **not** run against a live Cloudflare, Akamai or DataDome site.

A site's protection (Cloudflare, Akamai, DataDome, Imperva, HUMAN, AWS WAF, Vercel, Sucuri, Anubis) can turn a plain `GET` away: a browser check ("Just a moment..."), a refusal (403, Cloudflare error 1010 or 1020) or a rate limit (429, error 1015). A plain read has no browser, so it cannot pass a check, and the collector does not try to get around one. What it does is recognise the answer, retry what is worth retrying, stop pressing, and say what happened.

**Recognising a block** (`block::detect_response` for a failed answer, `block::detect_page` for a 200). Only things the protection says about itself count: `cf-mitigated: challenge`, `x-vercel-mitigated`, `x-amzn-waf-action`, `x-datadome`, Cloudflare's own block codes, and the fixed markup of a challenge page (`<title>Just a moment`, `_cf_chl_opt`, `captcha-delivery.com`, `px-captcha`, `Incapsula incident ID`, Anubis's heading). A 200 is only checked when it is under 200 KB and carries markers that appear on challenge pages alone (`<title>Just a moment`, `_cf_chl_opt`, `captcha-delivery.com`, `px-captcha`, `Incapsula incident ID`, Anubis's heading; never the client tags such as `ddjskey` or `_Incapsula_Resource` that normal pages of those sites carry), so a login page with a captcha is not a block, and JSON is never scanned. A bare 429 is a rate limit; a bare 403 is an uncertain refusal. The run's error names the protection and what to do (`Cloudflare showed a browser check instead of the page. ...`); it never contains the answer's body or headers.

**Retrying a page** (`fetch::get`). A timeout, a dropped connection, a 429 and a 5xx are tried up to four times, waiting 2, 6 and 15 seconds (plus up to 25 % jitter), or the server's `Retry-After` (capped at 30 s) when that is longer. A browser check, a refusal, a redirect to another site and a non-text answer are final: trying the same request again only makes a block worse.

**Continuing past a bad page** (`engine`). A page that is turned away is skipped and counted, the crawl rests 5 s times the number of such pages in a row on top of `delayMs`, and goes on with the next page. After three in a row the crawl stops and keeps what it read (`partial`, nothing marked gone); with nothing read the run fails with the block's message. Three pages in a row that got no answer at all (each already tried four times, up to about 100 s) end the crawl the same way, so a down site costs minutes, not hours. The crawl also stops at a wall-clock cap of 60 minutes (`partial`, with a note).

**Trying a failed run again.** The first failed run is tried again 15 minutes later, the second 45 minutes after that (never sooner than the collector's interval floor, 15 minutes or 60 for a crawl of more than three requests, and never later than its interval), then the collector pauses (*Broken*; *Resume*). A run that failed because a protection turned the reader away waits the full interval instead. A good run clears the count.

**Stuck runs.** A run has a heartbeat (each request). *Run now* on a collector whose run has been silent for four minutes ends it (its in-flight request is dropped and nothing it read is kept) and starts a new one; one that is merely busy still answers "already running". Any run is ended 5 minutes after the wall-clock cap whatever it is doing, so a hang cannot hold a collector, or the scheduler's tick, forever. A stopped run is not a failure and does not count towards pausing.

**Request headers.** `Mozilla/5.0 (compatible; OpenMedia/<version>; +https://github.com/skepjandi/openmedia)` (the convention polite crawlers use: it names the app and links to the project, and is not a browser's identity), `Accept-Language: en-US,en;q=0.9`, gzip and brotli, HTTP/2 where the site offers it. No cookies, no referrer, no forged browser fingerprints.

**Sites that need a browser.** A collector step that declares `render` reads through the app's own browser view of the active profile. It checks on every look, until the step's `timeoutMs`, whether the page is still blank or showing a protection's waiting or challenge screen, since a real browser usually clears a non-interactive check by itself, and then reads the page; a check that is still there is reported as "did not clear: open the site once in a tab of this profile, pass the check, then retry". A plain step never falls back to a browser by itself, because a rendered read carries the profile's cookies and the user was told this collector reads without them (invariant 1). The assistant, told a plain read was blocked by a browser check, may propose a `render` step for the site the user pointed it at; the user sees `render` in the proposal and accepts or discards it. Not supported: solving captchas or interactive challenges, imitating a browser's TLS or HTTP/2 fingerprint, rotating addresses or using a proxy. A site that does not want automated readers is respected.

### Store (`collectors.db`, schema version 12)

| Table | Holds |
|---|---|
| `defs` | local collector definitions (JSON) |
| `state` | per collector: enabled, interval override, last run, next due, failures, paused, last error, widget default |
| `runs` | one row per run: times, status, requests, records, new, changed, gone, skipped, error |
| `items` | per collector and key: first seen, last seen, gone, latest values (JSON) |
| `obs` | change history: collector, key, field, at, numeric value, text value |
| `events` | `new`, `changed`, `gone`, `back` with field, old, new, delta |
| `metrics` | per run metric values (and group) |
| `watch` | watched items |
| `sinks`, `outbox` | Pro sinks and their delivery queue |

A database older than version 10 (the first collector design) is emptied and recreated when opened; it held only cached readings of public values. Sink configurations are not migrated. `migrate` in `store.rs` creates or updates the tables in one immediate transaction, version number included, so an app killed on its first start leaves nothing half-made; each step also accepts a file that an earlier version of the app left half-made.

The profile backup (`Settings → Data`) exports only each local collector's validated JSON
definition from `defs`. Restore does not include collected items, history, run/state rows,
watchlists, sinks or outbox entries; it never restores credentials. The definitions are revalidated
with the collector schema validator and replaced in a single SQLite transaction.

## Widget snapshot (`collectors-widget.json`, schema 3)

Written after every change to collector data or state, to the app-private files directory (Android), the App Group (iOS) or the app data directory (desktop, unused). Timestamps are Unix seconds. Strings are already formatted by Rust (thousands separators, units, signed percents); native code only lays them out.

```json
{
  "schema": 3,
  "generatedAt": 1790000000,
  "default": { "collectorId": "market.official.nanotek-lk", "widgetId": "drops" },
  "widgets": [
    {
      "collectorId": "market.official.nanotek-lk",
      "collectorName": "Nanotek price tracker",
      "widgetId": "drops",
      "name": "Biggest price drops",
      "template": "list",
      "status": "ok",
      "updatedAt": 1789990000,
      "nextRunAt": 1790076400,
      "headline": { "label": "Products", "value": "2,022", "unit": null, "delta": { "text": "+3", "tone": "neutral" } },
      "spark": [1, 2, 3],
      "tiles": [ { "label": "In stock", "value": "1,410", "unit": null, "delta": { "text": "-12", "tone": "bad" } } ],
      "rows": [ { "title": "ASUS Dual RTX 5060", "subtitle": "Graphics Card", "value": "199,000 LKR", "delta": { "text": "-6.1%", "tone": "good" } } ]
    }
  ]
}
```

`status`: `ok`, `stale` (older than three intervals), `off` (collector switched off), `error` (paused or last run failed), `empty` (no data yet or empty watchlist). `headline` is set for `stat`, `spark`, `progress` and `status` (for `status` its value is the level's label); `gauge` (`{ "fraction", "style" }`) for `progress`; `tone` for `status`; `spark` for `spark`; `tiles` for `metrics`; `rows` for `list` and `watchlist`. `tone`: `good`, `bad`, `neutral`. Sensitive fields never appear. `default` is the user's choice when it still exists; otherwise Rust picks the first widget with data (`ok` or `stale`), else the first of an enabled collector, else the first of all, so a widget placed before any choice is made shows something useful. It is null only when no widget exists. A widget of a collector the user may not use (a local one without Pro) is omitted.

## Agent

The assistant authors and edits collectors in a conversation inside the command bar (Chat mode, or the *Create with the assistant* and *Edit with assistant* buttons), separate from the page chat's page-change request. Details and the tool contract are in [AI Assistant: collectors](./ai-assistant.md#collectors). Its knowledge is written down in `docs/wiki/collector-playbook.md`, compiled into the app, plus the complete official collector as a worked example. Rust validates every answer against schema 2 as untrusted input, test-runs it within a small budget (3 pages per step, 12 requests) and returns a preview (a rendered dashboard over the test data, the widgets, the hosts, the first records). Nothing is saved or scheduled before **Accept**. Editing a bundled collector first makes a local copy (`local.<slug>`, history cloned, original switched off) so the original keeps updating with releases.

## Sharing and the library

The My collectors page lists only collectors that were added: *Add* in the library (or switching one on) puts a library collector there, *Remove* on a row, in the library or in the dashboard menu takes it off. The Collector library (Settings → Sites, recipes and collectors → Collector library) lists official and community collectors in the recipe library's layout: a search field, a Filters sheet (Source, Status, Category; it opens on the official collectors), and one row per collector with the icon of the site it reads, or a folder tile of the icons when it reads several. The same logo is drawn on My collectors, the dashboard header and its tab in Tabs, the Widgets screen's collector groups, the library page and the assistant's proposal. Icons for the bundled collectors ship with the app like the recipes' (`yarn icons:fetch` reads `collectors/official` and `collectors/community` as well); any other collector's icon is fetched from its site once, the first time it scrolls into view in the library. A row opens the collector's page, where *Add* lives and which shows exactly what the collector reads (hosts, steps, fields, interval, requests per run) before it is switched on. A local collector can be shared: the app previews the exact JSON, and *Share on GitHub* sends only that definition to the share Worker, which validates it and opens a pull request adding `collectors/community/<slug>.json`. No readings, history, profile data or sink credentials are part of it. The assistant never shares on its own.

## Pro outputs

- **Export** (`collector_export`): `items` (current values) or `history` (every change row) as CSV or JSON; sensitive fields only when the user ticks them; formula-leading cells are neutralised in CSV.
- **Sinks**: HTTPS POST, PostgreSQL, MySQL. Credentials only in the OS secure store. Each stored change row and each new item is queued and delivered as `(collector_id, entity_key, field, at, num, text)`; for a database the table must already exist with those columns. Delivery retries with backoff and drops the oldest rows after 10,000 queued, recording the count. Database sinks are desktop-only (TLS required); mobile supports HTTPS POST.


## Local alerts

An alert is a profile-local rule saved in `alert_rules` in `collectors.db`. The user chooses one
non-sensitive numeric field, a comparison (`below`, `atOrBelow`, `above` or `atOrAbove`), a finite
threshold and a repeat interval from 15 minutes to 30 days. The rule is off until the user explicitly
enables and saves it. Each successful run checks current values across non-gone items; missing or
non-numeric values do not match. A match notifies once, suppresses repeats until the interval elapses,
and rearms after the condition clears. A notification contains only a generic message, never the
collector name, record key, field label or value.

Alerts are evaluated only after a collector run while OpenMedia is running. They are not background
or push notifications. Showing a notification also requires a live site-view session and a platform
with a native notification implementation (iOS, Android or macOS); Windows and Linux currently
return unsupported. System permission and notification settings may delay or suppress delivery.
Readings and alert rules remain in the profile database and are never sent to a service.
## Shell contract

All commands are shell-only (no capability gives a site view any of them). Types are in `src/features/collectors/types.ts` and mirror the Rust DTOs in `src-tauri/src/collectors/`. Events: `collectors:changed` (`string[]` of ids), `collectors:progress`, and `collectors:alert` (collector id only; the shell turns it into a generic local notification).

```ts
type Origin = "official" | "community" | "local";
interface CollectorItem {            // collectors_list()
  id: string; name: string; summary: string; homepage: string | null; version: string; tags: string[];
  origin: Origin; hosts: string[]; maxRequests: number; hasRender: boolean;
  defaultMinutes: number; minMinutes: number; intervalMinutes: number;       // effective
  enabled: boolean; available: boolean;                                       // false: local without Pro
  running: boolean; lastRun: number | null; nextDue: number | null;
  lastStatus: "ok" | "partial" | "failed" | null; failures: number; paused: boolean; lastError: string | null;
  itemCount: number; watchCount: number; runCount: number; firstRun: number | null;
  sparkline: number[];               // the first `stat`/`spark` metric's recent values, for list cards
  headline: { label: string; value: string; delta: Delta | null } | null;
  pages: { id: string; title: string }[]; widgets: { id: string; name: string; template: string }[];
  fields: { name: string; label: string; type: string; unit: string | null; track: boolean; sensitive: boolean }[];
}
interface Delta { text: string; tone: "good" | "bad" | "neutral" }
```

| Command | Result |
|---|---|
| `collectors_list()` | `CollectorItem[]` |
| `collector_get(id)` | `{ definition: Collector, item: CollectorItem }` |
| `collector_add(id)` | puts a library collector on the My collectors page, switched off (`state.added`); your own collectors are always on it |
| `collector_set_enabled(id, enabled)` | enforces the active cap and Pro rule; enabling also adds the collector and schedules a first run now |
| `collector_set_interval(id, minutes)` | floors enforced |
| `collector_alert_rule(id)`, `collector_set_alert_rule(id, rule)` | reads or saves the profile-local rule; Rust rejects missing, non-numeric and sensitive fields |
| `collector_run(id)` | runs now; rejects with the failure reason |
| `collectors_tick()` | `string[]` ids that ran |
| `collector_resume(id)`, `collector_clear_data(id)` | resume a paused collector; delete data |
| `collector_remove(id)` | a library collector is switched off and taken off the page, its data kept so adding it again picks up where it stopped; a local collector is deleted with its data |
| `collector_fork(id)` | `{ id }` a local copy with cloned history (Pro) |
| `dashboard_page(target, pageId?)` | `DashboardPage` (every panel evaluated) |
| `dashboard_panel(target, panelId, ctx)` | `PanelResult` for one panel with `ctx = { search?, sort?, facets?, offset? }` (table paging) |
| `item_detail(target, key)` | `ItemDetail` |
| `item_watch(id, key, watched)` | |
| `collector_export(id, scope, format, includeSensitive)` | text (Pro) |
| `collector_sinks_list/save/delete/test` | Pro sinks (as before) |
| `widgets_list()` | `WidgetEntry[]` (the snapshot's `widgets` plus `default`) |
| `widgets_set_default(collectorId, widgetId)` | |
| `widgets_pin(collectorId, widgetId)` | Android: asks the launcher to pin one; elsewhere `unsupported` |
| `collectors_share_preview(id)`, `collectors_share_start(json)` | the share flow |
| `collector_author_*` | the assistant (see AI Assistant) |

`target` is `{ "kind": "collector", "id": "..." }` or `{ "kind": "proposal", "id": "<uuid>" }`: a proposal's test data lives in an in-memory store held by Rust until accepted or discarded, so previews use the same renderer.

```ts
interface DashboardPage { collectorId: string; page: { id: string; title: string }; pages: { id: string; title: string }[];
  generatedAt: number; stale: boolean; panels: { id: string; span: number; hint: string | null; result: PanelResult }[] }
type PanelResult =
  | { type: "stat"; title: string; value: string | null; label: string | null; delta: Delta | null; spark: number[] }
  | { type: "chart"; title: string; kind: "line" | "area" | "bar"; unit: string | null; format: string; series: { label: string; points: [number, number][] }[] }
  | { type: "bars"; title: string; unit: string | null; format: string; rows: { label: string; value: number; count: number }[] }
  | { type: "histogram"; title: string; unit: string | null; format: string; bins: { from: number; to: number; count: number }[] }
  | { type: "table"; title: string; columns: Column[]; rows: { key: string; cells: Cell[] }[]; total: number; offset: number; pageSize: number; facets: { field: string; label: string; options: { value: string; count: number }[] }[]; searchable: boolean }
  | { type: "ranking"; title: string; rows: RankRow[] }
  | { type: "events"; title: string; rows: EventRow[] }
  | { type: "runs"; title: string; rows: RunRow[] }
  | { type: "info"; title: string; rows: { label: string; value: string }[] }
  | { type: "text"; title: string; body: string }
  | { type: "error"; title: string; message: string };
```

`Column = { field: string | null; label: string; kind: "text"|"number"|"money"|"percent"|"link"|"image"|"badge"|"trend"|"change"|"date"; align: "start"|"end"; sortable: boolean }`. `Cell` is `string | number | boolean | null | number[]` (trend) or `{ abs: string; pct: string | null; tone }` (change). `RankRow = { key, title, subtitle, image, value (string), from (string or null), deltaText (string or null), tone, at }`. `EventRow = { key, title, kind, field, old, new, date, deltaText, tone, at, image }`. `RunRow = { at, durationMs, status, requests, records, new, changed, gone, error }`. `ItemDetail = { collectorId, key, title, subtitle, image, link, watched, firstSeen, lastSeen, gone, facts: { label, value, date }[], series: { field, label, unit, format, points: [number, number][], first, latest, min, max, changes }[], events: EventRow[] }`. Numbers meant for display are formatted by Rust (`"199,000 LKR"`); numbers meant for drawing are raw.

## Assistant contract

The shell talks to the collector assistant with these commands (Pro, an active provider with a key). The command bar shows the proposal as a card (what it reads, the test result, the widgets, the dashboard pages on demand) with Accept and Discard; the exact first message is shown before sending when *Preview what is sent* is on. The assistant keeps each `chatId`'s messages and last proposal in Rust memory only; nothing is saved before **Accept**.

```ts
interface AuthorRequest {
  chatId: string;            // uuid chosen by the shell for this conversation
  message: string;           // what the user wants, or a follow-up ("show only drops in the widget")
  editId: string | null;     // an existing collector to change (a bundled one is forked first on Accept)
  tabIds: string[];          // open tabs the user attached (redacted snapshots, read-only)
  url: string | null;        // a page the user points at (the open tab's address, or typed)
}
interface AuthorReply {
  chatId: string;
  text: string;              // the assistant's message to show
  proposal: Proposal | null; // null when the assistant only asked a question or explained
}
interface Proposal {
  id: string;                // uuid
  collector: Collector;      // the exact JSON that will be saved
  editOf: string | null;     // collector id this changes; for a bundled one Accept forks it
  summary: string;           // what changed or what it does, in one or two sentences
  hosts: string[];           // what it will contact
  test: { ok: boolean; requests: number; records: number; skipped: number; partial: boolean;
          notes: string[]; error: string | null };
  pages: { id: string; title: string }[];
  widgets: WidgetEntry[];    // rendered from the test data
  warnings: string[];
}
```

| Command | Result |
|---|---|
| `collector_author_send(request: AuthorRequest)` | `AuthorReply`; runs the tool loop and emits `collector-author:step` events while it works |
| `collector_author_accept(proposalId)` | `{ id }` of the saved collector (a fork's new id when a bundled one was edited); enables it and runs it once |
| `collector_author_discard(proposalId)` | drops the proposal |
| `collector_author_reset(chatId)` | forgets the conversation |
| `collector_author_preview(request: AuthorRequest)` | `{ payload: string; tokenEstimate: number }`: what the first model call would carry (the request, the attached context), for the *preview before send* setting |
| `collector_data_ask(request: DataRequest)` | `{ chatId, text }`: answers a question about this collector's stored data with the read-only skills in `collectors/ask.rs`; emits `collector-data:step` events while it works. Pro |
| `collector_data_preview(request: DataRequest)` | `{ payload, tokenEstimate }`: the first model call, for the *preview before send* setting |
| `collector_data_reset(chatId)` | forgets the conversation |

Step events are `{ chatId: string; id: string; kind: "read" | "test" | "think" | "check"; label: string; status: "running" | "done" | "failed"; detail: string | null }`. A proposal's dashboard is rendered with `dashboard_page({ kind: "proposal", id }, pageId)`, `dashboard_panel` and `item_detail` against the test data held in memory. `WidgetEntry` is one element of the widget snapshot's `widgets` array.

## Security and invariants

- **Invariant 1** (destinations): an enabled collector contacts only the hosts it declared, by HTTPS GET, cookie-free and referrer-free from Rust (a `render` step uses the profile's webview store and loads only the declared hosts over HTTPS). The assistant's *fetch page* tool is the same GET. The user agent names the app (see above); nothing identifies the user or the device.
- **Invariant 2:** sink credentials live only in the OS secure store.
- **Invariant 3:** nothing here is reachable from a site webview. There are no injected widgets any more.
- **Invariant 4:** a collector from outside (assistant, share, import) is untrusted input and must pass the validator; there is no script to refuse. The bundled library is reviewed in a pull request.
- **Invariant 7:** a scheduled read the user switched on is not unasked automation; it never clicks, submits or types, and follows only links the page offers on the declared hosts.
- **Dashboards are native.** They render from typed results in the shell; there is no HTML from a collector anywhere. Text that came from a site is rendered as text.
- **Not in scope:** cloud sync, background collection, a catalogue server, on-page widgets.

## Phases

| # | Phase | State |
|---|---|---|
| 1 | Rust core: schema, validator, crawl engine, store, runner, queries, widget snapshot | Implemented, unit-tested against fixtures |
| 2 | Official collectors (`nanotek-lk`, `tecroot-lk`, `usgs-significant-earthquakes`) with fixtures | Implemented; the live run of `nanotek-lk` is recorded below |
| 3 | Shell: library, collector screen, dashboard renderer, item page, widgets screen, interval and sinks | Implemented |
| 4 | Assistant: playbook, tool loop, preview, accept, edit | Implemented |
| 5 | Native widgets (Android App Widget, iOS WidgetKit) | Implemented; compiled, not run on a device |
| 6 | Community share (Worker validator) | App side implemented; the Worker change is a separate repository |

## Verification record

Update a row only with an observed result.

| Item | Result |
|---|---|
| Rust: `cargo test --workspace` (collectors core, store, dashboards, widgets, preview, assistant, share, conformance vectors) | Passed in this change; the collectors suite runs against saved copies of real pages, no network |
| Rust: `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` | Clean |
| Live run of `market.official.nanotek-lk` against https://www.nanotek.lk/ (ignored test `collectors::tests::live`) | First run: 182 requests, 2,022 products, 210 s, every dashboard page evaluates without a panel error. An immediate second run: 182 requests, 2,022 records, 0 new, 0 changed, 0 gone |
| Official collector `tecroot-lk` | Fixture tests pass (`collectors::tests::tecroot`: crawl, fields, out-of-stock handling, dashboard and widgets, and a page captured from the live shop in December 2026). **Run end to end in the real macOS app (debug build, macOS 27.2, fresh profile, 2026-12-20):** `run_now` made 212 requests and read 4,025 products in 14 min 15 s, status `ok`, every page rendered through `open_background`. Before the fixes the same run failed three ways, each reproduced in the app: the Safari user agent the view sent kept Cloudflare's check from clearing (30 s, then "did not clear"; a bare `WKWebView` agreed, 7 of 7 tries against 4 of 4 with the engine's own); the view refused the check's `about:blank` frames, so it stuck at "Verification successful"; and the home page (2.5 MB rendered) exceeded the 200,000-byte script answer, so no page was ever read. Not run on iOS, Android, Windows or Linux (rendered collectors cannot run on the last two), nor with the shell open: the probe called `run_now` from Rust. The tabs' own user agent (also Safari 18.6) was not checked for the same check |
| Playbook examples (Lobsters feed, CoinGecko board, Nanotek) | Each ` ```json collector ` block parses and validates (`playbook_examples_are_valid_collectors`); the Lobsters and CoinGecko selectors and paths were checked against the live markup and API response when written, but they were not run end to end |
| Assistant tool loop | Tested with a scripted model against the Nanotek fixtures: inspect, query, test, submit, repair after an invalid answer, id forcing, fork on accept, host provenance, rendered-read restriction, masked values, tool refusals. **Not run against a live model provider** |
| Shell: dashboard, item page, widgets screen, library, assistant | Rendered in a browser at 430 px and 1280 px, light and dark, from real JSON produced by the Rust core (a temporary harness, removed). `yarn ts:check`, `yarn lint`, `yarn vitest run` pass. **Not run inside the Tauri app on a device** |
| Android widgets | `./gradlew` unit tests (37, including the snapshot reader) and the debug build pass. Not run on a device or emulator |
| iOS widgets | `swift test` for `OpenMediaWidgetCore` and a `swiftc -typecheck` of `OpenMediaWidgets.swift` against the iOS 17 simulator SDK pass. The full Xcode scheme was not built; not run on a device |
| Share Worker | The schema-2 validator and the shared conformance vectors pass in the Worker repository (`yarn test`). Not deployed |
| Platform matrix (invariant 9) | The collector engine reads HTTPS pages and JSON on every platform through the same Rust code; rendered pages need the hidden webview (macOS, iOS, Android only). Only macOS desktop code paths compile and test locally; Windows, Linux, iOS and Android runs are the maintainers' |
