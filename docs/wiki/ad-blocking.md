# Ad Blocking

> **Status: Implemented on iOS, Android and macOS.** Bundled EasyList, EasyPrivacy, uBlock, Brave, AdGuard Mobile and Peter Lowe filter data feed six default WebKit content-rule lists; optional cookie-notice, adult, gambling and social-widget groups compile as separate lists. iOS also bundles Brave's iOS-specific rules. URL-matched filter-list scriptlets and a link cleaner are registered at document start on supported native webviews. The macOS site view uses WebKit rule lists; Windows and Linux do not currently block network requests. See [Verified results](#verified-results) for the exact checks; live-site ad removal is not guaranteed.

> **Pro.** Ad and tracker blocking (categories, cookie notices, popups, your filters, the native content-blocker lists) needs Pro on iOS, Android and macOS ([Paywall](./paywall.md)). Without it no list is installed and no cosmetic filter runs; the saved choices are kept. Windows and Linux are fully free.

## What it does

Native content rules block requests and hide supported elements. Filter-list scriptlets also run in the page's JS realm at document start where supported; page code can observe or override them. No scriptlet grants Tauri IPC, and the app never downloads filter lists.

## Why this engine

| Option | Verdict |
|--------|---------|
| **Brave [`adblock`](https://github.com/brave/adblock-rust) crate** (Rust, MPL-2.0) | **Chosen.** Maintained: 0.13.5 released 2026-10-28, last push 2026-11-05, about 1.4M downloads. Parses ABP/uBO syntax and has a built-in converter to Safari content-blocking JSON (`content-blocking` feature). Same language as the core, no Swift dependency, converts both bundled lists in about 0.2 s in a release build. |
| AdGuard `SafariConverterLib` (Swift) | Not adopted. A second language and dependency for the same output; its license is believed to be GPL-3.0 **[INFERENCE: not checked this session]**, which the undecided project license ([roadmap](./roadmap.md#open-questions)) should not be committed to by accident. |
| uBlock Origin / uBO Lite | Not embeddable: browser-extension APIs, not a library for a `WKWebView`. |
| Injecting a blocking script | Rejected: cannot stop network requests, runs after the page's own scripts, and is visible to the page. |

On iOS a `WKWebView` cannot intercept requests, so a matching engine at runtime (what `adblock`'s `Engine` does on Android or desktop) is not an option; WebKit's content rule lists are the only mechanism, and the converter is the part of the crate that matters here.

## How it works

```mermaid
flowchart LR
  Lists["Bundled lists + Brave resources"] --> Conv["ad_block.rs\nparse + convert"]
  Conv -->|"JSON, cached by content hash"| Cache[("app cache dir\nad-block/*.json")]
  Cache --> Open["open_site / set_ad_block"]
  Open --> Native["native site-view plugin"]
  Native -->|iOS| Store[("WKContentRuleListStore")]
  Store --> View["WKWebView"]
  Native -->|Android| Intercept["shouldInterceptRequest"]
  Intercept --> View2["Android WebView"]
  Lists --> Engine["cached adblock Engine\nURL-matched scriptlets"]
  Engine -->|"main-frame, document-start, origin guarded"| Native
```

- **Lists.** Fifteen sources, bundled unmodified (see `blocklists/README.md`): EasyList and EasyPrivacy (general ads and trackers); uBlock filters, Privacy, Badware risks, Resource abuse (uBlock Origin's own lists, which catch what EasyList misses and add malware and scam hosts); Unbreak and Quick fixes (exceptions, see below); Brave Specific, Brave Firstparty, Brave Firstparty Regional and Brave Firstparty CNAME (first-party-served trackers and CNAME-cloaked hosts, which a list of third-party rules cannot see); AdGuard Mobile Ads and Peter Lowe's host list (mobile ad networks); and EasyList Cookie (optional cookie-notice filters). iOS additionally bundles Brave iOS Specific, which includes fallback YouTube rules. A test checks that every default group and the optional cookie group converts to between 1 and 150,000 rules, WebKit's cap.
- **Groups.** WebKit applies an exception (`ignore-previous-rules`) only to rules in the same content-rule list, so an Unbreak list compiled by itself would override nothing. Sources are therefore converted in six groups (`easylist`, `easyprivacy`, `ublock`, `brave`, `brave-cname`, `mobile`) and the exception lists (uBlock Unbreak and Quick fixes, about 1,300 exceptions) ride in every group. Their few blocks are duplicated, which is harmless. Before, the exceptions inside one list never reached another list's blocks.
- **Scriptlets.** `AdBlock::scriptlets_for_url` lazily builds and caches an `adblock::Engine` from the bundled filter data and Brave resource bundle. It returns scriptlets matched to the session's starting URL. Rust wraps them with main-frame and exact-origin checks; iOS registers them as a main-frame `WKUserScript` at document start. Android registers them with `addDocumentStartJavaScript` when supported, and skips them otherwise. The global and per-site switches control registration; recipe scripts remain separate.
- **Ids.** A group's id is `openmedia-<group>-<16 hex of SHA-256(converter revision + the text of each of its lists)>`. A new list version or a new converter revision gives a new id; nothing is invalidated by hand. `CONVERTER_REVISION` in `ad_block.rs` must be bumped when the `adblock` crate is upgraded.
- **Conversion runs once per version.** `AdBlock::rule_lists` writes `<id>.json` to `<app cache>/ad-block/` only if it is missing and deletes files of older versions. It runs on a blocking thread (`spawn_blocking`) because the first run parses several megabytes.
- **Compilation runs once per version too.** iOS asks `WKContentRuleListStore` for the id first and reads the JSON file only on a miss. Compiled lists persist in WebKit's store. The page opens while missing lists compile in the background, so its first load may be unblocked; later navigation uses the compiled rules. Rust converts lists at launch (`lib.rs`).
- **Subdomains.** The converter emits bare domains for element-hiding rules (`example.org##.ad`). WebKit matches a bare `if-domain` only against that exact host, so `include_subdomains` prefixes `*`; without it most domain-specific hiding rules would be inert on `www.` hosts. Checked on macOS WebKit (see roadmap decision log).
- **The settings.** `adBlock` in the profile's `library.json`, on by default; older files load as on. `set_ad_block(enabled)` updates native rule lists and scriptlet registration. The Settings switch is global. Page Tools also offers **Blocking off on this site**, stored by registrable domain in the active profile; `set_ad_block_disabled_site` updates each open session independently, reloads the visible page, and leaves other sites and the global choice unchanged. The switch is in Page Tools → *This site*; it turns off the filter lists (including the cookie list), the filter-list scriptlets and the link cleaner for that site's views. The separate *Block pop-ups and redirects* setting stays global: it is also the guard that keeps a page's sign-in windows apart from its ad windows, and the native views hold it for the whole app, not per site. Android reapplies the saved choice as navigation changes a session's registrable domain. The global switch takes precedence, and the per-site choice remains saved while global blocking is off.
- The optional **Cookie notices** setting is off by default. When enabled, the bundled EasyList Cookie rules are compiled as their own WebKit list, with shared breakage exceptions, and are attached only while global blocking is on and the site has not opted out. List files are bundled; the app never fetches them at runtime. The cookie list's own header specifies CC BY 3.0; see `blocklists/README.md`.
- The optional **Adult content**, **Gambling**, and **Social widgets** categories use separate, small OpenMedia-authored lists in `blocklists/openmedia-*.txt`. They are opt-in per profile and bundled as app data, never downloaded. The seed files contain 5, 4, and 4 filter entries; Settings reports the exact converted WebKit rule count. OpenMedia wrote them under MPL-2.0, with no copied upstream filter content. They are deliberately minimal while larger candidate lists receive license and rule-cap review.
- The adult category may be enabled normally, but disabling it, disabling global blocking while it is enabled, or exempting a site requires the native owner authentication check. The shell cannot bypass this: Rust checks each loosening path before updating the active profile's native rules.
- **Android.** The same converted JSON is read by `BlockingRules` (`android/src/main/java/surf/openmedia/siteview/BlockingRules.kt`) and matched in `shouldInterceptRequest`. WebView's URL filter is an unanchored regex; each rule file is streamed by `JsonStream` (about 180,000 rules across the bundled lists, far more than the app heap holds as parsed JSON) and each rule keeps its filter text, compiling its `java.util.regex.Pattern` only the first time a request reaches it, with domain and resource conditions interpreted against the top document. Scriptlets are independent of request interception and require AndroidX document-start support.
- **Failure.** If blocker data cannot be built or a native list fails, browsing remains available and the failure is reported; failed global, cookie-list and category changes are not persisted.
- **My filters.** Settings > Ad blocking > My filters takes the reader's own pasted rules and runs them through the same converter as one more rule list, `openmedia-mine-<hash>.json`, beside the bundled ones. The text is untrusted input (it can be pasted from anywhere), so `user_filters::sanitize` first cuts it to plain network rules and `##` hiding: scriptlets (`+js`), redirects, header or body rewrites, `$popup` and procedural cosmetics are refused and counted, never converted. At most 256 KiB are kept and no line may pass 2,000 characters; nothing is saved if the list cannot be built, so the earlier one stays in force. The text lives in the profile library as `userFilters`, is saved as written, and stays on the device: it is not part of a backup and nothing fetches or uploads it. On iOS and macOS the list compiles into the WebKit store like the others, so the first page after a change loads unblocked and the next navigation is blocked (checked on an iOS 27.3 simulator, a macOS 27.2 VM and an Android API 37 emulator: the block rule, the hide rule, an element the rules do not name and a run with no rules). Android reads only the network rules, so `user_filters::hide_script` carries the `##` lines (and `#@#` exceptions) as a style added in each frame by the page script (left out on a page whose recipe sets `elementHiding: false`, as on the other platforms); each selector is its own `insertRule`, so one that is invalid, or one trying to close its rule early, is dropped alone. That script is built when a page opens, so on Android a hide rule applies from the next page opened. Windows and Linux do not block requests (see Limitations) and take nothing from it. In the macOS 27.2 VM a page served from `127.0.0.1` was neither blocked nor hidden while the same page served from the guest's own network address was, and the iOS simulator did block on `127.0.0.1`; the cause was not investigated, so check blockers on macOS from a non-loopback address.
- **Per-site element hiding.** A recipe can turn the lists' element-hiding rules off for its own site (`performance.adBlock.elementHiding: false`, see [Recipe Format](./recipe-format.md#adblock)); request blocking stays. `AdBlock::rule_lists_without_hiding` derives `<id>-net.json` (the same rules minus `css-display-none`) from each full list's file and keeps it beside it; the native side's store cleaning treats `X-net` as a variant of `X` (`VARIANT_SUFFIX`, `is_kept_in_store` on macOS, `ruleListBase` on iOS), so opening one kind of site never deletes the lists another uses. Android reads the lists' files by path and has no store, so it only receives the shorter lists. The first open of such a site after an install or a list update compiles the `-net` lists in the background, like any list.

## Link cleaning

`blocklists/openmedia-link-cleaner.js` runs with the scriptlets, in the main frame at document start on every page. When the user follows a link (a `click` or `auxclick`, captured before the page's own handlers) it rewrites that link's `href`:

- removes tracking query parameters (`fbclid`, `gclid`, `mc_eid` and others, Brave's `query-filter`, everywhere; Brave's `clean-urls`, only on the sites that list them, for example Facebook's `__tn__`, `set` and `source`);
- replaces a redirect-tracker address with the page it leads to (Brave's `debounce`: a destination in a query parameter, in base64, or in the path). Rules Brave ties to a user preference (leaving AMP pages) are not applied. At most three hops, and only `http(s)` destinations.

Rust (`link_clean.rs`) validates the three JSON files and puts them in front of the script as `window.__openmediaLinkRules`; the script deletes that global before the page can run. It never navigates, clicks or requests anything, and no IPC is reachable from it. It does not touch a server redirect or navigation the page's own script starts.

The shell's own addresses get the same cleaning through the `clean_link` command (`link_clean.rs`, a Rust port of the same rules, reading the same bundled data): an address typed or pasted in the address bar, **Share** on iOS and Android, and **Copy link** on the Mac and in the keyboard shortcut. It returns the address unchanged when global blocking is off or the site has *Blocking off on this site* set. If the command fails, the address as given is opened, shared or copied: the cleaner is an extra and never stands between the person and a site they typed. Tested in `src/shared/linkCleaner.test.ts` (the page script) and `link_clean::tests` (the Rust port).

> Recipes have the same primitive as data: a [`prune` rule](./recipe-format.md#the-prune-rule) removes items from the JSON of the page's own same-origin `fetch`/`XMLHttpRequest` responses (the `json-prune` idea, but a declarative recipe rule with an off switch, not a scriptlet). The ad-blocking scriptlets here stay in the filter lists; `prune` is for the content a user chooses to remove from a feed.

## YouTube ads

Why the earlier setup left a black screen: the ad **media** come from the same `googlevideo.com` hosts as the video, so the only network rule that can hit them (Brave iOS Specific, `ctier=L`) leaves the player holding an ad it can never play. The uBlock Origin scriptlets that Brave's lists use to remove the ad from the player response (`json-prune`, `set`, `trusted-replace-xhr-response`) were also inert: the bundled Brave resource bundle holds only Brave's own scriptlets, and a rule naming a scriptlet the engine does not have injects nothing. Android bundles no YouTube rules at all.

`blocklists/openmedia-specific.txt` names one scriptlet, `openmedia-youtube-ads`, for `youtube.com` hosts; `ad_block.rs` registers its code (`openmedia-youtube-ads.js`) as an engine resource. In the page's main world it:

- deletes `adPlacements`, `playerAds` and `adSlots` from every player response, so no ad is scheduled and nothing is left to block (`JSON.parse`, the `ytInitialPlayerResponse` and `ytInitialData` globals, `fetch` and `XMLHttpRequest` on `/youtubei/v1/`);
- drops ad tiles from feed, search and watch-next data (`adSlotRenderer`, `promotedSparklesWebRenderer`, ... see the file) and ad entries from the Shorts sequence (`reelWatchEndpoint.adClientParams.isAd`);
- runs a watchdog every 500 ms: while the player has `.ad-showing` it mutes the video and seeks to its end; after about 3 s it reloads the same video once, which fetches a pruned player response. It never clicks anything.

`scriptlets_for_url` also matches the other forms of the starting host (`example.com`, `www.`, `m.`), each under its own exact-origin guard: a phone is redirected from the bare host to `m.`, and the start URL's origin alone would leave every scriptlet inert after that.

Sources for the target keys: uBlock Origin `filters/filters.txt` and `quick-fixes.txt` (`json-prune`, `json-prune-fetch-response ... reel_watch_sequence`, `json-edit-fetch-response ... get_watch`), Brave iOS Specific (the same keys). **Not verified:** on a device against live YouTube ads; the scriptlet's logic is covered by `src/shared/youtubeAds.test.ts` against recorded-shape JSON only, and the `XMLHttpRequest` path and the watchdog have no test.

## Twitch video ads (assessed 2026-12-18)

> **Status: Decision — not implemented.** No Twitch-specific engine code or recipe rule is shipped.

Twitch's live-video ads are not ordinary ad requests that the bundled URL lists can block. Twitch stitches ad segments into the same HLS media playlist and CDN stream used for live video (SSAI); the ad and live media can therefore share a host. Blocking the request can leave the player with missing segments and a stalled or black stream. Twitch's own player worker fetches the playlist, outside the page `fetch`/XHR wrappers used by recipe `prune` rules; see [Prune rules](./site-runtime.md#prune-rules).

**Generic primitive considered.** A recipe-data-driven `workerProxy` could, in principle, wrap a page-created Worker, intercept its playlist `fetch`, and apply a generic HLS transformation. That would be a new cross-platform runtime and recipe capability, not a small extension of `prune`: the current engine has no Worker patching or worker response-rewrite facility, the page's `fetch` hook does not reach a worker, classic and module workers differ, and worker construction, CSP, early injection and Android's late-start fallback affect whether interception works. A narrow “remove ad-marked segments” transform is not a safe SSAI solution: it removes media from a continuous stream and can break timestamps, discontinuities, codecs, segment numbering and playback. The community implementations that aim to keep video playing do substantially more: Purple Adblock and TwitchAdSolutions describe detecting break markers, fetching alternate player-type playlists, aligning/replacing segments and handling client-side ads. Those tactics rely on undocumented, changing Twitch endpoints and player behavior; they do not establish a stable generic recipe primitive.

| Platform | Spike verdict |
|---|---|
| Desktop | The injected page script could theoretically patch `Worker` before player startup, but a robust, reversible proxy plus worker script loading and HLS response handling is a new subsystem. No safe, small generic primitive identified. |
| Android | Document-start injection could theoretically patch workers, but only where WebView document-start support is available; the `onPageStarted` fallback may be too late. Native request blocking does not supply the missing safe playlist rewrite. A shared feature would need to preserve this platform gap or add a separate native path. |
| iOS / macOS | Not in this spike. WebKit's content rules block URLs but do not rewrite worker response bodies; a page-worker path would still require separate compatibility work and platform verification. |
**What this spike actually verified.** This was source and repository research only: no Twitch page, live stream, or device was run. The desktop and Android rows above are feasibility assessments from this repository's injection paths, not measurements that Twitch creates a worker there or that our injection beats it. Both platform-specific answers remain **unverified**; the go/no-go is against adding the generic primitive, not a claim that Twitch worker interception itself was tested.

The current [TTV AB](https://github.com/GosuDRM/TTV-AB) and [Purple Adblock](https://github.com/arthurbolsoni/Purple-adblock) projects show that worker-path playlist replacement is being actively maintained in browser extensions, with backup selection and playback recovery beyond a marker filter. TTV AB states support for Chromium desktop and recent Firefox and warns that it does not work on WebKit/iOS; this is the vendor's compatibility claim, not an OpenMedia test. Such extension-specific support does not establish that the same interception is viable in OpenMedia's WebViews.


**Decision: do not implement Twitch video-ad blocking or add a `workerProxy`/playlist-filter recipe field.** It is not justified as a generic, safe primitive by this spike. A recipe can describe site knowledge, but cannot make a fragile, site-specific SSAI evasion algorithm generic merely by storing its markers as data. Reconsider only after identifying a bounded, player-agnostic HLS transform that preserves playback, can be disabled/reversed, works across the targeted platform worker implementations, and has synthetic playlist tests plus multi-site/platform verification.

**Maintenance and breakage risk.** High and continuous: Twitch changes playlist markers, worker packaging, tokens and player behavior; even community tools report buffering, black screens, quality changes and conflicts when another blocker also wraps the worker. A built-in approach would need ongoing upstream monitoring, fixtures and device testing. No official Twitch statement specifically addressing these playlist-rewriting methods was located in this review. Twitch's supported no-ad options are [Turbo](https://www.twitch.tv/turbo) and channel subscriptions where the creator enables ad-free viewing ([Twitch help](https://help.twitch.tv/s/article/disabling-prerolls)); this decision is not legal advice or a claim that ad blocking violates Twitch's terms.

**Sources:** [Purple Adblock architecture](https://github.com/arthurbolsoni/Purple-adblock/blob/main/docs/architecture.md) and [observed ad playlist behavior](https://github.com/arthurbolsoni/Purple-adblock/blob/main/docs/server/ads.md); [TwitchAdSolutions](https://github.com/ryanbr/TwitchAdSolutions) (community approaches and stated buffering/player-reload tradeoffs); [AdBlock's Twitch explanation](https://helpcenter.getadblock.com/adblock-help-center/does-adblock-block-ads-on-twitch) (ads inserted into the stream; blocking may mean blank/muted video).

## What it cannot do

Filter conversion and scriptlet resources cover only supported parts of the upstream lists. This is not Brave Browser parity:

- Unsupported procedural cosmetic filters, `$redirect`, resource replacement, `$removeparam`, `$csp`, and scriptlet names missing from the bundled Brave resource set do not run. Only default, zero permissions are used; privileged scriptlets are disabled.
- **First-party and in-stream ads are not guaranteed to be blocked.** YouTube is handled by `blocklists/openmedia-youtube-ads.js` (see [YouTube ads](#youtube-ads)); it removes ads by editing the page's data, which Google can change at any time. An ad stitched into the video stream itself is only skipped by a watchdog that mutes it and seeks to its end, which needs the video to have loaded.
- Scriptlets match the session's starting URL. They are main-frame and origin guarded, but are not re-matched for same-origin navigation within that session.
- Android without document-start support gets network blocking only: no blocker scriptlets and none of the reader's My filters hiding, which rides on the page script. The bundled lists hide nothing on Android in either case.
- Anything past WebKit's per-list rule cap.

## Updating the lists

```bash
scripts/bump-blocklist-pins.sh      # optional: pins to each upstream's latest commit
scripts/update-blocklists.sh
cargo test --manifest-path src-tauri/Cargo.toml --lib -- ad_block:: link_clean::
yarn vitest run src/shared/linkCleaner.test.ts
scripts/check-blocklists-webkit.sh  # macOS: compiles every converted group with WebKit
```

Lists change only with an app release. The scheduled **Blocklists** workflow (`.github/workflows/blocklists.yml`) does the five steps weekly and opens a pull request when the data changed; it merges and releases nothing, and the same checks run on every pull request that touches the lists. Runtime updates would add a network destination and need an [invariant 1](../../AGENTS.md) decision. EasyList/EasyPrivacy are dual-licensed (CC BY-SA 3.0 and GPLv3); Brave data is MPL-2.0; uBlock and AdGuard lists carry their own licences (see `blocklists/README.md`).

`scripts/check-blocklists-webkit.sh` is the only check that uses WebKit's own compiler: one rule it rejects fails a whole list on a device, and Rust cannot see that. On an Apple-silicon Mac the six groups compile in about 8 s in total (EasyList and EasyPrivacy 2.5 s each). A device is slower, and the compile happens once per list version; until it finishes the first page loads unblocked.

## Limitations

- Optional EasyList Cookie rules are bundled, attributed and off by default. The converted group contains 26,873 rules, below WebKit's per-list cap. AdGuard Base (121,000 rules, mostly EasyList again, 14 MB compiled), Hagezi Pro (237,000 host rules, over the cap) and Brave Social (blocks Facebook and LinkedIn sign-in embeds) remain out.
- Scriptlets are matched once, for the starting host (and its `www.` and `m.` forms), in the main frame. uBlock's own scriptlets (`set-constant`, `json-prune`, ...) are not in the bundled resource bundle, so rules naming them inject nothing; bundling them means shipping GPLv3 code and needs a licence decision.
- On Android a rule is matched by `BlockingRules.kt`, not by the `adblock` engine, so `$important`, `$badfilter` and `$redirect` resources are not honored there.
- Procedural cosmetic filters (`:has-text`, `:xpath`), `$removeparam` filters from the lists (Brave's link-cleaning data covers the common parameters instead), CNAME uncloaking at the DNS level, and network blocking on Windows and Linux.
- Counting blocked requests. WebKit does not report matches for content rule lists.

## Verified results

Runs on an iPhone 17 Pro Max simulator (iOS 26.5) with the real app and a local fixture page over `http://localhost` (temporary `NSAllowsLocalNetworking`, since removed). The page loads a Google Analytics script, an AdSense script, its own script, and an element with id `ad_banner`, then posts what happened to a local server.

| Check | Result |
|-------|--------|
| Both real lists compile in WebKit and persist in the app's content rule store | Yes (macOS WebKit: 2.1 s and 1.8 s; iOS simulator: stored lists of about 26 MB and 20 MB) |
| Blocking on: the analytics and AdSense scripts fail to load, the page's own script loads, `#ad_banner` is `display: none` | Yes |
| `set_ad_block(false)` reloads the open page unblocked, `set_ad_block(true)` blocks it again | Yes, with timers in a temporary shell patch calling the command; the Settings switch itself was **not** tapped |
| First open with nothing cached | Worked: about 14 s from launch to the fixture's report in a debug build, which includes app start, debug-build conversion, compiling both lists, the page load and the page's own 3 s delay. A device and a release build were not measured |
| A changed list gets a new id; the old JSON file and the old stored list are removed | Yes, with planted stale entries in both places |
| A list WebKit rejects (corrupt JSON): the page still loads, the other list still blocks, the shell shows "Ad blocking is partly off: a filter list could not be loaded." | Yes (banner seen by eye on a screenshot) |
| A bare `if-domain` matches only its exact host; `*domain` matches the host and subdomains | Yes on macOS WebKit with `om.localhost` and `www.om.localhost`. Not re-run on iOS |
| `cargo test` (app and plugin), `clippy -D warnings`, `cargo fmt --check`, `yarn ts:check`, `lint`, `format:check`, `test` | Pass locally |

**Earlier PR's checks:** `cargo test --manifest-path src-tauri/Cargo.toml ad_block` (11 passed, including Brave iOS rule conversion and YouTube fallback conversion); Android `BlockingRulesTest`; `yarn tauri ios build --debug --target aarch64-sim --no-sign --ci`; updater syntax and bundled-data validation.

**Not verified:** real-site ad removal, including YouTube in-stream ads; physical-device behavior; Settings interaction by hand; adblock performance/memory on a device; an updater download cycle. The simulator build proves compilation, not live-site filtering.

**Coverage PR's checks:**

| Check | Result |
|-------|--------|
| All six groups compile with macOS WebKit (`scripts/check-blocklists-webkit.sh`) | Yes: easylist 8.2 MB JSON in 2.5 s, easyprivacy 6.3 MB in 2.5 s, brave-cname 2.0 MB in 0.9 s, mobile 1.7 MB in 0.9 s, ublock 1.2 MB in 0.9 s, brave 1.1 MB in 0.6 s |
| Optional cookie group compiles with macOS WebKit (`scripts/check-blocklists-webkit.sh`) | Yes (`scripts/check-blocklists-webkit.sh`, Apple-silicon Mac, macOS WebKit, 2026-12-15): 26,873 rules, 3,305 KB JSON, 1.8 s WebKit compile, against the cap of 150,000 rules per list; the other six groups compile in 0.8 to 3.1 s (easylist 76,646 rules, easyprivacy 58,990, brave-cname 18,364, mobile 12,353, ublock 8,378, brave 6,904). Rust converted all seven groups in 1.87 s (debug build). The list is the live EasyList Cookie List (its title is `Easylist Cookie List`), fetched by `scripts/update-blocklists.sh` from `secure.fanboy.co.nz/fanboy-cookiemonster.txt` |
| Converted rules block known trackers and spare common libraries | Yes, `ad_block::tests::known_trackers_are_blocked_and_common_libraries_still_load`, which evaluates the shipped JSON (regex, resource type, load type, page domain, `ignore-previous-rules`) with a model of WebKit's matching, **not WebKit itself** |
| Each group carries the Unbreak exceptions | Yes (`every_group_carries_the_breakage_exceptions`) |
| Link cleaner against the bundled Brave data | Yes, 17 vitest cases, including one that exercises the first include pattern of every strip rule, and 15 Rust cases in `link_clean::tests` for the shell's own addresses (`clean_link`) |

**Not verified in this change:** The per-site switch's native reload on iOS, Android and the desktop site view, and the cookie list's effect on live sites, were not exercised on a device (Rust, TypeScript and the WebKit compile check ran; the Kotlin and Swift changes were not built or run here). Live-site breakage from adding the optional cookie filters also needs checking; the per-site override is the escape hatch where it causes one.

**My filters checks:** run on an iOS 27.3 simulator, a macOS 27.2 Tart VM and an Android API 37 emulator (debug builds), with fixture pages that report their own state to a local server. Page A: a banner and an unrelated element, a block rule and a hide rule. Page B: a nested article with a hide scoped to the page's own host, one scoped to another host, a generic hide and an unnamed element. Page C: a cross-origin iframe with a banner of its own. Each platform, with the rules and with none: the block rule stops the script, hide rules hide, the other host's rule does nothing, the unnamed elements and the no-rules runs are untouched, and a hide inside the frame applies. The first page after a change loads unblocked, the next navigation is blocked. `#@#` exceptions and host scoping on Android are tested by running the generated script under Node against a stub page (`hide_script_scopes_by_host_and_honours_exceptions`). Not checked: Windows and Linux (no request blocking), a recipe site with `elementHiding: false` on a device (the rule is a unit test), and bundled-list blocking of a third-party script on Android, which did not block on the emulator and was not compared with an older build.
