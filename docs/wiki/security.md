# Security

> **Status: Implemented in part.** The mobile bridge and secret-store implementations exist, but only selected iOS behavior has simulator verification; Android runtime/security behavior remains unverified. This page states the security invariants as requirements; implementation claims and verification status are called out separately.

## Assets

| Asset | Why it matters |
|-------|----------------|
| LLM API key | Direct financial exposure for the user |
| Site sessions (cookies, storage) | Account takeover on Instagram/Google/etc. |
| Page content in the site view | Private messages, personal feeds |
| Recipes | Integrity: a malicious recipe could hide warnings, mislead, or redirect |
| App-shell IPC | A route from a website into native capabilities |
| Share Worker session (recipe or collector definition, hashed tokens, result) | Held for at most 15 minutes while a GitHub login completes; never a GitHub token, collected readings, history or purchase identifier |
| Share Worker remember token (SHA-256, GitHub login and id) / app-side token | Worker: 90 days or until *Sign out*; app: OS secure store, read only in Rust, never sent to the shell (the shell sees the login name only). Lets a returning user share without a browser sign-in |

## Trust boundaries

```
 [Shell: trusted] <--IPC--> [Core: trusted] <--bridge (narrow)--> [Site view: HOSTILE]
                                  |
                            [Secure store]
```

The site view loads third-party code we do not control, and our injected engine shares its JS realm. Assume the page can read and call anything the engine can.

Local mute words are sensitive profile data. They are applied only to an explicitly selected text-aware recipe rule, remain outside recipe documents and AI requests, and are excluded from profile backup exports. The injected matcher uses them locally without writing them into DOM attributes or emitting them through events or IPC; page text is never reported, logged, shared or sent to a service.

## Invariants

The eight numbered below are this page's own list. [AGENTS.md](../../AGENTS.md#architecture-invariants) has ten architecture invariants; the ones about sites, options and feature testing are product rules and are not repeated here.

