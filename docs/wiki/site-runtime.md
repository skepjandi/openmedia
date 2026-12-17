# Site Runtime (the injected engine)

> **Status: Implemented.** Rust compiles the bundled recipes into a self-contained document-start script. CSS-only rules are emitted as a stylesheet; bounded semantic targets use `src-tauri/src/target_runtime.js`.

The engine is one self-contained script injected into every frame of every site view at document start. It has no dependencies on the page and must never assume the page's globals are intact (sites monkey-patch `fetch`, `Array.prototype`, etc.).

## Injection

| Platform | Mechanism | Timing |
|----------|-----------|--------|
| Desktop | Tauri/wry `initialization_script_for_all_frames` (documented to run before `window.onload`), so frames get the engine on every platform | Document start |
| iOS | `WKUserScript` at `.atDocumentStart`, all frames | Document start |
| Android | `WebViewCompat.addDocumentStartJavaScript` with an allowed-origin list when `WebViewFeature.DOCUMENT_START_SCRIPT` is supported | Document start |
| Android fallback | Script evaluated from `onPageStarted` | **Not guaranteed before page scripts** → possible flash; engine must tolerate late start |

The recipe bundle is delivered with the script (embedded as a JSON literal in the injected source) and updated live afterwards via `eval` of an `__om.update(bundle)` call. Because the injected source is generated per navigation by Core, re-resolving recipes on cross-document navigations is free.

## Application strategy

1. **CSS first.** CSS-only targets compile into each recipe entry's `css` and are appended as a document-start stylesheet by `src-tauri/src/recipes/compile.rs`.
2. **Semantic predicates.** `target_runtime.js` evaluates bounded role, accessible-label, href-path and visible-text predicates against CSS candidates. `has` searches descendants; `closest` uses `Element.closest` semantics, including the candidate itself. `anyOf` is OR; fields on a target otherwise combine with AND.
3. **Bounded observation.** One observer per active target bundle visits added subtrees and changed text/attributes, queues at most 1,000 changed roots per delivery, evaluates at most 10,000 candidates per animation frame, examines at most 1,000 nodes per scope and marks at most 500 matches per rule. A target tree is nested at most 4 levels and `anyOf` has at most 8 alternatives.
4. **Reversible.** Each runtime run stops the prior observer, removes its style element, restores the temporary matching attributes and clears queued nodes before applying the new bundle. The runtime reads text only in the page to match a rule; it does not report or export that text.
5. **Local mute words.** `src-tauri/src/target_runtime.js` tokenizes only the matched candidate's capped visible text and suppresses a text-aware rule when a saved phrase matches. Its observer remains the existing bounded target observer; replacing the bundle or disabling/clearing a target restores normal matching. Phrase settings are loaded from the profile library and passed only to the injected matcher.

## SPA navigation

Instagram, YouTube, X and Facebook mostly navigate without page loads. The engine:

