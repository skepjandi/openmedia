# Profiles

> **Status: Implemented.** Rust: `src-tauri/src/profiles.rs`. Shell: `src/features/profiles/`. Site-view plugin: `remove_profile` (desktop, iOS, Android). Not yet run on a device or in a release build; see [Not verified](#not-verified).

A profile is a separate set of everything the user keeps, with its own site sign-ins. Each person (or purpose: work, kids, a second account) gets their own app without signing out of anything.

## What belongs to a profile

| Per profile | Shared by every profile |
|---|---|
| Favorites, folders and their icons and layouts, and each favorite's "Require unlock" switch | Usage totals, limits, schedules, pause screens, open budgets and session/gap controls, and the settings lock (`usage.json`) |
| Every setting in `library.json`: theme, language, search engine, ad blocking, margins, accessibility, video controls, dark mode, per-site choices, saved focus modes and floating-button tools | Downloads and their settings (`downloads.json`) |
| Recipes (made and installed) and their option choices | Purchases (Pro) |
| History, the last page and its Back list | The GitHub share sign-in |
| Assistant providers (and their keys, by provider id) and saved chats | The floating button's position |
| Saved passwords: its own `passwords.vault` and its own key in the OS secure store | |
| Text snippets and their typed-trigger choices (`snippets`, `snippetTriggers`, `snippetTriggerSites` in `library.json`; see [Snippets](./snippets.md)) | |
| The incognito set (favorites, folders, recipe choices) | |
| Keyboard shortcuts (the shell's `localStorage`, keyed by profile id; `src/shared/profileStorage.ts`) | |
| **Site cookies and storage**: the profile id is the id of its site data store | |
| Reader-entered site proxy endpoint (`proxyUrl` in `profiles.json`); proxy credentials stay in the OS secure store | |
| Offline article snapshots (`offline-reading/<id>/pages.json`) | |

Usage limits are a commitment device: a second profile must not be a way around them, so they stay with the device.
Focus modes are profile-local snapshots of selected, explicit recipe option values in `library.json`.
They do not include usage limits or other device-wide policies. Applying a mode writes each
available choice through the normal recipe-option command, so the settings lock still decides
whether a protected change is allowed.

## Files

`profiles.json` in the app data folder lists the profiles (`id`, optional `name`, optional `icon`, and optional reader-entered `proxyUrl`), names the active one and the *first* one, and lists deleted profiles whose site data store is still to be erased (`unerased`). Proxy credentials are stored separately under `profile-proxy:<profile id>` in the OS secure store; see [Reader-supplied proxy](./security.md#reader-supplied-proxy).

- The **first** profile is the one from before profiles existed. Its files stay where they were: `library.json`, `recipes/`, `chats.json` and `passwords.vault` in the app data folder, and its vault key keeps the fixed id `vault::KEY_ID`. A first launch of this version writes `profiles.json` with the existing library's `profileId` as the first profile; nothing moves. Its name is unset until the user names it; the shell shows *Personal*.
- Every **later** profile keeps the same files in `profile-data/<id>/` (not `profiles/`, which the desktop site view uses for its WebView2 and WebKitGTK data folders). Its vault key is stored under its own id.

A new profile starts with the defaults (the guide runs on its first open), in the language and theme of the profile it was made from. At most 10 profiles, each a site data store of its own.

## Unreadable files

A `library.json` or `profiles.json` that cannot be read at startup is set aside, never deleted. A file that is not valid JSON, or that declares a format version this build does not know (one written by a newer app, for instance), is renamed in the same folder to `<name>.corrupt-<millis>` (a number is added if the name is taken). The profile then starts with defaults, and the shell shows a notice that names the file and the copy kept.

A readable `library.json` from an older format, or one with a favorite that cannot be read, is migrated. Before the migrated file is written, its original is copied to `library.json.bak`. Each dropped favorite is counted; the notice gives the count and names the `.bak` copy, which holds the file as it was before the repair.

## Backup and restore

Settings → Data exports a user-selected subset to a local JSON archive (`formatVersion: 1`,
`schemaVersion: 1`) with the source profile ID as informational scope. Favorites and portable
library settings, user recipes, and local collector definitions are separate categories. Restore
always applies to the currently selected profile; it never switches profiles or changes profile
identity.

An archive proves nothing about who wrote it, so a restored recipe is held to the rules for recipes that come from outside, whatever `origin` it claims. A `custom.*` recipe must pass the script policy for imported recipes (`docs/wiki/script-policy.md`) and may not carry a `videoMenu` or crowd rule. A `market.official.*` recipe is replaced by the copy bundled in the app; one with no bundled copy must pass the imported-recipe rules too. Rollback puts back the profile's own originals exactly as they were (`Recipes::restore_original`), so a script the profile already held is not lost to the stricter rules.

The library category carries only the settings that mean the same on any device: the keys in `BACKUP_LIBRARY_KEYS` (`library.rs`), such as favorites and folders, theme, button layout, search engine, accessibility, video controls, dark mode, bookmarks, start page and focus modes. Export leaves every other library key on the device it was set on: history, last-page/navigation state, site icon cache, browser permissions, HTTP approvals, ad and pop-up blocking, *Ask before using HTTP*, *Forget on exit*, custom search engines, per-site options, incognito sets, text snippets and their trigger choices (see [Snippets](./snippets.md)), assistant provider settings and recipe option choices. An archive whose library settings name a key outside that list, profile-local or unknown, is rejected and the profile stays unchanged. Provider configuration IDs are omitted too, so a restore cannot reconnect to another profile's OS keychain entries. Recipe option choices are intentionally not restored because the device-wide usage settings lock may protect them. Collector archives contain validated local definitions only, not readings, schedules/state, sinks, credentials, or queued deliveries. All categories omit keys, vault contents/keys, cookies, site storage, purchases, usage totals/policies, and the settings lock. No data is sent to a server.

Optional ad-blocking categories are profile-local and omitted from backups alongside the global ad-blocking switch; restoring another profile cannot change its filter selections.

Before writing, Rust checks archive size/version, category data and IDs, and validates every
recipe and collector with the normal validators. The preview lists conflicting recipe and
collector IDs; library settings are one replacement conflict. The user chooses replace, keep
both (recipes/collectors only), skip, or abort per conflict. Invalid archives and aborts leave
the profile unchanged.

## Switching

The app keeps one `Library`, `Recipes`, `Chats` and `Vault`. `profile_switch`:

1. The shell cancels the assistant turn and closes every page natively (`siteView.close`), so no view of the old profile's data store outlives the switch.
2. Rust loads the profile's stores, marks it active, leaves incognito (and drops its private downloads), locks the password vault, and puts the stores in place (`adopt`).
3. Rust pushes the profile's background-media, picture-in-picture and desktop-site lists and recipe script to the site view, and starts opening its start page (`Boot::restart`), as at launch.
4. The shell records the profile in its own storage and reloads. It reads the new state with `get_state` and adopts the page Rust is opening, exactly as at launch.

## Deleting

The profile in use cannot be deleted. `profile_delete` removes the profile from `profiles.json` (adding it to `unerased`), deletes its files (including its offline-reading archive; for the first profile, only its own files in the app data folder), deletes its vault key and its assistant keys from the OS secure store, then asks the site view to erase its data store (`remove_profile`, Rust-only like `clear_browsing`). A store the system will not erase yet (a web view of it is still alive) stays in `unerased` and is erased at the next launch, before any of its pages could open.

| Platform | `remove_profile` |
|---|---|
| macOS | `WKWebsiteDataStore.removeDataStoreForIdentifier` |
| iOS | `WKWebsiteDataStore.remove(forIdentifier:)` (iOS 17) |
| Android | `ProfileStore.deleteProfile` (refused while a view uses it) |
| Windows, Linux | deletes `profiles/<id>` in the app data folder |

## Forgetting site data

**Settings → Data and help → Forget** erases the active profile's history, offline article archive and site data after closing its open sessions. On iOS, the keep-list stores registrable domains in that profile's `library.json`; matching cookie and storage records survive. Android cannot enumerate or faithfully restore cookies: `CookieManager` exposes `name=value` without `HttpOnly`, `Secure`, path or expiry attributes, so its keep-list control is disabled and Forget erases the whole profile. The optional *Forget on exit* setting attempts the platform's cleanup once at the next process startup, before its start page opens; shell reloads and profile switches do not repeat it. On desktop, where Forget is not supported, a stored *Forget on exit* is switched off at startup and the start page opens normally. Profile backups never carry the Forget settings. These settings and the cleanup command are profile-scoped; other profiles are not touched. The keep-list and Forget-on-exit setting remain saved after a cleanup. If startup cleanup fails, the shell still opens with a warning and does not open the site page; retry from Settings → Data and help → Forget.

## Icons

A profile, like a folder, may carry one of the drawn icons in `src/shared/glyphs.tsx`. Rust stores only the name and accepts any lowercase name (`library::is_icon_name`); the shell draws the ones it knows and treats anything else as no icon. Without an icon a profile shows the first letter of its name. Folder icons used to be emoji: a library saved with one is rewritten on load to the drawn icon that took its place (`EMOJI_ICONS` in `library.rs`), and an emoji with no counterpart is dropped, so the folder shows what is in it.

## Shell

- The floating button's tool column has a **Profiles** button (the active profile's icon or letter) that opens the Profiles page.
- Settings → General → **Profiles** opens the same page; the keyboard action `nav.profiles` too.
- On the Profiles page a tap on a profile switches to it; **Edit** renames it, picks its icon or deletes it; **New profile** adds one.

## Security

No new command or capability is reachable from a site view. Profile commands are app commands for the shell only; `remove_profile` is a Rust-only plugin method with no command or permission, like `clear_browsing`. Profile isolation (invariant 8) holds because each profile's pages open in the data store named by its own id, and the shell never sees cookies or storage of any profile.
## Several accounts on one site (#696)

> **Status: Implemented (opt-in, unverified on devices).** A favorite keeps the profile's shared store unless the reader switches on *Separate sign-in* for it. Then Rust gives it an empty, device-local store of its own.

**How it works.** `Favorite.store_id` (`src-tauri/src/library.rs`) is minted and cleared only in Rust; the shell sees a `separateSignIn` boolean, never the id. `Library::resolve_store` returns it for a favorite opened in normal mode and `None` in Incognito, and `open_session` (`src-tauri/src/commands.rs`) passes it to the site view as `store`, separate from `profile`. Sessions, proxy, incognito, limits and profile switching still key on `profile`; each adapter uses `store` (falling back to `profile`) only where it picks the data store, and session reuse matches on both. A typed address, history entry, link or start-page open of the same site passes no store and uses the shared profile store, so that is unchanged. A new store starts empty and is never copied; `storeId` is excluded from backup export and never set on import.

**Lifecycle.** Removing a favorite, or switching its *Separate sign-in* off, saves first and lists the store in `LibraryData.pending_store_erase` in the same write; `Library::erase_pending_stores` then erases each one (site views closed first), forgets it only once it is gone, tries every store even if one fails, and runs again at startup and after every profile switch, so a failed erase or a crash cannot leave a favorite without its sign-in or leave a removed store's data behind. Deleting a profile, *Forget* and clear-by-type erase the favorite stores they cover; switching *Separate sign-in* off asks first and then erases that store. Nothing erases the profile store or another favorite's store as a side effect.

**Not verified:** no device run; the iOS Swift change is uncompiled; live-view reuse and Windows/Linux directory removal while a view is open are untested. The per-platform table below describes the bindings this builds on.

**Decision:** a favorite does not receive its own cookie jar through a hidden sub-profile. The `Favorite` is library data (`src-tauri/src/library.rs`), while the native store is selected by the profile UUID on each session open. Profile switching is whole-profile: Rust closes all sessions, adopts the profile's library and companion stores, and opens its start page (`profile_switch` in `src-tauri/src/profiles.rs`). Adding a favorite-to-store reference alone would not route an already-open session or popup into another store.

**Why hidden sub-profiles are not a small implementation:** one favorite can be opened from history, a typed address, a link or the start page, and session retention is keyed by session rather than favorite. A hidden profile would also need defined semantics for initial state (empty vs. copied cookies), later updates, rename/delete, profile deletion, backup/restore, open sign-in windows, in-flight sessions and limits. Copying a profile's store would violate the expectation that a second account is independent; synchronizing it would make ownership and isolation ambiguous. No plugin currently provides a favorite-scoped identity on all three native implementations.

| Platform | Current store binding | Work required for a per-favorite store |
|---|---|---|
| iOS | `WKWebsiteDataStore(forIdentifier:)` receives the profile UUID in `SiteViewPlugin.swift`; sessions and sign-in windows reuse that profile store | Add a stable store UUID to favorite data; route every favorite-open path and sign-in window through it; native view creation must use that store; deletion/Forget must erase it safely |
| macOS | `WKWebsiteDataStore(forIdentifier:)` receives the profile UUID in the desktop siteview adapter | Same favorite/store mapping and lifecycle as iOS, including session reuse and deletion |
| Android | `ProfileStore.getOrCreateProfile(args.profile)` binds WebViews to the profile UUID | Store name must be favorite-scoped and compatible with `MULTI_PROFILE`; add delete/forget behavior when no WebView owns it |
| Windows | A WebView2 `UserDataFolder` under `profiles/<profile id>` is created by the siteview plugin | Select a distinct environment/folder per favorite and handle live environment reuse plus safe directory deletion |
| Linux | The WebKitGTK `WebsiteDataManager` is configured under `profiles/<profile id>` by the siteview plugin | Select a distinct manager per favorite and close all views before removing its disk store |

**Exact follow-up design work before implementation:** add a persisted `storeId` to `Favorite` with a migration and backup policy; decide whether existing favorites keep the profile store and whether newly created favorites start empty or clone once; route every open path, session matching/retention, popup/sign-in, background collector view, Forget and Delete through the resolved store id; extend each platform adapter to create, close and erase store instances; add rollback/recovery for deleted stores still in use; test separate cookies and localStorage per favorite and regression-test shared state for non-favorite pages. Usage totals and limits remain device-wide. Until those semantics are accepted, keep one store per profile.

## Not verified

Rust unit tests (`profiles.rs`, `library.rs`, `vault.rs`) and the shell's unit tests cover the stores one by one. Every store of `ProfileStores` reaches the app's state in `ProfileStores::manage`; one left out does not compile without a warning, which the checks refuse. Creating a profile, switching there and back and separate cookies were run on an Android 17 emulator. Not run: a physical phone, macOS, Windows or Linux; erasing a deleted profile's data store on any platform.