1. **Keys never leave Rust.** Not to the shell, not to a site view, not to logs. Network destinations include the sites the user opens, user-configured LLM endpoints, selected downloads and sharing services, plus the hosts an enabled collector declares (cookie-free HTTPS `GET`s from Rust, public addresses only) and each user-configured Pro sink endpoint/database host. Sink sends are HTTPS/TLS only, occur only for enabled sinks, and carry selected new collector change rows; credentials remain in the OS secure store and never enter SQLite, JSON, exports or errors.
2. **Site views have no general IPC.** No capability grants a site-view webview access to Tauri core, plugins, filesystem, shell, http, or store commands. The shell itself is not granted the plugin's `open`; pages are opened by Rust (`open_session`, reached through the app's `open_site` and `adopt_boot_session`, and by Core itself at launch), which attaches the recipe script and rule lists.
3. **The bridge is write-only and low-privilege.** The only thing a site view can invoke is "deliver this message to Core", where Core treats it as untrusted data and the message set cannot trigger actions (it can't open files, read keys, or call the LLM).
4. **AI output and bundled recipes are untrusted** and validated before use ([Recipe Format](./recipe-format.md#validation-rust-before-anything-reaches-a-webview)).
5. **Scripts are tiered by who wrote them.** The assistant may write any script for the user's own recipe, but the user sees the code and the powers it uses first and nothing runs before they accept. A script that comes from outside (an imported or shared recipe) runs only if it passes the [Script Policy](./script-policy.md), which Rust enforces on every `imported` recipe before it is saved or compiled; the share Worker checks it again before a pull request is opened. The exemption is the bundled library, `recipes/official/` and `recipes/community/`: every file there is reviewed line by line in a pull request, ships inside the app and is never downloaded, so its scripts get only the size and shape checks and may click, navigate within the site and watch the page. The review, not the scanner, is what stops one from sending data out. Only the official directory may also carry the crowd rules, because those leave the device.
6. **Profile isolation.** Each profile has its own cookie/storage store, named by the profile's id; the user may have several ([Profiles](./profiles.md)). The shell webview has none of their data. Deleting a profile erases its store through a Rust-only plugin method (`remove_profile`, no command or permission), and its vault and assistant keys from the OS secure store. *Forget* is a shell-only command; it closes sessions and deletes site data in the active profile's store. iOS preserves keep-listed sites. Android's `CookieManager` cannot enumerate cookies or preserve their `HttpOnly`, `Secure`, path and expiry attributes, so the keep-list is disabled there and Forget wipes the whole profile rather than risk restoring downgraded cookies. The optional clear-on-exit choice runs this cleanup on next launch before opening the start page.
7. **No telemetry; one small server.** The only server of ours is the share Worker ([Recipe Library and Sharing](./recipe-library.md)). It is reached only when the user taps *Share on GitHub*, only from Rust, and it is treated as untrusted by the app: the app sends one recipe or collector definition the user chose and gets back a session id, a poll token and a pull-request address it validates strictly. Collector shares contain no collected readings, history, profile data or credentials. The Worker uses the user's GitHub login only to say who submitted the pull request and creates it with its own GitHub App token, so it never holds a user write token. Recipes and collectors are never downloaded at runtime; they ship inside the app. No purchase identifier, device token or AI key ever reaches it.
8. **Redact before send; preview by default.** Page data is redacted in Rust before any assistant request is built, and the user can preview what would be sent before anything leaves the device ([AI Assistant](./ai-assistant.md#redaction)).

**System shortcut safety.** The phone's Siri, Shortcuts, Spotlight and launcher entries get only the ids and short names of the normal favorites and the focus modes (`shortcuts_publish`, main webview only; never the incognito set, addresses, icons or folders). The one link, `openmedia://favorite/<id>`, only opens a saved favorite. A focus mode never travels in a link: an iOS intent writes a short-lived note (`pending-shortcut.json`) into the App Group container, which no other app can write, and the shell takes it once (`shortcuts_take_pending`; a note older than a minute is dropped unread). The shell applies a mode through the same per-option write as the settings screen, so the usage lock refuses whatever it would refuse there. Android offers no focus-mode shortcut, because an exported launcher intent can be sent by any app. Site views cannot call either command.

**Widget route safety.** Native widgets may launch the registered `openmedia://widget/` scheme with bounded collector, page, item, or local-widget IDs. The shell parses only that route grammar and resolves collector and item identifiers through the active profile before opening app-owned screens; malformed or unavailable routes fall back to the widget picker. Site views cannot invoke widget commands or choose a destination.

## Printing and PDF output

The shell-only `print_page` app command asks the site-view plugin to open the platform print UI for
the page in front. A page cannot invoke the command or reach the native printer APIs. iOS uses
`WKWebView.viewPrintFormatter()` in `UIPrintInteractionController`; Android uses the WebView print
document adapter and system `PrintManager`; desktop calls `window.print()` from Rust. The system
preview covers the full document, and the reader chooses whether to print or save a PDF. OpenMedia
does not upload or persist print output; any printer or destination is selected in the OS UI.

## The bridge

**Decided for mobile: option B.** On macOS no page script uses a bridge yet, so none exists; a desktop bridge (A or a native channel) stays open. The macOS site view relies on the ACL, not on a missing IPC object: see below. Candidates considered:

| Option | How | Concerns |
|--------|-----|----------|
| **A. Tauri remote-capability IPC** | A capability with `remote.urls` allowing a *single* custom command (`bridge_post`) to site-view webviews | Tauri does not inject IPC into remote URLs by default; this deliberately opens a narrow door. Any script on the page can call `bridge_post`. Mitigate: per-load nonce, per-webview-label capability, message schema validation, rate limiting, command can only enqueue data. Must verify behavior on mobile. |
| **B. Native message channel (mobile plugin)** | `WKScriptMessageHandler` (iOS) and `addWebMessageListener` with origin rules / `addJavascriptInterface` (Android), owned by our plugin | Strongest control; no Tauri IPC on the page at all. Android `addJavascriptInterface` exposes to all frames unless using `addWebMessageListener` with origin allowlist. |
| **C. Custom URI scheme / navigation interception** | Engine navigates or fetches a private scheme that Core intercepts | Page CSP (`connect-src`, `navigate-to`) can block it. Fragile. |

Direction: **B on mobile**, implemented in `tauri-plugin-siteview`. A native message handler (`WKScriptMessageHandler` on iOS, `addWebMessageListener` on Android) hands each message to a Rust-created `Channel`; Rust parses it with a 64 KiB cap and forwards it as the `siteview:bridge` event. The site webview is a separate native webview with no Tauri IPC. It also has a second, native-only handler, `openmediaPaint`, that a document-start script calls after the page's first frames; it carries no data and only makes the view visible, so a page that fakes it harms nothing. A third, `openmediaPlay` (iOS), carries no data either: the page asks for the video in view to be played, and the plugin runs a fixed script for the page in front that calls the feed player's own play function. It can do only what a tap on that page could, and a page that fakes it can start its own video, which it could do after any tap. The no-IPC behavior is verified on the iOS simulator; Android behavior has not been verified on a device or emulator. For desktop, A is only acceptable if it can be scoped to one command with a nonce; otherwise desktop adopts a native channel too. Either way, invariant 3 holds.

A fourth, `openmediaVolume` (Android only: a web message listener with a reply port), lets the page's own volume control in the panel read and set the device's media volume, because a site's player resets the volume of its own video there. Its whole vocabulary is `get` and `set:<0 to 1>` as text; the plugin clamps the number, touches nothing but the media volume (`AudioManager` `STREAM_MUSIC`) and answers with the volume. It is open to every frame of a site, so a hostile page can move the phone's volume, as the page's own `video.volume` or the hardware keys could; it can read nothing but that number. Desktop has no such handler and uses the video's own volume; iOS has none either, where the volume of a video is read-only, so the panel there has the mute button only.

Tauri has reportedly had an advisory where remote-origin iframes could reach IPC without being explicitly allowed (GHSA-57fm-592m-34r7) **[not verified; look it up before relying on this]**. Keep IPC scoping a regression-test target. `src-tauri/plugins/tauri-plugin-siteview/android/src/androidTest/.../SiteViewIpcIsolationTest.kt` loads a synthetic remote-origin page in an Android `WebView` with the production `SiteViewBridge`, verifies an allowed JSON bridge message reaches the native callback, and attempts `get_state`, `plugin:siteview|reload` and `plugin:event|listen` through `window.__TAURI_INTERNALS__.invoke`; none resolves because native site views do not receive Tauri's IPC object. Run it with `cd src-tauri/gen/android && ./gradlew :tauri-plugin-siteview:connectedDebugAndroidTest`; it requires a connected emulator/device and is not part of CI. The iOS simulator proof above remains manual, and the macOS child-webview ACL check below is separate. This Android test has not been run on a device here.


**macOS.** Tauri injects `window.__TAURI_INTERNALS__` into every webview, including the child webviews that show sites, so a page can see the IPC object. What stops it is the ACL: a site is a remote origin and the only capability (`src-tauri/capabilities/default.json`) lists the `main` webview, not the window, so a child webview is in no capability at all. On a debug build, page-side `invoke` of `get_state`, `plugin:siteview|reload` and `plugin:event|listen` was refused ("not allowed on window main, webview site-…"), and a raw `ipc://` request failed for lack of the invoke key. That was run by hand with a fixture page and is not an automated test. The Rust-only plugin methods (`set_blocked`, `evaluate`, `authenticate`) have no command and no permission on any platform.
## Native site dialogs and permissions

The iOS and Android site-view plugins answer JavaScript `alert`, `confirm` and `prompt` in native
UI titled with the page host. A page cannot reach these handlers through IPC. Camera, microphone
and location requests are shown as native prompts with their requesting host; choices are stored
as registrable-domain grants in that profile's `library.json`, default to denied until chosen. iOS
applies choices through `WKUIDelegate`; Android also requires the matching runtime permission and
grants only the supported resources covered by the user's approval, denying unsupported resources.
The shell receives only the native plugin's existing event channel to persist the user's choice;
no new command, bridge message, capability or page-reachable event is added. iOS usage descriptions
live in `src-tauri/gen/apple/project.yml` and its generated `Info.plist`; Android declarations live
in the site-view plugin manifest.

## Key storage

- **iOS:** an in-repo `SecretStore` trait (`src-tauri/src/secrets.rs`) with a `KeychainStore` on the `keyring` crate (v3, `apple-native`) and an in-memory store for tests. Items use service `surf.openmedia` and account `ai-provider:<provider id>`.
- **Android:** the same Rust trait calls the siteview plugin's `AndroidSecretStore`; Kotlin uses Android Keystore-backed AES-GCM and stores ciphertext in app preferences. The code exists; runtime and backup behavior have not been device-verified.
- **How a key moves:** the shell sends it once to the `ai_set_key` command, which validates it and writes it straight to the store. No command returns it; the shell only learns `hasKey`. Provider settings (name, kind, base URL, model) are in `library.json`, which never contains a key (tested). Deleting a provider deletes its key.
- **Where it is read:** Rust reads the key for provider connection tests and AI requests; it is not sent back to the shell. Requests disable redirects, build no URL containing the key, and map failures to fixed messages that never include a header or body. Base URLs must be HTTPS, or HTTP to this device for local models, with no credentials, query or fragment.
- **Known gap:** the shell never receives a masked tail of the key. Showing a tail would mean reading the key for display, so the UI shows "Key saved" only. The request holds a zeroizing key in Rust for the duration of a call.
- **Desktop (macOS, Windows, Linux):** `keyring` backs `SecretStore` with the native Keychain, Credential Manager, or Secret Service; Linux has no file fallback when the service is unavailable.
- Collector sink tokens and database passwords use the same Rust-only `SecretStore` as provider keys; the sink database stores only a random secret reference. The shell receives sink host/configuration for disclosure but never receives the saved credential.
**Collector export:** Export text is returned only to the trusted shell after a Pro check. Sensitive fields are excluded by default; CSV text values beginning with `=`, `+`, `-` or `@` are prefixed with an apostrophe.
- Optional biometric gate to *reveal/replace* the key (not required for use). Not built.
**Profile export:** `src-tauri/src/backup.rs` builds a local-only archive from the selected library, recipe and collector-definition stores. It never receives a `SecretStore`, vault or usage-store handle. Rust rejects private and device-wide schema keys; names chosen by the user inside per-site maps and collector fields are not scanned, only their values are. Profile backup omits site storage and collector readings/sinks; the commands are shell-only under the `main` capability.

## Recipes as an attack surface

**Scripts.** A `script` rule runs in the page's own JavaScript realm, like any userscript: it can do whatever the page can, including read what the page can read. Two things follow. For the user's own recipes the user is the authority, and the proposal shows the code and the powers it uses (network, storage, navigation, dynamic code, automation) in plain words before anything runs. For anything that comes from outside the bundled library (a shared or imported recipe), safety rests on the [Script Policy](./script-policy.md): a default-deny static subset in which no script can send data anywhere, so there is nothing to steal even from a logged-in session. Bundled recipes, official and community, are exempt from the policy: a maintainer reads every script in the pull request that adds it, so for them the review is the only control. The policy is a source-text check, not a sandbox: it does not stop a script from wasting CPU or from misleading the user, which human review of the pull request is for ([Recipe Library and Sharing](./recipe-library.md#threat-model)). The scanner exists twice (Rust on the device, TypeScript in the Worker) and both run `shared/script-policy/vectors.json`.

Even with scripts held to the policy, a recipe can mislead (hide a security warning, hide a "this is not the real site" banner, redirect within origin). Mitigations: schema validation; no cross-origin redirect; broad `match` patterns refused for AI/imported recipes; imported recipes get a rule-by-rule review; recipes apply only to URLs they `match`, and the address/origin indicator is in shell UI the site cannot touch.

Shared recipes are untrusted until validated on the device. **Bundled recipes** (official and community) are compiled into the app from `recipes/official` and `recipes/community` and parsed as `imported`. Scripts in a bundled recipe are exempt from the [Script Policy](./script-policy.md) and get only the size and shape checks, in both directories; the exemption follows the directory (the loader parses community files as `Source::Community` and official files as `Source::Official`), never a claim inside the file. A saved copy of a community recipe keeps the exemption only while the whole recipe (match patterns, options, rules) is exactly the bundled one, so an edited or replaced file falls back to the policy; a saved copy of an official recipe is recognised by its `market.official.` id. They are shown rule by rule before they are added and reach the app only through a reviewed pull request and a release; see [Recipe Library and Sharing](./recipe-library.md#threat-model).

**Commands and the network.** The app commands (`library_*`, `share_*`, `ai_hub_*`) are shell-only: a site view is a remote origin and the capability names only the `main` webview, as for every other app command. The hub builder accepts only the user's request and proposal id; Rust calls the configured provider and reads only the bundled recipes through bounded, read-only tools. No shell command accepts a provider key, a URL, a token or a GitHub address: the share address is a compile-time constant (`OPENMEDIA_SHARE_URL`), the poll token stays in Rust memory, and the pull-request address the Worker returns is accepted only in the `https://github.com/<owner>/<repo>/pull/<n>` shape and opened only from Rust.

**Updates.** `app_info`, `app_update_check` and `app_update_install` are shell-only app commands like the rest; none takes a URL or a key. The desktop updater installs only a build signed by the Minisign key compiled into the app, so that key is as sensitive as the store signing keys, and the plugin's own JS commands have no capability. It fetches from GitHub releases over HTTPS and sends nothing about the user ([Updates](./updates.md)).

### Crowd rules

`sponsorBlock` and `dislikeCount` ([Recipe Format](./recipe-format.md#the-sponsorblock-and-dislikecount-rules)) ask a public service about the video on the page, so they widen invariant 1: **two more network destinations exist, `sponsor.ajay.app` and `returnyoutubedislikeapi.com`, reached only while one of these rules applies (an option the user switched on, off by default) on a page whose address holds a video id.** Why that is acceptable:

- **Only maintainers' recipes.** Rust refuses them in any `imported` recipe that is not one of `recipes/official/` (reviewed in a pull request), as with `videoMenu`. The assistant cannot write them. The script policy is unchanged: no script can call `fetch`.
- **Fixed hosts, fixed requests.** The hosts are constants in `crowd_data.js`. A request is a GET with `credentials: 'omit'`, `referrerPolicy: 'no-referrer'` and no custom headers, so no cookie, token, profile or site identifier is sent. `sponsorBlock` sends a four-digit prefix of the id's hash; `dislikeCount` sends the id (that service has no hashed form). Both services see the device's IP address, as any site does. They are the user's choice, named in the option text.
- **Invariant 3 (hostile site).** The request is made from the page's own JavaScript realm (it needs no bridge, no command and no capability), so the site can see it and can read the answers, which are public data about a public video. It receives nothing about the user. A page that blocks the request (a `connect-src` policy) simply gets no segments and no count.
- **Invariant 7 (customize, never automate).** The rule changes what the reader sees (a count; a jump past a segment they opted to skip). It does not click, submit or change a request of the site, and a segment is skipped once so the reader can seek back.
- **Off switch.** The option is off by default; switching it off clears the runtime's rules and removes the count in the live page.

### Prune rules

A `prune` rule ([Recipe Format](./recipe-format.md#the-prune-rule)) may be in any recipe, including bundled and shared ones, though a `script` that wraps `fetch` may not ([Script Policy](./script-policy.md)). Why that is consistent with the invariants:

- **Invariant 7 (customize, never automate).** The rule changes only what the page reads from responses to requests the page itself makes: the same effect a `hide` rule has on what the user sees, applied earlier. It starts no request, does not change a request (URL, method, headers, body, credentials), does not read a request body, clicks nothing and navigates nowhere. The page's own code decides what to ask for; it merely gets fewer items back.
- **Invariants 1 and 3 (no egress, hostile site).** The runtime has no way to send data: it holds no network call of its own (it calls only the page's original `fetch`, with the page's own arguments, which the page would have made anyway), no bridge handle, and no storage access. The rule is data in a closed grammar (paths on the page's own origin, keys, `[*]`, `[n]`, one `key == scalar` condition), validated in Rust (`recipes/prune.rs`) and in the Worker, with caps (8 rules, 8 urls and 8 removals each, 120-character paths, no control or direction-override characters). The site's code can see that `fetch` is wrapped, as with any content blocker; that tells it nothing it could not learn from its own responses.
- **Same origin only.** `urls` are paths, so a host cannot be written; the runtime also compares the origin of the request and of the final response with the page's. A cross-origin response is never read or changed.
- **Fail open.** Any parse failure, shape mismatch, size over 2 MiB or unexpected exception returns the original response; five unexpected exceptions switch the runtime off.
- **What it can still do wrong.** A recipe can remove items the user needs (an unread message, a security notice), as a `hide` rule can; rule-by-rule review shows the paths and conditions before a shared recipe is saved, and a rule belongs to an option the user can switch off.



### Collectors

Collectors ([Collectors](./collectors.md)) are data, not code: a closed JSON grammar parsed and validated in Rust, with no script, no HTML and no CSS. They add no command, event or capability a site view can reach; every `collector_*`, `dashboard_*`, `item_*` and `widgets_*` command is shell-only.

- **Network.** A run is a cookie-free, referrer-free HTTPS `GET` from Rust to a host the collector declared (at most four, shown to the user before it is switched on). Every request URL is checked against the declared hosts, including discovered links and pagination; a redirect may only add or drop `www.`; names that resolve to loopback, private, link-local or other non-public addresses are refused (so a public-looking host cannot probe the user's network); responses are capped at 4 MiB and must be text or JSON. A run has a request budget, a floor of 250 ms between requests, one crawl at a time, and the interval floors in the schema. No collected value is ever put into a request: a URL is a literal, a link the page offered on a declared host, or a page counter.
- **Blocks and retries.** A site's protection may turn a read away (a browser check, a refusal, a rate limit). Rust recognises those answers from what the protection says about itself, names it in the run's error (never echoing the answer's body or headers), retries only what a retry can fix, and ends a crawl that keeps being turned away; it does not solve checks, change its identity to look like a browser, use a proxy or fall back to a rendered read on its own (that read carries the profile's cookies). The user agent is `Mozilla/5.0 (compatible; OpenMedia/<version>; +<project URL>)`. See [Collectors: blocked sites](./collectors.md#blocked-sites-retries-and-stuck-runs).
- **Background runs.** A refresh the OS starts without a window runs the same collectors through `BackgroundRuntime`: the same `fetch::get` (hosts, headers, size limits, delays and budgets), no new destination, no identifier. It reads no sink credential and calls no sink (invariant 2: only the foreground shell reads secrets, and the OS may not release Keychain/Keystore items on a locked device); queued rows leave on the next foreground run. It opens only the active profile's `collectors.db` (invariant 8) and never creates a library on a device that never ran the app.
- **Rendered pages.** A `render` step loads the page in a hidden view of the active profile (cookies included, so it can read pages the user is logged in to) through the Rust-only `open_background`, `evaluate_in` and `close_background` methods. The view has no recipe or ad-block injection, no bridge handler and no popup handling; it loads only https, opens no windows and is destroyed after the read. The rendered document goes to Rust, which parses it with the same selectors as a plain page; nothing returns to the page.
- **Dashboards are native.** The shell draws typed results (numbers, series, rows) itself. Text that came from a site is rendered as text; image and link values are shown only when they are `http(s)` addresses. There is no iframe, no `srcdoc` and nothing a site-supplied string could execute.
- **Widgets.** The home-screen widgets draw a snapshot file the app writes (the app group on iOS, app-private files on Android). It contains the formatted values the widget shows, never fields marked `sensitive`; it is readable only by the app and its widget extension. Anyone who can see the home or lock screen can see what a widget shows, which is why the user picks which collector a widget displays. There is no widget code that reaches the network.
- **Widget buttons (#622).** The iOS widget extension and the Android provider write only `widgets-state.json` and the local entries of the snapshot, for local counters and checklists, through a closed operation set (increment, decrement, toggle, reset) validated against the snapshot entry (the id must be one of the widget's). They hold no key, make no request and cannot reach a collector; collector widgets are not interactive.
- **State boundary (#619).** `collectors-widget.json` is a replaceable Rust-written snapshot; `widgets-state.json` is separate native-owned action state in the iOS App Group or Android app-private storage. Shell-only siteview plugin operations read or apply state; no site view can call them. The state contains no collector values, sensitive fields, secrets or network destinations, and is excluded from exports.
- **The assistant** can fetch public pages for the user's collector request. Those fetches are the same cookie-free `GET`, listed as steps in the chat, and excerpts of them go to the user's chosen provider; a test run returns record samples to the provider except for `sensitive` fields and `render` steps, whose values are masked to a character-class shape. Pages and tab snapshots are untrusted data in the prompt, and the assistant's output is validated like any collector from outside before anything runs or is saved. The user sees the dashboard preview over real test data and accepts or discards it.
- **The data chat.** On a dashboard the user can ask questions about the collected data ([AI Assistant: questions about collected data](./ai-assistant.md#questions-about-collected-data)). The model reaches the database only through ten fixed read-only skills that validate their arguments in Rust; none writes, fetches or changes anything. What is sent to the user's own provider is the question and the rows, counts and statistics the skills returned for it, capped in size; fields marked `sensitive` are excluded at every skill (they cannot be returned, filtered on, grouped by or aggregated), a collector with a `render` step read its pages with the profile's signed-in session, so Rust refuses to answer about it until the request carries the user's confirmation (`DataRequest.sessionDataOk`, set by the shell only after a card says the data may be private; the authoring assistant masks the same values instead), results are untrusted data in the prompt, and the commands are Pro-gated and shell-only (no capability gives a site view `collector_data_*`).
- **Sharing.** Only the collector definition is sent (readings, history, profile data and sink credentials are not part of it); see [Recipe Library and Sharing](./recipe-library.md).

## Ad blocking

Blocking combines WebKit content rule lists (network/CSS rules) with URL-matched filter-list
scriptlets at document start where the native webview supports them ([Ad Blocking](./ad-blocking.md)).
It adds no path from a site to native code:

- Native content rules run outside the page's JS realm; a page cannot read, list or remove them.
- Scriptlets intentionally run in the page's JS realm and are visible to page code. They are derived
  from bundled filter data, restricted to the main frame and guarded by the starting origin. They
  are not a sandbox or a guarantee against a hostile site overriding them.
- The link cleaner (`openmedia-link-cleaner.js`) runs the same way, in the main frame on every
  page. It only rewrites the `href` of a link the user is following, using bundled data, and has
  no way to navigate, click, request or reach native code. A hostile page can read the cleaned
  link, which it could read anyway.
- The site view gets no new message, event or capability. The plugin commands that swap content
  rules (`set_content_rule_lists`) and recipe scripts (`set_document_start_script`) are registered
  but absent from `siteview:default`; only Rust calls them. The shell never supplies adblock script
  text. Filter-list data and scriptlet resources are bundled and never downloaded at runtime.
- A blocking failure is reported through the existing site-view error path; browsing remains
  available.

## Dark mode for pages

The dark mode engine ([Dark Mode for Pages](./dark-mode.md)) is a page script like the accessibility one: it adds no command, event or capability a site view can reach, and the page can read and call whatever the engine can, as with any injected script. Its only requests are (a) a second fetch of a cross-origin stylesheet the page itself loaded, by the same address, with the page's own origin and no credentials added, so the engine can read rules the CSSOM hides, and (b) image loads of addresses the page already uses, to read their pixels for the image analysis. Nothing is sent anywhere the page was not already going, and a refused request leaves that sheet or image as the page made it. The settings (`darkMode`, `darkSites`) are plain data validated in Rust; the `dark` recipe rule carries enums and validated selectors only, so it is allowed in shared and bundled recipes.

## Page evaluation by the app

The plugin's `evaluate` and `sample_color` are Rust-only: no Tauri command, no permission, so no webview can call them. `evaluate` normally runs in an isolated JavaScript world on iOS (`WKContentWorld.defaultClient`) that the page cannot reach. The technology detector asks for the page's own world (`EvaluateRequest.page_world`) because it has to see what the page's scripts define. A page can then tamper with what that fixed, read-only script reads and returns, but the answer is only matched against Rust's own table of names, so the worst a page can do is make a name from that table appear. Nothing else uses the page world. `sample_color` reads one pixel of what the view draws and returns a validated `#rrggbb`. Commands that evaluate or sample are `async`: the iOS plugin answers from the main thread, so a synchronous command would deadlock the app.

The shell-only `reader_extract` command runs a fixed, read-only script through that Rust-only
evaluation path when Page Tools is open. It returns bounded page data on an explicit app-shell
request; it adds no page-reachable command, event or capability. The shell rebuilds the returned
markup from an allowlist of inert text tags, dropping all attributes (including event handlers and
URLs) and executable or embedded elements before rendering it in its own view.

The shell-only `offline_pages_list`, `offline_page_save`, `offline_page_remove` and
`offline_page_for_url` commands read and write a bounded article archive beneath the active
profile's app-data directory. They accept only the article already returned by `reader_extract`;
they make no network request and grant no site-view command, event or capability. In Incognito the
commands are unavailable, so its pages cannot read or alter the normal profile's archive. Profile
Forget and deletion remove only that profile's archive.
## URLs opened from other apps

Desktop and Android OS URL handlers accept external `http` and `https` addresses only. The shell
validates each delivered value as an absolute HTTP(S) URL no longer than 8,192 characters and
without embedded credentials, then opens it through the same user-facing navigation action used
for an address. This does not add an IPC command, event or capability to site webviews; their security
boundary is unchanged. iOS does not register these generic schemes (see [Platform Support](./platform-support.md#opening-links-from-other-apps)).
The element picker (`picker_start`, `picker_read`, `picker_widen`, `picker_narrow`, `picker_preview`, `picker_accept`, `picker_undo`, `picker_cancel`; shell-only app commands, none reachable from a site view) uses the same path, and only after the reader taps *Pick an element*. Its script draws a layer that keeps taps from the page it covers and keeps the chosen selector and a short text excerpt in the closure of that one run; nothing is sent to the page's origin, to a server or to a provider, and the page gets no new command, event or capability. What the page reports back is hostile: Rust bounds it, validates the selector with the recipe validator, refuses selectors that target the page root, a bare tag or a comma list, counts the matches itself, and saves only a selector it vetted itself and that the reader was shown. The saved rule is a `hide` in the reader's own recipe, a switch the reader can turn off, and undoable. A page that forges the slot can at most offer a different candidate, which the reader sees in the preview before anything is saved.

## Downloads

The download manager ([Downloads](./downloads.md)) adds app commands for the shell (`downloads_*`) and no command, event or capability a site view can reach. It widens invariant 1 once: **a download requests the address of a file the user chose to save**, from the host that serves it, which the page in front named. Why that is acceptable and bounded:

- **Only on the user's tap, only from Rust.** A selection in *This page* or an address typed in *Add* starts it; a page cannot start or see one. The request is a plain `GET` with no cookies, no credentials and no body, `http` and `https` only (everything else is refused before anything starts), and a `Referer` of the originating page's origin.
- **The page is read, not driven.** `downloads_sniff` evaluates a fixed read-only script through the Rust-only `evaluate` (isolated world); the reply is validated in `downloads/sniff.rs` (schemes, length, kind set, entry cap, control characters removed). A page can at worst fill the picker with entries the user does not pick.
- **Names and folders cannot escape.** File names from the server, the address, the link text or the page title are cleaned to single path components; a rule's folder is cleaned on save and again on use; the result is always under the download folder (`downloads/naming.rs`, tested with hostile input).
- **Thumbnails.** *This page* shows a small picture for each listed image. The shell's CSP allows no remote images, so `downloads_thumbnail` fetches it in Rust (cookie-free `GET`, 15 s, only `png/jpeg/gif/webp/avif/bmp/svg` content types, at most 2 MiB, `http(s)` only) and returns a data address. Rows load as they scroll into view, four at a time. These are requests to hosts the page already loads from, made when the user opens the tab.
- **Incognito.** Private downloads are never written to disk and are purged when incognito ends.
- **Not covered.** A hostile server can serve any content under any file type; opening a file hands it to the system's app for that type, as a browser would. The app does not scan files.

## Sessions and the popup browser

Each opened site is a session (a separate native web view) scoped to its current registrable domain, determined by the Public Suffix List (`bob.github.io` and `alice.github.io` are different sites). A user-activated top-level HTTP(S) link stays in that embedded view; the session follows redirects and adopts the destination domain once the load settles. Back/forward history also remains in the embedded view. Automatic cross-domain navigation is cancelled in the session's view and opened in an in-app window that shares the session's profile (a sign-in redirect needs the cookies it sets); a system popup browser is only the fallback. This adds no path from a site to native code:

- The popup is a separate process. It shares no cookies, storage, recipe script or bridge with the profile's views. Only `http` and `https` addresses open (`DomainScope.verdict`); one popup at a time.
- A window the page opens with `window.open` is **not** that popup: it is a sign-in window, and it opens inside the app. Google and Apple sign-in run in one, and a system browser shares no cookies with the profile, so a sign-in that ran there could never hand its token back to the page that opened it. The sign-in window is a native web view above the page, in the session's own profile, and it keeps the opener's link: `window.opener` on iOS and macOS, and on Android a bridge that carries the message to the opening page, because Android's WebView gives a window no opener. It is the one place where a third-party page runs inside the app with the profile's storage, and it is held to the same rules as any other page view:
  - No Tauri IPC. It reaches the app only through the write-only bridge, and on Android only through the `openmediaOpener` channel, which carries a message to the page that opened the window and nothing else.
  - It shares the profile's data store, so the cookies the sign-in sets are the profile's cookies. Storage stays per origin, as in any browser: the window cannot read another origin's cookies.
  - Only `http`, `https` and `about:` load in it. It follows its own redirects, because the identity provider and the site it returns to are different domains.
  - It closes when the page closes it, when Back is pressed, when its session closes and when another session is shown.
- The shell's `siteview:default` set gains `activate` and `close` (both take a UUID session id, validated in Rust). `open` stays ungranted; `open_site` and `adopt_boot_session` are the only shell-reachable ways to create a session, and both end in the same validated `open_session` (session id is a UUID, address is `http(s)`). At launch Core opens the start page itself (`boot.rs`), before the shell exists; `adopt_boot_session` only takes over that one session, by the id Core generated.
- The plugin sends the shell two new events: `siteview:closed` (a session id the native side dropped) and `siteview:memory` (the OS asked for memory). `siteview:state` now carries the session id, its domain and whether the page has painted (`painted`, set by native code when the page's own first-paint report arrives; a page that fakes it only makes itself visible). They flow native to shell only; a page cannot raise or read them.
- The shell-only `stop` site-view command cancels navigation on the session in front; it has no permission on a site view, receives no page-controlled arguments and cannot open a URL. Navigation failures carry a constrained reason enum to the shell, never raw platform messages.
- A hostile page cannot silently navigate a settled session to an arbitrary new off-domain URL; an explicit user-activated link can, and browser history can revisit an earlier domain. The redirect chain may change the session's scope until the load settles. This is not a sandbox; subframes are not restricted.

- When the profile's **Ask before using HTTP** setting is on, a top-level HTTP navigation is cancelled by the native site view and reported to the shell; the shell asks before continuing it. This shell-only request is not callable or forgeable by a site page. *Allow once* resumes only that URL; *remember* stores a lowercased host and approval time in that profile's `library.json` for 14 days. Incognito never reads or writes remembered approvals. IP literals, single-label names, `localhost` and its subdomains are excluded because they cannot use a publicly trusted certificate.
- Certificate authentication uses WebKit's default handling on iOS and `SslErrorHandler.cancel()` on Android; there is no proceed/bypass path. A failed main-frame TLS load reaches the shell as the typed `secureConnectionFailed` reason, which the failure page displays.
- WebViews must permit HTTP for an explicitly opened HTTP page to work in release builds: iOS sets `NSAllowsArbitraryLoadsInWebContent`, Android sets `usesCleartextTraffic`. These platform controls cannot be host-scoped for arbitrary user-entered sites. This enables HTTP only inside the user's site webviews; the shell's network policy is unchanged. The warning is opt-in and does not prevent sites from redirecting a page to HTTP when the setting is off.

History (the addresses the user typed) is stored in `library.json` on the device, like favorites, and holds no page content. So are the bookmarks (addresses, page titles and the names of their folders); `set_bookmark`, `remove_bookmark`, `move_bookmark` and the three bookmark folder commands are shell-only, `set_bookmark` takes only an `http(s)` address and saves nothing while incognito. "Clear history" removes it and the remembered last page.

Custom search-engine URL templates are saved in the active profile's `library.json` and accepted
only when Rust validates an HTTPS address containing exactly one `%s` marker. Typing `!nickname
query` in the command bar uses that template with an encoded query. Search suggestions are not
requested from custom engines: the app uses its own local typed-address history only, so adding an
engine does not add a new network destination.

Usage stats (seconds per site and first path segment, per local day, 30 days) and daily policies are stored locally in `usage.json`. Shell-only app commands `record_usage`, `get_usage`, `clear_usage`, `get_usage_limits`, `set_usage_limit` and `set_usage_section_limit` validate dates, hosts, sections, seconds and policy bounds (1–86400 seconds, warning below limit, at most 200 policies per host and 60 parts per host). A policy may be set for a whole site or for one part of it (a first path segment), and both are stored under the host they belong to. Optional path-section pauses (`set_usage_path_section`, `remove_usage_path_section`, `record_usage_path`, `get_usage_path_seconds`) use the recipe route glob grammar, validate the same-site exit, and store seconds by local day, host and glob. A shell cover applies only on a matching path; it does not suspend the page, and a safe exit stays same-origin. Clearing stats clears usage seconds but preserves policy settings. No full address, query, title or page content is stored or sent. The same file holds per-site downtime schedules (`set_usage_schedule`), pause-screen delays (`set_usage_pause`, `set_usage_pause_enabled`) and optional open budgets, session lengths and minimum gaps (`set_usage_open_policy`, `begin_usage_open`, `get_usage_opens`; validated hosts and days, at most 1000 opens a day, 1-86400 seconds, counts kept 30 days, only host names and counts stored) and the settings lock (`get_usage_lock`, `enable_usage_lock`, `request_usage_unlock`, `cancel_usage_unlock`, `lift_usage_lock`, `protect_usage_option`, `unprotect_usage_option`). All of them are shell-only app commands: none is in a capability, none is reachable from a site view, and all need Pro. The settings lock is enforced in Rust, not by the shell: `Usage` refuses any change that relaxes a limit, schedule, pause or protected recipe option while the lock is on (`set_site_option` and accepting an assistant change run the check before they save), and the 24 hour cooling-off start is a Unix timestamp in `usage.json` read from Rust's clock. The request and cancel commands raise the same Rust-only `authenticate` prompt as incognito and return nothing when it is declined. Schedules carry only weekdays and minutes of the local day; Rust never sees a time zone, the shell passes the local date and reads its own clock. The lock is a commitment device for the device owner, not a boundary against them: reinstalling or clearing app data removes it. Legacy files without these fields load with schedules, pauses and lock empty (pause screens default on; a site has none until a delay is set). `schedules`, `pauses`, `pauseEnabled` and `lock` do not change the recipe format.

Assistant chats (the user's own requests, the steps of each request and its outcome) are stored
locally in `chats.json`. The shell-only app commands `chat_list`, `chat_save`, `chat_delete` and
`chat_clear` validate the site (a registrable domain), the recipe id and the turn shapes, and cut
every string to a fixed length; unknown fields are refused. A chat never holds the page snapshot,
the exact payload or the provider's answer. Nothing in it leaves the device, and nothing is
written while incognito is on.

Semantic recipe targets use the page's own DOM only to decide whether a candidate matches. The
`target_runtime.js` observer is bounded and reversible, and sends no page text through the bridge,
logs, saved recipes or assistant prompts. A hostile page can observe its own DOM changes, as with
other content-blocking effects.

The shell requests `set_usage_blocked` for a validated session UUID. It calls a Rust-only plugin method with no Tauri command, permission or capability of its own. iOS adds a native blur shield, stops loads, suspends media playback and refuses navigation/interaction; a website cannot remove the shield or lift its own block. Other sessions remain usable. Limits are user-editable self-management controls, not tamper-proof parental controls, and they do not suspend arbitrary page JavaScript.

`set_site_background_media` (shell-only app command) saves which sites may keep playing media while hidden and passes the list to a second Rust-only plugin method, `set_background_media`, again with no Tauri command, permission or capability. The native side pauses and resumes the media of its own sessions with a fixed script; no page can call either, and the page learns nothing from the list. The list is kept in `library.json` as registrable domains only. Incognito favorites do not offer the setting, so an incognito site is never written there.

`set_site_picture_in_picture` (shell-only app command) saves which sites may use picture-in-picture and passes the list to a Rust-only plugin method, `set_picture_in_picture`, with no Tauri command, permission or capability. iOS is given an empty list (`offered` in `commands.rs`), and Android, Windows and Linux ignore it. On iOS the native side injects a fixed script that carries the list as data, in its own `WKContentWorld` that shares the page's DOM and nothing else: a page cannot read the list (which would show it which other sites the user favorited) or call into the script, and the script only sets or clears a `disablepictureinpicture` attribute the page already controls. macOS web views have no separate script world, so the list never enters a page: a fixed guard script (`desktop/pip_guard.js`) is told only whether the page's own site is allowed (`window.__openmediaPipAllowed`, a boolean), and a page that sets it itself only lifts the guard for its own videos. Its frames ask the top frame for that boolean over `postMessage`, accept an answer only from the top frame, and send nothing else; a frame learns at most whether picture-in-picture is allowed for the page around it. Floating a video on leaving the app is a fixed native script that takes no input from the page. Incognito favorites do not offer the setting, so an incognito site is never written there.

`import_from_folder` and `import_folder_choices` (shell-only app commands, desktop only) let the person choose another browser's folder. Rust opens the system's folder picker itself (`tauri-plugin-dialog`, registered without any capability, so no webview can call its commands) and takes the path from it; the optional `browser` argument is only an id looked up in a fixed table to choose where the picker starts, never a path. The folder is read for bookmarks, history and the search engine; passwords are not opened from it. Everything read stays in memory for 10 minutes ([Import and the password vault](./import-and-passwords.md#choosing-a-folder)).

Unread notifications: the plugin command `notify` (granted to the shell in `siteview:default`) posts a local iOS notification for a session id. It takes a UUID, a title of 1 to 40 and a body of 1 to 120 characters, with no control characters. The shell builds both from the user's own favorite name and a fixed translated phrase; nothing from the page is in them. The page contributes only its title, which the shell parses for a leading count: a hostile page can make a notification appear for its own session (at most once per 30 s), not choose its text or reach other sessions. The native side adds one event, `siteview:notification-tap` (a session id, validated as a UUID in Rust, native to shell only).

Windows (desktop): the plugin command `set_layout` (granted to the shell in `siteview:default`) takes at most 8 `{session, rect}` entries; each session must be a UUID, none may repeat and each rectangle must be finite (`validate_layout`, tested). It only moves and shows or hides views the shell already opened, and is not reachable from a site webview. The event `siteview:focus` (a session id Rust chose from its own view list, native to shell only) says which window the person clicked in; a page can neither raise nor read it. A folder's saved layout holds only addresses of the user's own favorites; `set_folders` validates each as an `http(s)` address and bounds the count (2 to 8) and the ratios.

Windows (the OS): the plugin sends the shell one more event, `siteview:backdrop`: a JPEG (as a `data:` URL) of each page an overlay is about to hide, with the page's rectangle. It is taken in Rust by printing the page's window (`CapturePreview` where that fails), goes only to the shell's own event listener, and carries no command or capability: a site web view has no IPC, so it cannot hear it, and nothing in it is sent off the device (invariant 1 holds). The pictures live in the shell's memory only while the overlay is open.

Incognito mode (a second favorites and recipe-choice set) is gated by a biometric check raised from Rust. The plugin's `authenticate` method (`LAContext.evaluatePolicy(.deviceOwnerAuthentication)`: Face ID or Touch ID, with the passcode as the system's own fallback) is Rust-only: it has no Tauri command, permission or capability, so neither the shell nor a site view can raise or answer the prompt. `biometryKind` is Rust-only the same way; the app command `biometry_kind` returns only `face` or `fingerprint` so the shell can draw the right icon, raises no prompt and reveals nothing else. The shell reaches it only through the app commands `unlock_incognito` (check only, for Settings) and `enter_incognito` (check, then switch); both pass a prompt sentence that Rust validates (1–120 characters, no control characters). `exit_incognito` needs no check. Whether incognito is on lives in Rust memory and is never persisted. The incognito data is stored unencrypted in `library.json` and is not part of `get_state`; the check is a UI-level lock against someone holding the phone, not a defense against a rooted device or a backup reader. Without a passcode or biometrics, or on desktop, the check fails closed and incognito cannot be entered. `NSFaceIDUsageDescription` is set in `Info.plist` and `project.yml`.

Custom/history favicons are fetched with an ephemeral, cookie-free native URLSession. Icon links and redirects must remain on the page's registrable domain; responses are capped at 400 KB, images at 4096 px per dimension and output at 96 px PNG. Site icons for the official recipes are packaged assets, with no runtime icon-service requests.

## Password vault

Imported or typed-in logins are sealed with AES-256-GCM in `passwords.vault`; the key lives only in the OS secure store and is read only in Rust, like an API key (invariant 2). A login's one-time-code key (TOTP) is sealed with its password and never returned to the shell: the shell gets only the current code and the seconds until it changes. The password generator draws from the operating system's random source (`ring`), with no network use. Listing, showing, deleting and filling need an unlock window opened by the plugin's Rust-only owner check; no command, event or capability is reachable from a site webview (invariant 3). A fill is one tap by the person: Rust sends the password only to a secure page whose origin matches the login's, the script re-checks `location.origin`, fills two fields and submits nothing (invariant 7). The pending import files are held in memory for ten minutes and never leave the device. Full design and limits: [Import and the password vault](./import-and-passwords.md).

If `passwords.vault` survives without its key (for example after a device restore that carried the file but not the key), Rust sets the file aside as `passwords.vault.corrupt-<millis>` before it creates a new key and an empty vault, so an import is not blocked. The old file is kept on disk, never deleted.

## Privacy

- The page snapshot sent to the configured AI provider and the bounded Reader text sent through
  `reader_translate_send` are page-derived data that leave the device only on explicit user action
  and only for the configured BYOK endpoint. Reader translation re-extracts and redacts visible
  text in Rust; its preview and send commands are shell-only, never callable by a site webview.
- Snapshots are read-only and redacted independently for the current tab and each tab the user explicitly attaches. The per-chat grant is held only in Rust memory; it is removed on tab close or chat end and is never persisted. The Tauri list/attach/end commands are shell commands, not site-view capabilities. Snapshot text is untrusted and cannot change attachment grants.
- The app reads no site credentials from the pages. Logins reach it only from a passwords file the user chooses to import or from a browser profile the user taps in the import list (read in Rust with that browser's own OS key, never shown to the shell); they are kept encrypted in the vault and sent to a page only on the person's tap ([Import and the password vault](./import-and-passwords.md)).
- App logs are local, scrubbed, and never include page content, URLs with query strings, or keys.

## Legal and store-policy risks (not code, but they shape scope)

| Risk | Notes | Posture |
|------|-------|---------|
| **Site Terms of Service** | Platforms may object to modified clients. We alter only the user's own rendering of their own session; we do not scrape, automate, or act for the user (invariant 7). | Customization only. Keep it that way. |
| **App Store review (iOS)** | Web-wrapper apps risk rejection for "minimum functionality". SocialLite ships on the App Store with the same core mechanism ([Prior Art](./prior-art.md)), which suggests it is approvable when the app adds real native functionality (profiles, recipes, AI editor, picker). | Make the native value obvious; confirm against current guidelines before submission. [INFERENCE] |
| **"Sign in with Google" in embedded webviews** | Google blocks OAuth in embedded browsers (`disallowed_useragent`). The sign-in window runs inside the app, in the profile's own store, so it is an embedded view like any other. | The site views and the sign-in window report Mobile Safari's user agent, which Google accepts; without it the sign-in is refused. Do not spoof user agents by default. |
| **Anti-bot / fingerprint heuristics** | Unusual webviews may trigger challenges. | Use the platform webview unmodified; no stealth tricks. |
| **Play Store policy** | Generally permissive for webview apps; no Accessibility Service use planned. | Avoid the Accessibility route SocialLite uses on Android. |

## Rule health and rule repair

Rule health (`recipes_observe_rule_health`) and repair (`recipes_repair_*`) are shell-only commands; no site webview can call them and none is added to `siteview:default`. The observation evaluates a count function that Rust builds from validated recipe selectors in the page's isolated world and accepts only a JSON array of integers of the same length; anything else is dropped. A hostile page can at worst make its own rule look healthy or stale. The state (counts, timestamps, a dismissed flag, the ids of turned-off rules and the one previous copy of each repaired rule) is a local file, is not written in incognito, and contains no URL, page text or fingerprint. A repair reads the page only after an explicit tap, through the same bounded and redacted snapshot as the assistant, shows the exact payload before sending it, validates the model's selector in Rust like any recipe selector, and saves only after a second explicit tap, into a `custom.` recipe of the user's own.

## Reporting vulnerabilities

Add `SECURITY.md` with a private contact before first public release (Phase 6).

## See Also

[Architecture](./architecture.md) · [Site Runtime](./site-runtime.md) · [AI Assistant](./ai-assistant.md) · [Platform Support](./platform-support.md)