- wraps `history.pushState` / `replaceState` and listens for `popstate` and `hashchange` (today only the redirect runtime does; recipe CSS and scripts are chosen once per document);
- re-evaluates `redirect` rules on every virtual navigation (see [Redirect rules](#redirect-rules); `when.path` conditions on other rule types are not implemented);
- reports the new URL to Core so recipe resolution can switch bundles when the pattern set changes.

## Redirect rules

Implemented in `src-tauri/src/route_redirect.js`, embedded in the page script (`compile.rs`) only when an applying recipe has a `redirect` rule. Rust compiles each rule's glob to a regular expression (`route.rs`) and the page tests the same string. The script:

- checks every rule on load and after each `history.pushState`, `history.replaceState`, `popstate` and `hashchange`; a rule applies when its recipe's `match` patterns (or its `on` subset) cover the current location and `when.path` selects the path;
- resolves `to` against the page's origin and refuses any result on another origin, then calls `location.replace`, so the blocked route does not stay in history;
- runs in the top frame only;
- allows 3 redirects per second per rule, keyed by recipe and rule id and counted in `sessionStorage` so a site that sends the page straight back cannot loop across reloads either; one more and the rule is suspended for the rest of that session (tab). There is no on-screen flag for a suspended rule yet.

Only rules whose option (and `choice`) is on reach the script, so switching the option off removes the redirect the next time the page script is built, like every other rule. Tested in `src/shared/routeRedirect.test.ts` (load, no match, single-page navigation, loop guard, negation, cross-origin refusal, top frame) and in `recipes/mod.rs`.

## Element picker

**Implemented** as `src-tauri/src/picker.js` (the layer) and `src-tauri/src/picker.rs` / `picker_commands.rs` (the vetting, preview and saving), started only from *Pick an element* in [Page tools](./ui-design.md#page-tools). It works with no AI key and sends nothing anywhere.

- **Nothing before the tap on the button.** Until then no script is evaluated and the page is not read. `picker_start` evaluates `picker.js` through the plugin's Rust-only `evaluate` in the active tab's session and remembers that session; every later call goes to that same tab.
- **The layer.** A transparent, full-screen `fixed` layer at the highest z-index, which is what every tap hits, so the controls under it are never activated. Pointer, mouse, touch, click, wheel and drag events that hit the layer are stopped (`stopImmediatePropagation`) by capture listeners on `window`, and their default actions are cancelled except where that would stop scrolling (the layer is `touch-action: pan-x pan-y pinch-zoom`, so the page still scrolls and a drag selects nothing). A tap is the layer's `click`. A site's own capture listener registered on `window` before ours still sees the event, as it would for any tap; it cannot make the tap reach what is under the layer. A mouse pointer outlines the element under it while nothing is chosen. Escape ends the pick.
- **Choosing.** The element under the tap is chosen (never `html` or `body`) and outlined. *Larger* and *Smaller* move the choice along the chain from the tapped element up to the child of `body` and back, which is how an ambiguous target (an icon inside a button inside a card) is settled.
- **The candidate.** `selectorFor` builds it from stable parts only, in this order: a plain `id`; `data-testid`, `data-test`, `data-qa`, `data-cy`, `data-component`, `data-section`; `aria-label`, `role`, `name`, `itemprop`, `alt`, `title`, `type`; an anchor's `href` path; other `data-*` attributes (skipping framework internals such as `data-reactid`, `data-v-*`); then classes. A value is skipped when it looks generated: a run of 4 or more digits, a word of 6 or more letters and digits mixed, a `css-`/`sc-`/`jsx-`/`svelte-`/`emotion-` prefix, a leading underscore, over 40 characters, and, for attribute values, one with a quote, backslash, brace, semicolon or `<`. It prefers a selector that finds exactly the chosen element, then the same anchored to a parent (`#a > span.promo-tag`), then the narrowest stable selector that finds more than one (a card list). With nothing stable the reading carries no selector and the bar says so; positional `:nth-child` selectors are never offered.
- **Where it lives.** The candidate, its text excerpt (up to 80 characters; never a form field's value) and the chain are in the closure of one script run, reachable only through `window[Symbol.for('openmedia.picker')]`, and are cleared on stop. The page gets no bridge message, command or capability. In the single-world case (Android, desktop) the page can read or forge that slot, so everything it reports is untrusted.
- **Rust vets it** (`picker::parse_page_state`, `picker::vet`): the JSON is bounded (excerpt, tag, selector length, control characters removed), the selector goes through the recipe selector validator (`validate_selector`: no declaration blocks, at-rules, escapes, comments), a comma list is refused, a selector that targets the page root (`body`, `html *`, `main`, `:root`) or has nothing to anchor it (a bare tag name) is refused, and Rust itself counts the matches on the page (`count_script`). More than 30 matches is flagged *broad* in the preview but allowed. Zero matches is refused.
- **Preview.** *Preview* installs the hide as a temporary stylesheet (the same `openmedia-ai-preview` element the assistant's preview uses) built from the vetted selector, and removes the layer's outline while it is on, so the reader sees the page without the element. A new choice, a navigation or *Cancel* removes it.
- **Accept** (`picker_accept`) takes the selector the reader was shown and refuses it when Rust's last vetted choice differs. It saves a switchable option, on by default, with one `hide` rule into the reader's own `custom.<site>` recipe (a new one when there is none; never an installed recipe, and never a recipe that does not cover the page), reloads the page script, and takes the layer and preview down. The option is a switch like any other in Settings, Sites and recipes. `picker_undo` puts the recipe back exactly as it was (or removes it, when the rule created it) for as long as the bar is open.
- **Cancel, Reject and navigation** (a new address, `popstate`, `hashchange`, a switch of tab, a closed tab) take the layer and preview down and save nothing; the layer re-reads its own address on every read and ends itself when it moved.
- **Hide everything from an account** (`picker_block_account`). When the chosen element carries an account key (the path of a same-origin address, or a `data-*` value, read by the page as `account`), the bar offers *Hide everything from {name}*. Rust re-checks the key, its recipe, rule and that the choice is the one the reader last saw, then writes it to the reader's block list for that rule (see [The blockList rule](./recipe-format.md#the-blocklist-rule)) and takes the layer down. It records no undo and is not undone from the picker; Settings → Recipes is where a key is removed. Unverified on device; covered by the Rust and jsdom tests listed below.

Tests: `src/features/picker/picker.test.ts` (jsdom: page handlers never hear the tap, stable selectors, widening and narrowing, teardown, Escape, navigation, replacement) and `picker::tests` in Rust (vetting, hostile reports, match counts, preview, accept, undo, refusal of a changed choice).


## Feed player

`src-tauri/src/grayscale/page.js` is appended after the video controls script, in the top frame only, and before the dark mode script. It adds `html{--openmedia-grayscale:grayscale(1)}` and `:where(html){filter:var(--openmedia-grayscale)!important}` while the grayscale look applies, and removes it when it does not, on each run. See [Dark Mode for Pages](./dark-mode.md#grayscale-look).

`src-tauri/src/dark_mode/page.js` is appended after the grayscale script, in every frame, when the reader has dark mode on (or a site/recipe asks for it); with it off it still runs, to remove what an earlier run left. See [Dark Mode for Pages](./dark-mode.md).

`src-tauri/src/feed_player.js` is appended to the document-start script after the accessibility script, in the top frame only. It runs in full-screen feeds: `/shorts`, `/reel(s)`, `/<user>/reel(s)`, `/watch/reel(s)` and `/stories` on any site, TikTok, Instagram `/p/` and `/tv/`, and Facebook `/watch`. Once scrolling settles it picks the video in view (one covering at least half the viewport, or a wide clip that sits on screen); a video the site parks off screen while it is not playing (YouTube Shorts) is placed by its wrapper when that is at most 1.5 screens tall, plays it, and pauses videos that left the screen.

- **Refusals.** `NotAllowedError` on iOS posts to the native-only `openmediaPlay` handler, and the plugin calls the page's `Symbol.for('openmedia.feedPlayNow')` through `evaluateJavaScript`, which WebKit runs with a user gesture (so sound and low power mode are not obstacles). Without the handler (Android, macOS) the player mutes and plays. Any other refusal is retried on the next settle.
- **Attempts.** Each element gets 8 attempts, 300 ms apart, then one every 5 s. A new source (`loadstart`, `emptied`) or a new video in view resets the count, because feeds reuse one element for every item. A video that reports playing but does not move for three settles is paused and retried.
- **Reader's pause.** Only a pause within 900 ms of a tap (a finger that moved at most 10 px), a click or a key, on the video in view, counts as the reader's and is left alone until the video leaves the screen. A swipe never does, and neither does a pause the player makes itself.
- **Hold.** It is idle while `window.__openmediaHold` is set (the native background pause; iOS sets it too, with an `openmedia-resume` event on resume) and, in calm mode (`Symbol.for('openmedia.noAutoplay')`), it still reports the video in view (`currentVideo`, which the video controls need) but starts and retries nothing. iOS site views also set `mediaTypesRequiringUserActionForPlayback = []`.

## Video controls

Options beyond the browser's tracks come from three places, in this order (`readOptions` in `video_controls.js`): a recipe's script (`Symbol.for('openmedia.videoOptions')`), a recipe's `videoMenu` rules (`Symbol.for('openmedia.videoMenus')`, `video_menu.js`, which clicks the site's own menu), and detectors for players built with common libraries (video.js, hls.js, dash.js, Shaka, Plyr, JW Player, Vidstack, YouTube's player object; `video_detectors.js`, spliced into `video_controls.js` at build time), found from the video element itself on any site. A group of a kind an earlier source gave is not repeated.

`src-tauri/src/video_controls.js` is appended after the feed player and takes its choices from Settings > Video controls (`VideoControls` in `src-tauri/src/video_controls.rs`, saved in `library.json` as `videoControls`) and, per site, from the favorite (`SiteVideo`, saved as `videoSites`, keyed by registrable domain). It runs in the top frame, on a feed page (the feed player's `Symbol.for('openmedia.isFeed')`) with the video the feed player has in view (`Symbol.for('openmedia.currentVideo')`), and, only when Full videos is on (`fullVideos`, off by default, also per site), on a page about one video (`og:type` starting `video`, or a path starting `/watch`, `/video(s)`, `/embed`, `/clip(s)` or `/movie(s)`) with its biggest video that covers at least 15% of the viewport; with it off, a watch page keeps its own player, which has more (captions, quality, chapters, hold for 2×). It is idle while `window.__openmediaHold` is set. It never clicks a page element.

- **Panel** (`panel`, off until switched on): hidden until the video is tapped. A capture-phase `click` on `window` whose point is inside the video in view, and whose target is not one of the site's buttons or links (`a, button, input, [role=button], [role=link], [role=slider]` and similar), shows the panel and is kept from the site (`stopImmediatePropagation`), so the panel replaces the site's own tap (pause, mute); a second tap hides it. A swipe makes no click and reaches the site untouched. A double tap is the panel's too, so a site's double tap-to-like does not happen while the panel is on: in the left or right third of the video a second tap within 300 ms skips back or forward instead of hiding the panel, each further tap adds to it, and the total shows over that side for 0.7 s; in the middle third the taps show and hide the panel. A double click that skipped is kept from the site (`dblclick`), which would otherwise go full screen on desktop players. The panel fades in, goes away 3.5 s after the last touch on it, but stays on a paused video, and goes away when the video in view changes. Pause and play go through `Symbol.for('openmedia.userPause')` so the feed player does not restart a video the reader paused.
- **Contents:** the small player (top left) and full screen (top right); back, pause/play and forward by the skip length; mute and a volume bar (the device's media volume on Android, the video's own volume elsewhere, no bar on iOS, where a page cannot set it), the site's option lists, and the speed button, which opens a list (`0.5×` to `3×`, the one playing ticked); the seek bar between the time played and the time left (a tap on the time left shows the length instead). Buttons are 40 px (60 px for play) whatever their icon. The seek bar takes pointer events with `touch-action: none`, stopped before they reach the site so a drag is not a swipe; it shows how much is loaded (`buffered`), thickens while held with a bubble over the knob giving the time there, seeks at most every 150 ms while dragged (`fastSeek` where the browser has it) and to the exact point on release, and stops 0.25 s short of the end, which would fire `ended` and move a feed on. A video over an hour reads `h:mm:ss`. The card is at most 560 px wide, centred.
- **Live streams:** a video with no finite length whose `seekable` range is known is live. The seek bar spans that range, the time played is blank, and the time left becomes a dot: red within 3 s of live, otherwise with how far behind it is (`● -0:30`); tapping it goes back to a second behind live. Forward skips stop at live.
- **Keys:** only while the panel is up, and not while typing in a field or with Ctrl, Alt or Cmd held: Space or K plays and pauses, Left/Right (or J/L) skip, Up/Down change the volume by 10 %, M mutes, F goes full screen, Escape hides the panel. Each key it uses is kept from the site; with the panel down every key is the site's.
- **Drag to shrink** (`dragToMini`, off until switched on, also per site; it was on by default and engaged on every watch page, so the small player appeared without being asked for): dragging the video down from the top of a watch page lifts it into the small player. It has its own switch and works with the panel off. A reader who saved a choice keeps it. When it is off for the page, the drag is left to the site and the page no longer sets `Symbol.for('openmedia.holdRefresh')`, so the app's pull to refresh keeps the touch.
- **Audio only** (`audioOnly` in the video choices, off until switched on, also per site; `src-tauri/src/audio_only.js`, spliced into `video_controls.js` at build time): the picture is hidden with `visibility: hidden !important` on the `<video>`, so playback and sound carry on and the container is left alone, which keeps the site's own controls usable. Once per source it asks the player for its lowest quality: video.js, hls.js, dash.js, Shaka, Plyr, JW Player, Vidstack and YouTube each give a `lowest` index on the quality group (`video_detectors.js`), and the page selects it. The previous level is saved and restored when the switch is turned off or the page is replaced. Bandwidth is saved only where the site serves a separate low-quality stream. A page with no video is not touched.
- **Volume boost** (`boost` in the video choices, off until switched on, also per site; `src-tauri/src/volume_boost.js`, spliced into `video_controls.js` at build time): a chip in the volume row raises the sound to 150%, 200% or 300% (100% is the page's own level), applied only when the reader taps it, never on its own. The boost runs through a Web Audio gain and a compressor that acts as a limiter, so the element itself stays at full volume and the gain carries the reader's level and mute. Web Audio hears only media it can read, so the boost routes a `blob:` source, an element with `crossOrigin` set, or a same-host file; any other cross-origin file is left alone (Web Audio would play it silent), so tapping the chip changes nothing there. While boosted and playing, four seconds of silence turn the boost off and keep the reader's level, which covers a page whose media wrapping goes silent. The boost is not offered on the Android device-volume bridge. With remember on, a `↺ N%` chip offers the last boost used on that site, and nothing is re-applied silently. The first raise above 100% on each page load shows an eight-second note that loud sound can hurt hearing; the note is not saved.
- **Maximum quality** (`maxQuality` in the video choices, Auto by default, also per site; 144p, 360p, 480p, 720p or 1080p; `src-tauri/src/video_quality.js`, spliced into `video_controls.js` at build time): the player is asked for the highest level no taller than the cap, or its shortest level when none is that short. Levels that report only a bitrate are not chosen, and a player that exposes no levels is left alone. The choice is made once per source; after that the page corrects a change of level once, whether the site or the reader made it, and leaves later changes alone until the source changes. Turning the setting off gives back the level the player had. Audio only, when on, takes the lowest level instead of the cap. The setting lives in Settings > Video controls and per site; the in-page panel is unchanged.
- **Skip length** (`skip`, 10 s by default, also per site): 5, 10, 15 or 30 seconds, for the buttons (which carry the number), a double tap and the arrow keys. Rust snaps any other saved value to the nearest of those when it reads it.
- **Height** (`height`, 16 px by default, at most 200): pixels above the bottom edge plus `env(safe-area-inset-bottom)`.
- **Per site:** a favorite's edit form can turn the panel off, which gives the site's own controls back (no tap is kept from the site), and can set the height and the skip length. A site with no choice follows the shared one. The page finds its entry by hostname (the longest key the host equals or ends with), so no site is named in the script.
- **Speed and sound:** a speed picked in the panel and the panel's mute and volume carry over to the next video for as long as the page lives. With **Remember** (`remember`) they are also kept in the page's `localStorage` under `openmedia.video` (a sound change counts when it comes within 900 ms of a tap or key) and applied to each new video source (`loadstart`) on later pages of the site; without it nothing is saved and a saved speed is not applied.
- **Small player:** a turned phone or a resized window (`resize`) gives it the size it has on the new screen and moves it back inside, where the reader left it.
- **Loop off** (`loopOff`): sets `loop = false` and watches the attribute, because sites put it back.
- **Move on** (`autoAdvance`, which implies loop off): on `ended` it scrolls, as a swipe would: `scrollIntoView` to the next video below, or one screen down inside the feed's scroller. It never clicks the site's own next button, and does nothing in calm mode. A feed that swipes with touch handlers instead of scrolling (m.youtube.com Shorts) cannot be moved this way, so it stays on the last frame.

The feed pages are the ones the feed player knows. A page it does not know is added by a script rule from the assistant, `document[Symbol.for('openmedia.feedPaths')] = ['^/clips/']` (up to 8 case-insensitive path patterns), which also turns on the autoplay of the feed player there. Hiding parts of a feed (title, channel, buttons) is ordinary `hide` rules.

## Autoplay

`src-tauri/src/autoplay/page.js` runs in every frame of every page, whatever the mode is, so a page already open loses a guard an earlier run put on it. In **Allow** (the default) the page and the browser are left as the site made them. In **Ask to play** a video or sound that starts without a tap, click or key press of the reader's is paused; the page's own play buttons still work, because they run inside the reader's gesture. The choice is global (Settings → Autoplay) and per site (Page tools); a site's own choice wins, and a player in an iframe follows the page it sits on. It acts on what the page is (media elements), never on where it is. The feed player and the video controls keep autoplay quiet in Ask mode so they do not start a video the reader did not choose. Saved as `autoplay` and `autoplaySites` in the library and carried in backups. The off switch is the setting itself: Allow restores the site's behaviour exactly.

## Global Privacy Control

`src-tauri/src/gpc/page.js` runs in every frame of every page, whatever the choice is, so a page already open loses a signal an earlier run gave it. With the choice **On** a getter on `Navigator.prototype` makes `navigator.globalPrivacyControl` read `true`, as the [W3C spec](https://www.w3.org/TR/gpc/) describes; with **Off** (the default) the page is left as the site made it. The choice is global (Settings → Global Privacy Control) and per site (Page tools); a site's own choice wins, and a frame follows the top page's site. Saved as `gpc` and `gpcSites` in the library and carried in backups. It is always a page-visible signal. On Windows and Linux the native site view also adds `Sec-GPC: 1` to the page's requests when the same On rule holds for the page and the request host (see [Platform support](platform-support.md#global-privacy-control)). macOS, iOS and Android send only the page signal, because WebKit and the Android System WebView have no hook that adds headers before a request is sent. Some sites ignore the signal and a few behave differently with it, which is why it is off by default and has a per-site switch.

## Prune rules

`src-tauri/src/prune_runtime.js` is a function expression, embedded in the document-start script (like `video_menu.js`) only when a rule that currently applies is a `prune` rule. The page script hands it the rules of every recipe entry matching the page: each rule's `urls` compiled by Rust to anchored path regexes (`recipes/prune.rs`) and each `remove` path parsed by Rust into steps (a string is a key, `"*"` every array element, a number an index), so the page never parses the grammar. It runs in every frame whose own URL a recipe matches, in the page's own world, because that is where the page's `fetch` lives.

- **Wrapping.** `window.fetch`, `XMLHttpRequest.prototype.open` and the `responseText`/`response` getters are wrapped once per window; the wrapper state lives under `Symbol.for('openmedia.prune')`. A second run (a toggled option, a swapped recipe, `set_document_start_script`'s live eval) finds the state and only replaces its rules; the page script runs `state.rules = []` when no prune rule applies any more, so the effect stops on the next response with no reload. Wrapping is never removed (the wrapper with no rules returns the page's own promise or value).
- **What it reads.** The request's URL (a string, `URL` or `Request.url`; never a body, header or option) and the response the page already asked for. It must be on the page's own origin both as requested and as finally answered (a redirect elsewhere is left alone), its path must match a rule, and the response must be `ok`, `basic`/`default` type, JSON-typed (or empty or `text/plain`), and buffered within 2 MiB. For `fetch` it reads a **clone** (`response.clone()`), counting bytes chunk by chunk and giving up past the cap or at a larger `Content-Length`, so the page's own response is never consumed. For XHR it acts only at `readyState` 4 on text and `json` response types.
- **What it returns.** If a path removed anything, a new `Response` (same status, status text and headers, minus `Content-Length` and `Content-Encoding`, `url` kept) holding the re-serialised JSON, or for XHR the pruned text or object. In every other case, including every parse error, shape mismatch and exception, the page gets the original response object or value.
- **What it never does.** Start, change, delay beyond buffering, or read the body of a request, touch the bridge, or send anything. The wait: for a matching request the page's `fetch` promise resolves when the body has been buffered, not when the headers arrive.
- **Circuit breaker.** An unexpected exception (not a parse failure, which is normal) counts as a fault; after 5 the rules are emptied and the page is left as the site made it until the next run of the page script.
- Tested in `src/shared/pruneRuntime.test.ts` (stub `fetch`/XHR, no site) and `recipes/prune.rs` / `recipes/mod.rs` (validation and delivery).

## Crowd rules

`src-tauri/src/crowd_data.js` is a function expression embedded in the document-start script only when a rule that currently applies is a `sponsorBlock` or `dislikeCount` rule; the page script calls it with the rules, and when none applies it calls `window[Symbol.for('openmedia.crowd')].set([])` so a live page is cleaned after a switch. Top frame only. A 500 ms timer compares the page's address with each rule's `videoId`; when the id changes it loads data for the new video and, for `dislikeCount`, removes the old count. `sponsorBlock` listens for `timeupdate` on the document (capture) and sets `currentTime` of the video that fired it, once per segment. `dislikeCount` keeps one `span[data-openmedia-dislikes]` inside the target, putting it back when the site re-renders. What it sends is listed in [Security](./security.md#crowd-rules). Tested in `src/shared/crowdData.test.ts` (fake `fetch` and video, no network) and `recipes/crowd.rs`, `recipes/compile.rs`.

## Scroll-stop rules

An opted-in, local `scrollStop` rule wraps the page's `IntersectionObserver` callbacks and holds only entries for its configured sentinel inside its configured feed container once the item count reaches the limit. It is not installed when `IntersectionObserver` is unavailable. The in-page panel shows the configured limit, lets the reader change it up to 5,000, and offers **Show more** or **Turn off**. It does not intercept scrolling or requests, and a load already in progress may exceed the cap. Replacing the rule releases held callbacks and removes the panel; when no rules remain, the runtime restores the observer and history hooks if they are still its own. Shared and imported recipes cannot carry this rule.

## Snapshot

`__om.snapshot(opts)` returns a pruned tree used by the [AI Assistant](./ai-assistant.md).

- The page script skips script/style/template metadata, hidden elements and password inputs; it never reads form values or `contenteditable` text. It keeps tags, valid roles and labels, stable IDs and `data-*` attributes, same-site path or other-host links, selected human-authored classes, and short text (≤ 40 characters) on links, buttons, headings, summaries, labels and role-bearing elements. Generated identifiers and sensitive-looking attribute names/values are omitted or blanked.
- Page-side bounds are 600 nodes, depth 14, 4,000 visits, an estimated 120,000 serialized characters and tag chains of 8. Core independently rejects input over 400 KiB and caps parsed data at 700 nodes, depth 16 and tag chains of 10. Nodes that do not fit are elided in traversal order and the snapshot is marked truncated.
- The page script is a best-effort first filter. Core parses the bounded result and applies the second redaction pass before prompt construction. An optional compact semantic representation shortens JSON keys and omits empty fields without changing the redacted content, preview or consent flow; it is off by default and the existing representation remains selectable.

## Reader mode

When Page Tools is open, the shell asks Rust to evaluate the fixed, local script
`src-tauri/src/reader_mode.js`. It only reads semantic `article`, `articleBody`, and `main`
content; likely articles must contain multiple paragraphs and enough text, so ordinary short
listing cards are not offered. It does not inject into or modify the page and makes no request.
The result is capped and treated as hostile data. The shell reconstructs its markup using a
strict tag allowlist and drops all source attributes, scripts, styles, embedded media and links
before displaying it; the page cannot reach this shell-only command. The Reader overlay is
dismissed with one tap to return to the unchanged original page.

## Reference overlay

Page Tools can pin a picture over the page to compare it with a design. The image is picked with the native picker, read and checked in Rust (`src-tauri/src/reference_overlay.rs`): the file type is taken from its magic bytes, only PNG, JPEG, WebP and GIF are accepted (SVG is refused because it can run script), and the file is capped at 8 MiB. Rust sends the picture to the page only as base64 inside a script it evaluates through the Rust-only `evaluate`; the fixed script `src-tauri/src/reference_overlay.js` (ops `start`, `update`, `read`, `stop`) builds a `pointer-events: none` canvas in a top-layer element, with `mix-blend-mode: difference` when Difference is on. Clicks, scrolls and keys reach the page underneath. The overlay is removed when the page's address changes, when it is stopped, and when the global switch is turned off. The page answers with a fixed status (`idle`, `loading`, `shown` or `failed`); any other value is read as `idle`. Settings are per registrable domain (opacity, blend). The overlay is off by default (Settings) and is desktop only. It sends nothing off the device.

## Reporting (page → Core)

The engine sends small, typed messages: `ready`, `urlChanged`, `matchReport { ruleId → count }`, `snapshot`, `pickerResult`, `redirectSuspended`. Transport is the **bridge**: on mobile a native message handler feeding a Rust `Channel` (decided; see [Security](./security.md#the-bridge) and [Platform Support](./platform-support.md#verified-results)). The engine treats the bridge as lossy and fire-and-forget; Core never trusts message contents beyond schema validation.

Because the page's own scripts share the realm with the bridge handle, **the engine assumes anything it can call, hostile page code can also call**. Messages must therefore be low-privilege by construction: they can only inform Core, never trigger actions.

## Page audit

"Check this page" (Page tools, `features/audit/`) runs one bounded, read-only measurement of the page. `page_audit` and `page_audit_highlight` evaluate `src-tauri/src/page_audit.js` and `page_audit_highlight.js` through the plugin's Rust-only `evaluate`. No bridge message or IPC is reachable from the site. The script reads counts and geometry, never text: it visits at most 4000 elements and returns at most 400 probes, and `truncated` says when a cap was hit. For each element it records computed colours and background layers, font size and weight, box size, clipping, interactivity and heading level, plus broken images and the visible text count. Contrast is skipped when a colour cannot be parsed or a background image is present. Rust (`page_audit.rs`) turns the measurements into findings from a closed set of eight rules (`low-contrast`, `tiny-text`, `small-tap-target`, `clipped-text`, `hidden-text`, `skipped-heading`, `broken-image`, `blank-page`). Each finding has a severity and a detail string built from numbers only. Selectors are stable: a test id, an id, or a short path anchored on the nearest id. Tapping a finding draws a non-interactive outline over the element (`pointer-events: none`) and scrolls it into view; the previous outline is removed first. The assistant's read-only `audit_page` tool uses the same report, capped and scrubbed (see [AI Assistant](./ai-assistant.md)).

## Robustness rules

- Wrap all engine code in try/catch with a circuit breaker: if the engine throws repeatedly, it disables itself and reports `engineFault`. A broken recipe must never break the site.
- Never `eval` or `new Function` recipe content. Rules are data.
- Never mutate in ways that fight the framework (no re-parenting React-managed nodes); prefer hiding.
- No network from the engine.


## Universal annoyance controls (assessed 2026-12-14)

No global heuristic hides sticky bars or newsletter overlays. Existing recipe `hide` and `css`
rules can target a reviewed element with a per-site option and reversible stylesheet cleanup; a
generic detector cannot reliably distinguish a dispensable sticky promotion from site navigation,
playback controls, or an access/consent dialog. The fixtures demonstrate the ambiguity: Facebook
includes both an app-promotion dialog and a comment dialog, LinkedIn includes sign-in prompts, and
Movy has a fixed header containing navigation. Hiding every fixed element or dialog would remove
controls and can conceal consent or access requirements; restoring elements after the heuristic
fires cannot undo page-script side effects.

Decision: do not add universal annoyance detection, global/per-site switches, or shared rules.
Use precise, reviewed recipe targets with existing user switches where a nuisance is understood.
The separate per-site blocking work (#521) remains the home for user-authored site blocking; this
decision does not duplicate it. Reconsider only with evidence of a cross-site signal that keeps
essential controls and consent accessible, along with negative fixtures and reliable live rollback.

## See Also

[Recipe Format](./recipe-format.md) · [Security](./security.md) · [Platform Support](./platform-support.md)
