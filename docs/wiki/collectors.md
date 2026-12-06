# Collectors

> **Status: Implemented in code, exit criteria not yet met.** The collector core, `http` and `page` sources, per-profile storage, scheduler, injected widgets, Pro outputs (export and sinks), assistant authoring, the tab selector, the shell UI and community sharing are written (`src-tauri/src/collectors/`, `src-tauri/src/ai/collector_authoring.rs`, `src-tauri/src/ai/tabs.rs`, `src/features/collectors/`, `openmedia-worker/src/collector-validate.ts`) and covered by unit tests, the shared validator vectors and the Linux and Windows CI builds. They have **not** been run as an app: invariant 9 (three unrelated sites plus one without the element, on each platform) is unmet for page collectors and injected widgets; the Android and iOS native code was not compiled when this page was first written (see the verification record at the end of this page); PostgreSQL and MySQL sinks have not met a real server. Do not ship this in a store build until the verification record shows those runs.

## What it is

A **collector** reads values from a page (or a public JSON address) on a schedule the user sets, keeps the history on the device and exposes it to widgets and to export. Examples: a live Bitcoin price in LKR on the start page, or the price history of a store item shown next to the price on the store's own page.

Collectors are data, like recipes: a small validated file, parsed in Rust, never code. They come from three places, the same tiers as recipes:

| Tier | Where it lives | Who checks | Who may use it |
|---|---|---|---|
| Official | `collectors/official/`, bundled | Maintainer, in the pull request; DOM fixture test required | Everyone |
| Community | `collectors/community/`, bundled | Maintainer, in the pull request | Everyone |
| Local | `<app_data>/collectors/`, written by the user's assistant after the user accepts a test-run preview | The user | Pro (macOS, iOS, Android); free on Windows and Linux |

There is no catalogue server and no cloud copy. Collected data never leaves the device except through a Pro export or a sink the user configured.

## Decisions already taken

1. **Storage is local, for everyone.** A per-profile SQLite file (`rusqlite` with `bundled` is already a dependency). No account, no database of ours, no worker role. This keeps invariants 1 and 8.
2. **Pro gates authoring and outputs, not storage.** Free: library collectors, local history, start-page widgets. Pro: collectors the assistant writes, more active collectors and shorter intervals, export, sinks. Windows and Linux are forced Pro (`Entitlement::from_build`) and get no paywall UI.
3. **Run on open, no back-fill.** When the app comes to the foreground, each due collector runs once. A live price cannot be reconstructed for the hours the app was closed; the history shows the gap. Background collection is out of scope (iOS `BGTaskScheduler` is opportunistic and cannot hold a page; Android WorkManager has a 15 minute floor and a flaky headless WebView). Desktop runs while the app is open.
4. **Collectors read; they never act.** No click, submit, navigation or typing from the format itself. A page collector extracts from the page it loaded.
5. **Scripts follow the recipe tiers.** A `page` collector's `extract` entry may be a `script` (a function body that returns values) when the collector is bundled (`collectors/official/`, `collectors/community/`: reviewed in a pull request, exempt from the script policy, as for recipes since 2026-12-05) or is a local one the user's assistant wrote and the user accepted after seeing the code and its powers. Anything else gets only declarative extraction. Review is the control for bundled scripts; the output of a script is still validated like any extracted value, and invariant 1 still holds (a script never sends data anywhere).

## Format (schema 1)

```json
{
  "schema": 1,
  "id": "market.official.bitcoin",
  "name": "Bitcoin price",
  "version": "1.0.0",
  "source": { "kind": "http", "url": "https://api.coingecko.com/api/v3/simple/price?ids=bitcoin&vs_currencies=lkr", "format": "json" },
  "extract": [
    { "name": "lkr", "label": "Bitcoin in LKR", "from": { "kind": "path", "path": "bitcoin.lkr" }, "parse": { "kind": "number", "min": 0 }, "unit": "LKR" }
  ],
  "schedule": { "everyMinutes": 15 },
  "retention": { "days": 365, "maxSamples": 20000 },
  "meta": { "summary": "Bitcoin against the Sri Lankan rupee.", "homepage": "https://www.coingecko.com/en/coins/bitcoin" }
}
```

