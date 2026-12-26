# Downloads

> **Status: Implemented, desktop engine verified by tests; no device verification.** The engine, the list, the page sniffer, naming masks, rules and batch descriptors are covered by Rust tests (against a loopback HTTP server) and Vitest. Nothing here has been run on an iPhone, an Android device or in a built desktop app. Platform notes below say what is expected to differ.

OpenMedia saves files from the web through its own manager instead of leaving each platform's web view to do it. The manager is in Rust (`src-tauri/src/downloads/`); the shell lists and controls it (`src/features/downloads/`).

## Save the media you're looking at — decision

This is a generic, top-document-only action, not a site-specific story or reel downloader. The page reports candidate URLs from visible or playing `<video>`, `<audio>` and `<img>` elements. Prefer `currentSrc` (the browser's selected media source), then the element's own `src`, then child `<source>` URLs. Visibility uses rendered geometry and computed visibility; actively playing media ranks ahead of other visible candidates. It does not inspect cross-origin frames. HTTP(S) candidates may be cross-origin: the existing downloader accepts page-sniffer candidates across origins, and its cookie-free GET behavior is unchanged. The page only reports the candidate; the shell displays host/type and asks the reader before enqueueing it.

A `blob:` URL backed by `MediaSource` is not a fetchable file address: bytes are assembled inside the page's media pipeline. Refuse it with an explanation, and refuse `data:` URLs likewise. Direct progressive-file URLs and direct image URLs can be fetched. HLS/DASH manifests are supported only if the existing downloader already segments them; it currently does not list `.m3u8` or `.mpd`, and this action adds no manifest parser, muxer, DRM handling, or stream capture. A session-gated file may respond 401/403: never copy or hand site cookies to Rust. Cookies remain in the profile's webview, preserving profile isolation.

### Platform audit (not verified here)

| Platform | Check before release |
|---|---|
| iOS | With a direct image, progressive video/audio, blob-backed player and no-media page, confirm Page Tools evaluation returns the intended candidate and shell confirmation/queue work; separately compare the native long-press image/video menu. |
| Android | Repeat the same cases and compare WebView long-press behavior; confirm no session cookies reach Rust. |
| macOS | Repeat in the desktop site view and compare WebKit's long-press/context-menu behavior. |
| Windows/Linux | No embedded site view is currently available; confirm Page Tools presents the existing unavailable explanation. |

The required three unrelated-site matrix and device checks remain outstanding. This generic feature does not bypass site controls, access checks or authorization.

## What it does

| Feature | Behavior |
|---------|----------|
| **List** | Queued, running, paused, finished, failed and cancelled downloads with progress, speed and time left. Pause, resume, cancel, retry, open, show in folder, remove, clear finished. The list survives a restart. Each save writes a new temporary file, syncs it and renames it over `downloads.json`, so a crash never leaves a half-written list. A change the list cannot save is returned to the shell as an error; a running download whose progress cannot be saved fails with a disk error; a final save that fails after a download has ended is only logged. |
| **Segments** | A file the server serves with `Range` and that is at least 2 MiB is fetched on up to 8 connections (Settings, default 4). A server without `Range` gets one connection. |
| **Pause and resume** | With `Range` support a pause keeps each connection's position in the `.part` file; resume asks only for what is missing (with `If-Range` on the `ETag` or `Last-Modified` seen at the start; a changed file fails with a message instead of a corrupt file). Without it a pause starts the file over. A download running when the app closed comes back paused when its bytes are still there, failed otherwise. |
| **Queue** | Three downloads run at once; the rest wait. |
| **Notifications** | A banner in the shell when a download finishes or fails, and a count on the downloads button for what ended since the list was last opened. These are in-app only; the app asks for no system notification permission. |
| **Preview** | Images up to 8 MiB, the first 16 KiB of plain text, and PDFs up to 32 MiB show in the list. Android and Linux render a downloaded PDF inside the shell with PDF.js (Apache-2.0), including page navigation, zoom, text search and text selection; PDF bytes come from Rust by finished-download ID, never from a site-view command. Larger files, invalid PDFs and encrypted PDFs show an error or no preview. Other platforms keep their existing native **Open** path. Audio, video and archives open in the device's own app. There is no in-app audio, video or archive viewer: the shell's CSP has no `media-src`, and widening it was not worth a preview. |
| **PDF tools** | In a folded panel under the Files list, choose finished PDF downloads to merge (2–10 files), extract selected pages (`1,3-5`), or split into one file per page. Rust processes them locally; each input is at most 64 MiB and 200 pages, merge inputs and all split outputs are capped at 128 MiB, and any single output is at most 128 MiB. Outputs go to the configured download folder under sanitized, unique names created without overwriting. Encrypted PDFs and files outside the finished-download list are unsupported. For a selected PDF, ask, summarise or translate extracted text using the configured BYOK provider after reviewing the exact redacted preview and tapping **Send**; nothing is sent during preparation. The typed signature tool stamps visible text on a chosen page at fractional coordinates and writes a new copy. It is not a cryptographic or certificate-based digital signature. |
| **Page sniffer** | *This page* lists the links, images, video and audio of the page in front (`<img>` and `srcset`, lazy-load attributes, `<picture>`, `<video>`, `<audio>`, inline `url(...)` backgrounds, links to files, and the page's own resource requests), with filters by kind and by regular expression, select all, and one tap to download the selection. Image rows show a thumbnail and can be enlarged; video, audio and other rows show their kind (the shell cannot play remote media). Streams (`.m3u8`, `.mpd`) are not listed. Only the top document is read; cross-origin frames are not. |
| **Batch descriptors** | One address per line; `[001-020]`, `[1-100:5]` (step) and `[a-e]` stand for ranges, several groups multiply, other brackets stay literal. At most 500 addresses at once. |
| **Naming masks** | `{filename} {name} {ext} {title} {page} {site} {host} {date} {time} {kind} {n}` and `{n:3}` (zero-padded), with `/` starting a folder. Dates are UTC. A mask without `{filename}` or `{ext}` keeps the file's extension. |
| **Rules** | A rule matches by site (the domain or a parent), file kind and a regular expression over the address, and sets a folder (tokens allowed) and a mask. The first enabled match wins; no match uses the general mask. |

## Where it fits

```mermaid
flowchart LR
  Shell["Shell: Downloads page"] -- "invoke (user taps)" --> Core["Core: downloads::Manager"]
  Core -- "evaluate (Rust-only)" --> Site["Site view: sniff.js, read-only"]
  Core -- "GET, no cookies" --> Host["File host"]
  Core -- "downloads:changed event" --> Shell
  Core --> Disk[("Download folder + downloads.json")]
```

- **No new reach for a site.** `sniff.js` runs through the plugin's Rust-only `evaluate` (isolated world), exactly like the color picker. It only reads the document and returns data; the page gets no channel, command, event or capability. A page can neither start a download nor see the list.
- **Every download starts from the shell on a tap** (a selection in *This page*, an address in *Add*). Nothing downloads on its own; the sniffer runs when the tab opens or on *Scan again*, and reads only.
- **What comes back from the page is hostile.** `sniff::parse` keeps `http` and `https` addresses up to 2048 characters, a kind from a closed set, labels with control characters removed, at most 1000 entries, and drops the rest.
- **Names are hostile too.** The server's `Content-Disposition`, the address, the link text and the page title all feed file names. Each piece is cleaned to one safe path component; folders come from `/` in masks and rules only. The result is always under the download folder.
- **Requests carry no cookies and no credentials.** The manager's HTTP client has no cookie store and sends a Safari user agent and, when the download came from a page, that page's origin as `Referer`. Session-only links may return HTTP 401/403. Reusing the web view's session would put the profile's cookies into Rust and is out of scope here.
- **Incognito.** A download started while incognito is on is marked private: never written to `downloads.json`, and removed (a running one cancelled) when incognito ends.

## Offline reading

Page Tools can save the locally extracted article for the current page to `offline-reading/<profile id>/pages.json` in app data. This is a text-focused snapshot, not a full web archive. Saving uses the existing Rust-only `reader_extract` evaluation; it makes no request, reuses no cookies, and fetches no images, stylesheets or other resources. The shell renders the saved markup through Reader's allowlist. Offline reading is unavailable in Incognito.

## Storage

`downloads.json` in the app data directory: `{ version, settings, records }`, written atomically on each state change. Files go to the folder set in Settings, else the device's downloads folder from Tauri's path resolver (`download_dir`), else `<app data>/downloads`.

Settings: the button on the floating button's fan, the general mask, connections per file (1 to 8), the folder and up to 50 rules.

## Commands

All are app commands for the shell; none is reachable from a site view.

| Command | Purpose |
|---------|---------|
| `downloads_state`, `downloads_set_settings` | Read the list and settings; save settings |
| `downloads_add`, `downloads_add_text` | Start downloads from chosen items; from typed text with descriptors |
| `downloads_open`, `downloads_reveal`, `downloads_preview` | Open, reveal or preview the finished file |

`downloads_open` hands the path to the opener plugin, except on Android, which hands the viewer a content URI from the app's file provider (plugin `open_file`: the opener plugin passes it a bare path, which no app accepts, so Open used to fail with "this device has no app to open that file"), and on iOS, which has no open-a-path call: there it presents the system share sheet for the file (plugin `share_file`, the same host view controller as Share). A saved path that no longer exists is looked up under the current download folder at load (`relocate_moved_file`), because iOS gives the app a new container path after a reinstall or restore. Checked on the iPhone 18 Pro Max simulator: download from Add, preview, open.
| `downloads_pdf_merge`, `downloads_pdf_extract`, `downloads_pdf_split`, `downloads_pdf_sign` | Merge, extract, split or place a typed visual signature on finished PDFs |
| `pdf_ai_prepare`, `pdf_ai_send`, `pdf_ai_cancel` | Prepare a redacted PDF text preview, send only after explicit consent, or cancel it |
| `downloads_sniff` | Read the page in front (async: the iOS plugin answers from the main thread) |
| `offline_pages_list`, `offline_page_save`, `offline_page_remove`, `offline_page_for_url` | List, save, remove and find the active profile's local article snapshots |

Event `downloads:changed` carries one download's new state.

## Platform notes

- **Page-started downloads (iOS and Android).** The cookie-free manager fetches only after reader confirmation; session-only resources may be refused. A file the page makes itself (`blob:`, `data:`) has no address to fetch: Android says so (`downloads.madeInPage`), and only the scheme leaves the site view.
- **macOS.** Site downloads still go through WebKit; the manager handles items the reader selects through its own UI.
- **Windows and Linux.** *This page* is unavailable. Site downloads go to the Downloads folder through WebView2 and WebKitGTK, and the folder opens when a file is done. A file the page makes itself (`blob:`) is saved too; on Linux a `data:` link is refused, because WebKitGTK does not tell it from opening a `data:` page.
- **Android and Linux PDFs.** In Downloads, **Open** displays an already downloaded PDF in the shell viewer. Rust checks the finished file before returning bytes to the shell.
- **PDF tools (all platforms).** The Files list accepts only UUIDs for finished downloads, never shell-supplied paths or site-view inputs. Local operations use `lopdf` (MIT); each input is capped at 64 MiB and 200 pages, merged input and split output at 128 MiB, and any single output at 128 MiB. Outputs are written locally under the configured download folder with safe unique names and no overwrite. Provider-backed PDF requests use the active provider and its Rust-held key; text is extracted and redacted in Rust, the exact payload is previewed, and the request is sent only when the reader taps **Send**. See [AI Assistant: PDF requests](./ai-assistant.md#pdf-requests). Signature stamping is a typed visual stamp, not cryptographic signing. Arbitrary picked-file import remains unsupported.
- **iOS and Android.** The default folder is whatever `download_dir` resolves to in the app's sandbox; both are unverified.

## Decisions

| Decision | Why | Revisit if |
|----------|-----|-----------|
| Own engine over `reqwest` and a `.part` file, not the web view's download | Pause, resume, segments, naming and a list are not available from WebKit or the Android WebView | A platform's web view download API grows them |
| Segments only when `Range` is honoured, and the size is known | A wrong guess corrupts files; the opening request's answer decides | A server mis-reports; add a hash check |
| No cookies | Putting the profile's cookies into Rust widens invariant 8's blast radius | Users request signed-in downloads; decide before any handoff |
| Dates in UTC | No time-zone database in the build; adding one for a file name was not worth it | A local-time token is asked for |
| In-app notifications only | A system notification permission is a new prompt on every platform | Background downloads on mobile |

**Pro.** A line in Add that stands for more than one address (a range such as `photo[001-020].jpg`) and adding or changing sorting rules need Pro, enforced in Rust (`downloads_add_text`, `downloads_set_settings`, code `pro-required`). Single addresses, picking media from This page, the folder, naming mask and speed stay free, and clearing rules is always allowed.
