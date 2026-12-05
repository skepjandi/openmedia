# Collectors

> **Status: Partial implementation.** Collector core, runtime, storage and scheduler code exist, as does the core of assistant proposal validation and test-run preview (`src-tauri/src/ai/collector_authoring.rs`). Provider/shell authoring integration and the tab selector remain incomplete; phase status below records their blockers.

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
  "id": "market.official.btc-lkr",
  "name": "Bitcoin in LKR",
  "version": "1.0.0",
  "source": { "kind": "http", "url": "https://api.example.com/v1/price?pair=BTCLKR", "format": "json" },
  "extract": [
    { "name": "price", "path": "data.price", "parse": { "number": { "min": 0 } }, "unit": "LKR" }
  ],
  "schedule": { "everyMinutes": 30 },
  "retention": { "days": 365, "maxSamples": 20000 },
  "meta": { "summary": "Live BTC price in Sri Lankan rupees", "homepage": "https://example.com" }
}
```

A `page` source replaces `url`/`format` with `match` patterns, a `wait_for` selector (with timeout) and `extract` entries that use `css` plus `text` or `attr` instead of `path`.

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
- **Page collectors** load the page in an off-screen webview bound to the collector's profile (cookies stay in that profile, invariant 8). This is a `SiteView` contract addition, so it needs the desktop child-webview path and the mobile plugin path. The extractor is an injected script written by the app, not by the collector.
- **`http` collectors** need no webview and run on every platform from Rust.

## Widgets

- **Start-page widget (first).** Rendered in the app shell from the store. No site is involved.
- **Injected widget (later).** A widget placed in a site's own page. A closed shadow DOM only isolates styles; it does **not** hide values from the site. Anything rendered there is disclosed to that site, so:
  - default **same host only**: a widget on `store.example` may only show collectors whose `match` host is `store.example`;
  - a collector field may be flagged `sensitive` (anything from account or logged-in pages); a sensitive field is never injected, only shown in the shell;
  - cross-host display needs a per-widget confirmation naming the site that will see the value, and official collectors ship with it off;
  - "show on page" is a separate switch from "collect";
  - values are written into the injected script as literals at document start; the widget has no IPC, no bridge read, and nothing the page can call returns collector data; no live updates after load.

## Agent: tab selector

The assistant today reads only the open tab. The selector adds more, with a bigger prompt-injection surface (a hostile tab can try to steer the assistant at another tab and the model provider receives both).

- Default is the current tab. The `+` button lists open tabs; each added tab shows as a chip and is never attached automatically.
- Read-only snapshots, redacted per tab (invariant 6); the preview of what is sent lists each tab.
- Grants last for the chat session, are dropped when a tab closes and are never saved.
- The selector is authoring context. A collector is bound to a URL pattern, never to a tab.

**Implementation status:** the native session-list API is exposed by `tauri-plugin-siteview`
on desktop and mobile; `commands::collector_tabs_list` and `collector_tabs_attach` expose only
sessions in the active profile. `ai::tabs::Grants` stores explicit per-chat selections in memory;
the `siteview:closed` event drops a closed session, and `collector_tabs_end` drops a chat's grants.
`ai_prepare` and collector proposal commands independently snapshot and redact each selected tab.
This is backend support; no shell selector UI is implemented yet.

## Sharing and the library

Same pipeline as recipes: *Share on GitHub* through the existing Worker opens a pull request; the Worker validates against the collector schema (a new validator, same role as for recipes) and never receives collected data. Library UI mirrors the recipe library (tags, status, update when the bundled version is higher). Official collectors need a fixture (a saved DOM or JSON response) and a test that extraction yields the expected value.

## Invariant amendments (to land with the code, in `AGENTS.md` and `security.md`)

- **Invariant 1:** new network destinations, only while a collector the user enabled is due: the host of each enabled `http` collector (HTTPS GET, cookie-free, no identifiers), plus the pages of `page` collectors, which are sites the user already chose. Pro sinks send only to an address the user entered.
- **Invariant 7:** a scheduled read the user enabled is not unasked automation; collectors still cannot click, navigate or submit.
- **Invariant 3:** collected data is reachable from a site webview only through an injected widget under the same-host rule above.
- **Invariant 2:** sink credentials live in the OS secure store, read in Rust only.

## Phases

| # | Phase | Contents | Exit criteria |
|---|---|---|---|
| 0 | Spec | This page reviewed; invariant amendments drafted; decision log entry | Maintainer sign-off |
| 1 | Core, `http` only | `collectors/` module in Rust: schema, validator, SQLite store, scheduler with floors and health, `collectors/official` bundle loader, 3 to 5 official collectors with fixtures | `cargo test` for schema, validator refusal cases (templating, non-HTTPS, below-floor interval), extraction vs fixtures, store retention |
| 2 | Start-page widget and library UI | Shell widget (value + sparkline), library list, enable/disable, host disclosure, broken badge | Works on desktop, iOS, Android; no value shown for a failed sample |
| 3 | Page collectors | Off-screen webview in the siteview plugin (desktop child webview, iOS and Android native), extractor script, `wait_for`, profile binding | Run on at least three unrelated sites per platform, plus a site that lacks the element (collector fails cleanly) |
| 4 | Assistant authoring (Pro) | `ai::collector_authoring::propose` validates assistant output as `Trust::Reviewed`, assigns a `local.<slug>` id, and runs the collector through `Runtime::{http,page}` before returning its collector, contacted hosts, script code and powers, and readings; `accept` saves and enables | **Partial:** core validation and test-run preview are implemented; provider command wiring, repair flow and shell preview/accept UI remain |
| 5 | Tab selector | Chips, `+` picker, per-tab redaction preview, session-scoped grants | **Blocked:** requires a Rust-only, cross-platform open-session cache/list API; test with a hostile tab trying to read a second one |
| 6 | Pro outputs | CSV/JSON export; HTTPS POST sink; direct database sinks (Postgres first, then MySQL) with credentials in the secure store, TLS required, write-only to a table the user names, desktop first and mobile once the driver size and connection behavior are proven | Sinks never receive `sensitive` fields unless the user ticks them; a failed connection never loses a sample (queued locally) |
| 7 | Injected widgets | Same-host rule, `sensitive` flag, shadow-DOM render for style isolation, literals at document start | A widget shows only authorized, non-sensitive same-host values; a `sensitive` value is never rendered; a cross-host value renders only after the confirmation naming the site. Values rendered in a page are disclosed to it by design, so there is no test that the page cannot read them |
| 8 | Community path | Collector schema in the Worker, `collectors/community/`, contributor docs, CI | A shared collector becomes a reviewable pull request |

## Not in scope

- Cloud storage, accounts or sync. If sync is ever wanted it is a separate Pro design with end-to-end encryption and an anonymous install token, and needs its own invariant 1 amendment.
- Background collection on mobile.
- Public-feed collectors run by our Worker (BTC price history from before install). A possible later addition: read-only, no per-user data, no identifiers.

## Open questions

1. Minimum interval: 15 minutes, or longer on the free tier?
2. Active collector cap per tier.
3. Should `page` collectors be allowed in the free library tier, or only `http` until phase 3 is proven on mobile?
4. Retention default and whether export is the only way to keep data longer.