A `page` source replaces `url`/`format` with `match` patterns, a concrete `url` to load, a `wait_for` selector (with timeout) and `extract` entries that use `css` plus `text` or `attr` instead of `path`. The concrete URL must be a public HTTPS address covered by at least one `match` pattern, even when the pattern contains wildcards.

Rules:

- **Closed grammar, `deny_unknown_fields`.** `parse` is one of `number` (with optional locale, currency symbol stripping, min/max), `text` (max length) or `regex` with a fixed safe subset.
- **No templating.** A URL is a literal. A collected value can never be put into a request (that would be an exfiltration channel).
- **`http` sources:** HTTPS only, GET only, cookie-free and referrer-free from Rust (as downloads do), one request per run, a response size cap, a host shown to the user before they enable it (it learns the device's IP).
- **Floors in Rust, not overridable:** minimum interval (15 minutes), one run per collector per foreground, a per-host rate limit, a cap on active collectors per tier.
- **Validation of values:** a sample that does not parse or is out of range is a failure, never stored.
- **Health:** last success, consecutive failures; auto-pause after N failures and show a "broken" badge. The assistant can propose a repair, as it does for recipes.
- **Versioning:** schema bump plus migration; saved history keeps loading.

## Runtime

```mermaid
flowchart LR
  A[App foreground] --> B[Scheduler: which collectors are due]
  B --> C{source}
  C -- http --> D[Rust GET, cookie-free]
  C -- page --> E[Hidden webview in the collector's profile]
  E --> F[Extractor: css/attr/text, parse]
  D --> G[Parse path, validate]
  F --> G
  G --> H[(SQLite per profile)]
  H --> I[Start-page widget]
  H --> J[Injected widget, same host only]
  H --> K[Pro: export or sink]
```

- **Scheduler** (Rust): a table of collectors with `next_due`; runs on foreground and on a timer while open. One collector at a time per host.
- **Page collectors:** `page.rs::read` polls document readiness and `wait_for`, then evaluates a fixed extractor. It opens a 1×1 hidden SiteView using the active profile's cookie store and closes it once on success or failure. One deadline (`timeout_ms`) covers the readiness poll, the selector wait and the extraction; each blocking view call runs off the async runtime and is cut off at that deadline. The temporary view has no recipe injection, bridge handler, or popup path, and it loads only https: it opens no windows and, on desktop, grants no permissions and saves no downloads. Android and iOS refuse non-https navigation and create no windows in their native delegates. Collectors therefore read the unmodified page DOM without normal recipe/ad-block effects.
- **`http` collectors** need no webview and run on every platform from Rust.

## Widgets

- **Start-page widget (removed).** The shell has no home screen to place it on; see the dashboards design below.
- **Injected widget (implemented).** `Collector.widget` in `src-tauri/src/collectors/schema.rs` selects a field, short label, placement (`badge`, `corner`, `inline-after`), optional inline selector, `on` page patterns, and whether cross-host display is permitted. Inline selectors pass the recipe selector validator.
- `collectors_list` returns the widget declaration and acknowledged-host list in its `Item` DTO so the shell can explain the field and named destination before confirmation.
- `collectors_set_show_on_page(id, show)` is independent of collection. `collectors_widget_ack_host(id, host, ack)` stores a host-specific cross-host consent in the profile's collector store (schema migration v3).
- The app-owned `src-tauri/src/collectors/widget.js` is injected as part of the document-start script. Values are embedded as escaped literals; the renderer uses a closed shadow root for style isolation and `textContent` only. It has no IPC, bridge read, callable data API, or live update.
- **Disclosure is intentional:** closed shadow DOM does not hide values from the site. Anything rendered into a page is disclosed to that page.

## Agent: tab selector

The assistant today reads only the open tab. The selector adds more, with a bigger prompt-injection surface (a hostile tab can try to steer the assistant at another tab and the model provider receives both).

- Default is the current tab. The `+` button lists open tabs; each added tab shows as a chip and is never attached automatically.
- Read-only snapshots, redacted per tab (invariant 6); the preview of what is sent lists each tab.
- Grants last for the chat session, are dropped when a tab closes and are never saved.
- The selector is authoring context. A collector is bound to a URL pattern, never to a tab.

**Implementation:** the native session-list API is exposed by `tauri-plugin-siteview`
on desktop and mobile; `commands::collector_tabs_list` and `collector_tabs_attach` expose only
sessions in the active profile. `ai::tabs::Grants` stores explicit per-chat selections in memory;
the `siteview:closed` event drops a closed session, and `collector_tabs_end` drops a chat's grants.
`ai_prepare` and collector proposal commands independently snapshot and redact each selected tab.
The assistant composer shows the attached tabs as chips with a `+` picker, and the preview lists
each tab separately (`src/features/collectors/`).

## Sharing and the library

The app previews and submits only the collector definition through `collectors_share_preview` and `collectors_share_start`. The Worker validates it with `src/collector-validate.ts`, opens a GitHub pull request for `collectors/community/<slug>.json`, and never receives collected readings, history or profile data. `shared/collector-vectors.json` is tested by both Rust and Worker validators. Page collectors require a concrete public HTTPS `source.url` covered by a `source.match`; optional widgets are checked against the Rust field, placement, selector, page-pattern and cross-host rules. Shared submissions cannot include `script` extraction; a maintainer may still review a directly opened PR containing one.

## Collector library, dashboards and phone widgets (design, v2)

> **Status: Phases 10, 11 and 13 implemented** (dashboards core, builder and assistant authoring, community sharing). Dashboard favorites remain design work.

### Navigation and library

- The Settings section "Sites and recipes" is renamed **Sites, recipes and collectors**.
- A **Collector library** opens from it, built like the recipe library: official and community collectors and dashboards, source/type/status filters, search, a detail view that shows exactly what a collector reads (hosts, fields, schedule, script if any) before it is switched on, and the same Pro and cap rules as today. Bundled content only; no catalogue server.

### Dashboards

A **dashboard** is a page made from collector data. It is a data file, not code:

```json
{
  "schema": 1,
  "id": "market.official.crypto-board",
  "name": "Crypto board",
  "version": "1.0.0",
  "collectors": ["market.official.bitcoin", "market.official.ethereum"],
  "html": "<main class=\"grid\"><h1>Crypto</h1><section><h2>Bitcoin</h2><p class=\"big\">{{market.official.bitcoin.usd}}</p>{{spark:market.official.bitcoin.usd:30}}</section></main>",
  "css": ".grid{display:grid;gap:1rem}.big{font-size:2rem}",
  "meta": { "summary": "Bitcoin and Ethereum at a glance", "homepage": "https://example.com" }
}
```

- **HTML + CSS with bindings**, validated in `src-tauri/src/collectors/dashboard/validate.rs`: strict allowlisted tokenizer, schema 1, `market.`/`local.` ids, 1–8 collector references, HTML 64 KiB and CSS 32 KiB. Rust fills `{{<collector id>.<field>}}` with an escaped locale-neutral value and unit, `{{age:<id>}}`, `{{spark:<id>.<field>:<n>}}`, `{{chart:<id>.<field>:<n>}}` (inline SVG), and `{{table:<id>.<field>:<n>}}`. Failed, disabled, absent or sensitive fields render as "no data"; readings older than three intervals are marked stale.
- **No script, no network, no forms.** The validator refuses markup outside the structural/text allowlist, event-handler and other non-allowlisted attributes, active/external CSS, external addresses, images and HTML/CSS control or bidi characters.
- **Rendering is isolated.** `src/features/collectors/DashboardLayer.tsx` uses an iframe with `sandbox=""` and `srcdoc`. Rust emits a strict CSP (`default-src 'none'; style-src 'unsafe-inline'`); no script, network, form, or app IPC is available to the frame.
- **Bundled templates:** `dashboards/official/` contains single-value, ticker-list, price-history and comparison-table examples. Each renders in Rust tests against `dashboards/fixtures/store.json`.
- **Storage and shell commands:** local JSON lives in the profile collector SQLite store, additive schema migration v4 (`dashboards` table). Shell-only commands are `dashboards_list()`, `dashboard_get(id)`, `dashboard_render(id)`, `dashboard_preview(draft)`, `dashboard_save_local(dashboard)`, `dashboard_delete_local(id)` and `dashboard_duplicate(id)`. Saving/duplicating a local dashboard requires Pro. The tab is shell-rendered and creates no native site view; disabled referenced collectors show an enable action. The current favorite model accepts site URLs only, so dashboards are not favorites.
- **Builder (Phase 11):** `dashboard_preview(draft)` validates an unsaved draft and renders it against the active profile's real collector store; invalid drafts return validator errors without HTML. The preview remains in the same empty-sandbox iframe as dashboard tabs.

### Phone home-screen widgets (Android App Widget, iOS WidgetKit)

- Native widgets cannot show HTML, so a widget is a **native template** bound to one collector field or a short list of fields: value, value + sparkline, a small list. The user picks the collector, the fields and the template when adding the widget.
- **Data sharing is local:** the app writes the latest samples, short history and the `http` source definition of each widget-bound collector to storage only the widget can read (iOS App Group, Android app-private files read by the widget). Nothing leaves the device through this.
- **Background refresh (decision):** the widget refreshes **public `http` collectors by itself** through the OS scheduler (Android WorkManager, iOS WidgetKit timeline), at about 15 to 30 minutes at best and never guaranteed. This reverses the earlier "no mobile background collection" decision for `http` collectors only. The widget fetches under the same rules as the app: HTTPS GET, no cookies, no referrer, response size cap, the 15 minute floor, and it extracts with the same grammar (JSON path, number/text/regex parse, ranges). The extraction grammar is therefore implemented in Rust, Kotlin and Swift and held together by shared conformance vectors (`shared/collector-extract-vectors.json`).
- **`page` collectors cannot refresh in a widget** (they need a webview): a widget bound to one shows the last values the app saved, and says how old they are.
- A widget bound to a collector that was switched off, deleted or lost shows a clear "open OpenMedia" state, not an old value without an age.
- **Pro:** widgets bound to library collectors are free; widgets bound to local collectors follow the local-collector Pro rule.

#### Android/iOS snapshot format (`collectors-widget.json`, schema 1)

The app writes a device-private JSON snapshot containing every widget-eligible collector. Its top-level shape is `{ "schema": 1, "generatedAt": 1730000000, "collectors": [...] }`; timestamps are Unix seconds. Each collector has `id`, `name`, `enabled`, `available`, `source` (`{ "kind": "http", "url": "...", "format": "json" }`, `{ "kind": "http", "url": "...", "format": "text" }`, or `{ "kind": "page" }`), `extract` (HTTP `path`/`body` extraction definitions), and `fields`.

Each `fields` entry has `name`, `label`, nullable `unit`, its `parse` definition, `latest` (null or `{ "field", "at", "value" }`), and `history` (up to 30 `{ "at", "value" }` samples, oldest first). `value` is a JSON number or string. Sensitive fields are absent from both `extract` and `fields`; local collectors are absent for non-Pro users. Disabled or unavailable collectors remain represented so a native widget can show the Open OpenMedia state instead of stale data.

On Android this file is in the app-private files directory. The widget's WorkManager job replaces samples in the same file after successful HTTPS extraction; it never sends snapshot contents to a service.

### Invariant impact

- Invariant 1: the widget's own fetch contacts the same hosts the user already enabled in the app, under the same rules; no new destination.
- Invariant 3: dashboards run in a sandbox with no script, no network and no IPC; the app writes the data into the HTML.
- Invariant 7: a widget's scheduled read is the same user-enabled read, never an action on a page.

### Phases (v2)

| # | Phase | Contents |
|---|---|---|
| 9 | Rename and library — **Implemented** | Settings section rename (all locales), collector library screen with a dashboards tab, and removal of the start-page widget and its preference |
| 10 | Dashboards core — implemented | Schema/validator, renderer, four bundled templates and fake-store tests, migration v4, shell-only commands, sandboxed dashboard tab/library preview, enable prompt, shared Rust conformance vectors. Verify with `cargo test --lib collectors::dashboard::`; dashboard tabs create no native site view. |
| 11 | Builder and assistant — implemented | Local dashboard editor, unsaved live preview, binding/template pickers, local save/delete, and assistant propose/repair/accept/discard flow |
| 12 | Phone widgets | Android App Widget and iOS WidgetKit with shared data, native extraction, background refresh, widget configuration UI, extraction conformance vectors |
| 13 | Community path for dashboards — **Implemented** | `dashboards_share_preview()` returns the exact definition; `dashboards_share_start(dashboard_json)` validates in Rust and sends only that definition through the existing GitHub sign-in/poll flow. The Worker validates and opens a PR at `dashboards/community/<slug>.json`; `.github/workflows/dashboards.yml`, `shared/dashboard-vectors.json` and the contributor guide enforce the contract. No collected data is sent. |

## Invariant amendments

- **Invariant 1:** enabled `http` collectors contact their source host with HTTPS GET; page collectors load only the user's configured pages. Pro sinks contact the user-configured HTTPS POST endpoint or a PostgreSQL/MySQL host with TLS, and send only selected fields from enabled collectors.
- **Invariant 7:** a scheduled read the user enabled is not unasked automation; collectors still cannot click, navigate or submit.
- **Invariant 3:** a site can observe values rendered in its own page. Collector widgets disclose only non-sensitive values, on declared page patterns, on the collector's own host by default; a different host sees a value only after a per-widget confirmation naming that host. The widget introduces no IPC, bridge read or callable data API.
- **Invariant 2:** sink credentials live in the OS secure store, read in Rust only.

## Phases

| # | Phase | Contents | Exit criteria |
|---|---|---|---|
| 0 | Spec | This page reviewed; invariant amendments drafted; decision log entry | Maintainer sign-off |
| 1 | Core, `http` only | `collectors/` module in Rust: schema, validator, SQLite store, scheduler with floors and health, `collectors/official` bundle loader, 3 to 5 official collectors with fixtures | `cargo test` for schema, validator refusal cases (templating, non-HTTPS, below-floor interval), extraction vs fixtures, store retention |
| 2 | Start-page widget and library UI | Shell widget (value + sparkline), library list, enable/disable, host disclosure, broken badge | Works on desktop, iOS, Android; no value shown for a failed sample. **Not yet run on any platform.** |
| 3 | Page collectors | Off-screen webview in the siteview plugin, extractor script, `wait_for`, profile binding | Rust runtime, desktop plugin path and extractor tests (including a DOM fixture, `collectors/fixtures/page-reading.html`) pass. **Unmet:** a run on three unrelated sites plus one without the element on each platform; the native iOS and Android paths were not compiled |
| 4 | Assistant authoring (Pro) | `ai::collector_authoring` validates model output as `Trust::Reviewed`, forces `local.<slug>` ids, test-runs via `Runtime::{http,page}`, and returns a preview with hosts, script powers and readings; `collector_propose`, `collector_repair`, `collector_accept`, `collector_discard` are wired | Validator rejections and fake-runtime test-run previews pass; the shell shows the preview with Accept and Discard |
| 5 | Tab selector | Native tab list, explicit per-chat grants, independent redacted snapshots in recipe and collector previews | Grants are memory-only and drop on tab/chat close; a test shows hostile snapshot content cannot attach another tab; the composer shows chips and the `+` picker |
| 6 | Pro outputs | `collectors_export` returns CSV/JSON; `collector_sinks_list`, `collector_sink_save`, `collector_sink_delete`, and `collector_sink_test` manage HTTPS POST, PostgreSQL, and MySQL sinks. `collectors/store.rs` schema v2 persists non-secret sink config and an outbox; delivery retries with backoff and drops oldest rows after 10,000, recording the count. PostgreSQL and MySQL use SQLx with rustls on desktop; mobile supports HTTPS only. | Sensitive fields are excluded unless explicitly included; DB table identifiers are validated and values are parameter-bound; credentials stay in `SecretStore`. |
| 7 | Injected widgets — **Implemented** | Same-host by default; non-sensitive field selection; per-host cross-host acknowledgment; shadow-DOM renderer; escaped literals at document start | Rust script-generation tests cover host authorization, sensitive omission, opt-out and literal escaping. Values rendered in a page are disclosed to it by design; no test claims otherwise |
| 8 | Community path — Implemented | `src-tauri/src/share/` sends the user-reviewed collector definition; `src/collector-validate.ts` validates it and opens a PR at `collectors/community/<slug>.json`; `.github/workflows/collectors.yml`, `shared/collector-vectors.json` and the contributor guide enforce the contract | Shared definitions become reviewable PRs; the Worker never receives readings |

## Not in scope

- Cloud storage, accounts or sync. If sync is ever wanted it is a separate Pro design with end-to-end encryption and an anonymous install token, and needs its own invariant 1 amendment.
- Background collection for `page` collectors on mobile; the home-screen widget refreshes only public `http` collectors.
- Public-feed collectors run by our Worker (BTC price history from before install). A possible later addition: read-only, no per-user data, no identifiers.

## Decisions on the open questions

1. **Minimum interval:** 15 minutes for every tier (`MIN_INTERVAL_MINUTES`).
2. **Active collector cap:** 3 on a free profile, 25 on Pro (`FREE_ACTIVE_CAP`, `PRO_ACTIVE_CAP`).
3. **Page collectors in the free library:** allowed. The library ships only `http` collectors until a page collector has a fixture that proves stable, but nothing in the tiers forbids a bundled `page` one.
4. **Retention:** 365 days and 20 000 samples per field by default (`Retention`), capped at 3650 days and 100 000 samples; export is the way to keep data longer.

## Verification record

What has actually been run, so the status banner can be trusted. Update a row only with an observed result.

| Item | Result |
|---|---|
| `yarn ts:check`, `lint`, `format:check`, `test`; `yarn check:rust` (fmt, clippy `-D warnings`, 728 lib tests, plugin tests) | Passed on the integration branch before merge (PR #455) |
| CI: desktop builds on Ubuntu and Windows, CodeQL | Passed on PR #455 |
| Worker validator (`openmedia-worker` PR #18): `yarn test` and `yarn check` | Passed (388 tests); merged. Its Cloudflare preview-build check was failing on this PR and on earlier merged PRs; deployment of the new route was not confirmed |
| Android: Kotlin and Rust compile of the background view | `cargo check` for `aarch64-linux-android` (plugin and app) and Gradle `:tauri-plugin-siteview:compileDebugKotlin` passed after fixing a reserved-name error (PR #458). Not run in an emulator |
| iOS: Swift and Rust compile of the background view | `cargo check` for `aarch64-apple-ios-sim` (plugin and app, `IPHONEOS_DEPLOYMENT_TARGET=17.0`) passed, and `xcodebuild -scheme tauri-plugin-siteview -destination 'generic/platform=iOS Simulator' build` of the plugin package on current main printed `BUILD SUCCEEDED`. Not run in a simulator |
| Android native widgets | Passed from `src-tauri/gen/android`: `:tauri-plugin-siteview:compileDebugKotlin`, `testDebugUnitTest` (37 tests, including `WidgetExtractionTest` 1/1 against the classpath `shared/collector-extract-vectors.json`), `processDebugManifest` and `mergeDebugResources`; Gradle printed `BUILD SUCCESSFUL in 36s`. The merged manifest contains the provider/config activity and the merged resources include the widget provider XML, layout and preview drawable. Not run on a device or emulator. |
| iOS widget-core vectors | `swift test` in `src-tauri/widget-core`: 1 test, 0 failures; `testSharedVectors` passed. |
| iOS WidgetKit extension | `xcodebuild -project openmedia.xcodeproj -scheme OpenMediaWidgets -destination 'generic/platform=iOS Simulator' -derivedDataPath /tmp/nv-dd CODE_SIGNING_ALLOWED=NO build`: `** BUILD SUCCEEDED **`. Used a temporary shared scheme targeting only the extension; no simulator runtime test. |
| XcodeGen project sync | `xcodegen generate` found the committed `openmedia.xcodeproj/project.pbxproj` stale against `project.yml`; regeneration added missing collector/dashboard source references. |
| Full iOS app, simulator/debug | `cargo build --target aarch64-apple-ios-sim` finished in 2m 09s. `tauri ios build --debug --target aarch64-sim --no-sign` produced `src-tauri/gen/apple/build/arm64-sim/OpenMedia.app`. Build warned that the widget extension's `CFBundleShortVersionString` is `1.0` while the containing app is `1.0.13`; investigate before store submission. No simulator/device launch. |
| macOS desktop app in the VM (Pro build; ad-hoc signed debug build with four temporary community fixtures): `market.official.bitcoin` samples stored over five runs; Collectors detail screen reached through Settings > Sites and recipes; example.com badge rendered after the user turned on "Show on page" | Observed on `fix/collectors-page-desktop`. Start-page widget rendering not observed. Pro entitlement of the build not confirmed |
| Page collectors on three unrelated sites plus one without the element (invariant 9), macOS only | Partly observed: example.com, en.wikipedia.org and news.ycombinator.com each stored samples or matched; a missing-element fixture paused with `missing was not found on the page`. Not run on iOS, Android, Windows or Linux |
| Injected widget: same-host render, other host blocked until confirmed, macOS only | Partly observed: badge "Example: Example Domain" on example.com; no badge on en.wikipedia.org or news.ycombinator.com. The confirmed-host acknowledgement path was not run. Not run on other platforms |
| Scheduled page read never clicks, submits or navigates (invariant 7), macOS only | Forced read of the news.ycombinator.com page collector: before and after accessibility trees and screenshots matched except the clock. The accessibility tree does not show the hidden webview, so absence of a webview is not proven |
| PostgreSQL sink against local PostgreSQL 14 TLS and plaintext clusters | Passed on macOS with `cargo test -p openmedia --lib collectors::tests::live_ -- --ignored --nocapture --test-threads=1`: save/list/test, ordered inserts, no-TLS refusal, outage retention and backoff retry after restart, outbox drain, password absent from `collectors.db`, PostgreSQL logs and error text, hostile identifier rejection, and delete. |
| MySQL sink against a local MariaDB 11.4 TLS server (MySQL protocol) | Passed on macOS with `cargo test -p openmedia --lib collectors::tests::live_mysql_sink_tls_delivery_and_retry -- --ignored --exact --nocapture`: TLS required, plaintext-server refusal, ordered inserts, connection loss with backoff retry and recovery, outbox drain, password absent from `collectors.db`, Docker logs and errors, hostile identifier rejection, and delete. |
| HTTPS POST sink against local self-signed TLS server | Passed in the same focused test command: rustls rejected the certificate for both sink test and delivery; sanitized error text contained no password and the outbox retained the sample. |
| Assistant tab selector in the shell | Observed on macOS (Pro debug build, clean frontend): Chat mode opens the chat pane; the `+` picker lists open tabs, attaching one shows a removable chip, and removing it restores the `+` entry; the payload preview text reads that it is exactly what will be sent. Not verified: separate per-tab sections in the preview (its text was truncated in the accessibility tree). A dummy provider entry, deleted afterwards, was needed to reach the preview; nothing was sent |
| Start-page widget | Removed (the shell has no home screen to put it on); replaced by dashboards. The row's earlier observation no longer applies |
| Pro Export (CSV/JSON, formula neutralization) and Sinks screens in the UI | Not run in the app. The export serializer and sink logic are unit-tested and the sinks were exercised live (rows above) |
| Cross-host widget confirmation and revoke | Not run: no bundled collector has a `widget` section and the bundle used could not be rebuilt with a test one |
| Invariant 9 (multi-site page collectors and widgets) | NOT RUN across platforms: Android ran Bitcoin only; no three-site matrix/no-element case. Windows/Linux page collectors and widgets were not run. On iOS only a simulator snapshot was inspected, not a live app run |
| macOS frontend bundle startup (Tart, macOS 27.2) | A build from a worktree with separately installed `node_modules` embedded `index-CNW4IulE.js` and remained on the splash screen. A clean build with `node_modules` symlinked to the main checkout reached the Google Search home page; source trees were identical. A later debug build from `origin/main` (`d81c235`) was built, copied, signed, and launched, but its post-launch UI was not checked |
| v2 (library, dashboards, builder, widgets, community share): `yarn ts:check`, `lint`, `format:check`, `test` (984) | Passed on the integration branch before merge (PR #469) |
| v2 Rust: `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings` (with the pre-existing Linux `type_complexity` lint and `dead_code` allowed), `cargo test --workspace` on Ubuntu | Passed in a CI run on the merged branch before merge (run 47588503081). Local runs were not possible (disk) |
| Widget extraction parity (Rust, Kotlin, Swift) | The Rust test and `swift test` (macOS runner, `widget-core`) consume `shared/collector-extract-vectors.json` and passed. The Kotlin JVM test was written but not run |
| Android widget runtime (debug build, `Medium_Phone` AVD) | **PASS:** `yarn build android` produced a debug APK; `adb install` and app launch succeeded. The Bitcoin detail screen showed `On` after its API disclosure prompt was accepted. **FAIL:** The launcher picker listed OpenMedia 2×1, but adding it opened the config activity with “Enable a collector in OpenMedia before adding a widget.” No `collectors-widget.json` was present in app-private files. **NOT RUN:** widget rendering, scheduled refresh, offline/stale state and page-collector behavior. |
| iOS WidgetKit runtime (iPhone 18 Pro Max, iOS 27.2) | **PARTIAL:** The App Group container and `collectors-widget.json` were observed; its Bitcoin entry had `enabled: false` and stored LKR/USD/EUR samples. **NOT RUN:** no home-screen widget was added or rendered; UI driving was blocked by the installed idb version's missing Xcode 27 `SimulatorKit.framework` and `computer.control.acquire` returning `no-ui`. |
| Collector library and Bitcoin enable flow (macOS, Tart 27.2) | PASS: Settings read “Sites, recipes and collectors”; Collectors/Dashboards tabs and Official/Community/Local source filters were visible. Bitcoin detail showed LKR/USD/EUR fields before enablement; after enabling, the control read “Disable Bitcoin price”, and the guest database had a sample for each field |
| Dashboards: library, tab, and builder (macOS, Tart 27.2) | PARTIAL: opened all four official templates; Price history and Single value showed Bitcoin at 43807 USD, and Ticker list showed Bitcoin at 43807 USD plus “Ethereum no data” and “Euro / USD no data” while those collectors were off. The comparison template opened, but rendered values were not confirmed. Duplicated Ticker list, edited name/HTML, inserted Bitcoin USD via the binding picker, and saw 43807 USD in live preview. Script-tag, onclick-attribute, and external-URL drafts were rejected with validation errors; saved the draft but did not reopen/delete it. Sandbox isolation, stale state, and complete off-state behavior were not verified |
| Dashboard assistant: propose, preview, accept, repair | NOT RUN in the app |
| Pro entitlement shown in UI | NOT CONFIRMED; the latest build used the debug `pro` override, but its post-launch UI was not inspected |
| Pro Export CSV/JSON, Sinks UI/HTTPS POST, and dashboard share preview | NOT RUN in the app; no export, sink request, or share preview was exercised |
| Dashboard and collector share routes in the Worker | `yarn test` and `yarn check` passed (394 tests); PRs merged; deployment and a real share through GitHub not exercised |
