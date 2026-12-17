# Import and the password vault

> **Status: Implemented; not run on a device.** Code: `src-tauri/src/import/` (`parse.rs`, `mod.rs`, `browsers/`; `browsers::read_folder` for a chosen folder), `vault.rs`, `totp.rs` (one-time codes), `password_gen.rs` (the generator), `fill.rs` + `fill.js`, `import_commands.rs`, `identity.rs` (saved details), `identity_commands.rs`, `identity_fill.rs` + `identity_fill.js`; shell: `features/import/ImportScreen.tsx`, `features/passwords/PasswordsScreen.tsx`, `features/sheet/IdentityPanel.tsx`, the Fill button and the My details button in `features/sheet/PageTools.tsx`.

A person leaving another browser brings what it holds in one of three ways. Settings > *Import from another browser*:

1. **Straight from the browser** (Windows, Linux and a macOS build that is not sandboxed, such as a debug build): the screen lists the browsers installed on this computer and their profiles; one tap reads the profile. Code: `src-tauri/src/import/browsers/`.
2. **By choosing the browser's folder** (desktop; open when nothing was detected or a direct read failed, which is the sandboxed Mac App Store and TestFlight build, and a collapsed fallback otherwise, because detection only checks that a folder exists and the system may still refuse to read inside it): the screen lists the browsers it knows, each with where it keeps its folder (`~/Library/Application Support/Google/Chrome` and so on, with a *Copy path* button). Tapping one opens the system's folder picker already in that folder; the person clicks *Open*. See [Choosing a folder](#choosing-a-folder).
3. **By choosing the files that browser exports**: the same on every platform, including iOS, which cannot read another app's folders.

All three feed the same pending state and the same preview, so everything under [The flow](#the-flow) applies to each.

## Reading a browser directly

`import_browsers` lists what `browsers::detect` finds from the user's folders: Chromium browsers (Chrome, Edge, Brave, Vivaldi, Arc, Dia (macOS), Chromium: `Default` and `Profile N`, named from `Local State`), Firefox profiles (those with a `places.sqlite`) and, on macOS, Safari. `import_from_browser(browser, profile)` accepts only ids that detection lists; nothing the shell sends is used as a path.

| Browser | Bookmarks, history, search engine | Saved logins |
|---|---|---|
| Chromium family | `Bookmarks` and `Preferences` JSON (the exported-file parsers), `History` database | `Login Data` database, opened with the browser's OS key: macOS Keychain item `<Browser> Safe Storage` (the OS asks the person to allow it), Windows DPAPI key in `Local State` (AES-256-GCM), Linux Secret Service via `secret-tool` or the fixed `peanuts` key (AES-128-CBC) |
| Firefox | `places.sqlite` | Counted (`logins.json`), not read: Firefox seals them with its own security library. The preview says how many and points at *about:logins* export |
| Safari (macOS) | `Bookmarks.plist`, `History.db`; macOS needs Full Disk Access for the app, and the error says so | Not read (system Keychain); Safari's own export covers them |

Databases are copied with their write-ahead log to a private temporary folder, read there and deleted (`sqlite.rs`), so a running browser's lock never matters and the original is never opened. The OS key is fetched only when a profile has logins, held in `Zeroizing` memory and dropped with the read. Blobs the app cannot open (Chrome's newer app-bound `v20` format) are counted as locked, never guessed. Choosing the same profile twice counts once (`ImportState::add` keeps the sources read). Nothing is sent anywhere (invariant 1).

## Choosing a folder

The sandbox lets an app read only what the person chooses through the system's own picker. `import_folder_choices` lists the known browsers with their folder as people write it (`friendly_path`; on a sandboxed Mac the home folder is read through the container path to the real one, `Roots::outside_container`). `import_from_folder(browser?)` runs in Rust: it opens the picker (`tauri-plugin-dialog`, `blocking_pick_folder`, starting in the chosen browser's folder when the id is one `locations` lists), takes the path from the picker and calls `browsers::read_folder`. Nothing the shell sends is used as a path, and no capability gives a webview the dialog plugin's commands.

`read_folder` accepts, by what is in the folder: Safari's folder (`Bookmarks.plist` or `History.db`), a Chromium user-data folder (every profile in it), a single Chromium profile, a Firefox profile, or the folder of Firefox profiles; anything else is an error that asks for the browser's own folder. It reads bookmarks, history and the search engine as the direct route does. **Saved passwords are never opened from a folder**: Chromium's key sits in a keychain the sandbox does not reach, so they are counted as locked and the preview points at the browser's password export (CSV).

**Not verified.** The code and its unit tests (temporary folders for each browser shape) pass, but selected-folder access has not been run in an app signed with the real sandbox entitlements: whether the picker's grant covers a Chromium profile, and whether macOS privacy protection (TCC) lets the app read Safari's folder, is untested. The Tart VM runs debug builds only ([VM testing](./vm-testing.md)). Check a TestFlight build before relying on it.

## What is read

| File | Becomes |
|---|---|
| Bookmarks, HTML (Netscape format: every browser exports it) or a Chromium `Bookmarks` JSON | The sites the person uses, ranked (a bookmark counts as 3 visits) |
| History as JSON (`url`, `title`, `visit_count`/`visitCount`/`visits`) or CSV (`url` column, optional `title`, `visit_count`) | The same ranking, and History |
| Passwords, CSV (Chrome, Edge, Brave, Firefox, Safari, Bitwarden headers) | Logins in the vault |
| A Chromium `Preferences` JSON | The default search engine, when it is one of ours |

Parsers are tolerant: unknown text is an empty result. A web address is `http`/`https` with a dotted host; `place:`, `javascript:`, `chrome:` and `android:` entries are dropped. A JSON object that has a `password` key is never read as a link. Files are capped at 20 MiB.

## The flow

1. The shell reads each chosen file's text **once** and sends it to `import_read`. Rust keeps what it found in memory for 10 minutes (`ImportState`) and returns a `Preview`: counts, the top sites, the official recipes that match them (by registrable domain of the recipe's hosts) and the other top sites. Passwords never come back: the preview has two numbers.
2. The person ticks recipes, sites, history, search engine and passwords. `import_apply` does exactly that: installs the picked official recipes (and adds each as a favorite), adds the picked sites as favorites **without removing existing ones, up to 5**, adds the 100 most visited addresses to History (most visited on top), sets the search engine, seals the logins. A recipe or site the files did not offer is refused. Pending data is dropped when applied, cancelled or expired.
3. Nothing is sent anywhere (invariant 1).

## The vault

`passwords.vault` in the app data folder holds every login as JSON sealed with **AES-256-GCM** (`ring`; random 96-bit nonce per write, the file magic `OMV2` is the associated data). Files written before this change start with `OMV1`: they still open, and the next write seals them as `OMV2`. The 256-bit key is random and lives only in the OS secure store (`SecretStore`: Keychain, Credential Manager, Secret Service, Android Keystore) under a fixed id; if the store cannot keep it, the vault refuses (no key on disk). The file is written through a temporary file with mode `0600`. A copied file is noise without the key.

If `passwords.vault` is present but its key is gone (for example after a device restore that carried the file but not the key), no key on this device can open it. Rust then sets the file aside as `passwords.vault.corrupt-<millis>` before it creates a new key, so the next import starts an empty vault. The old file is kept on disk, never deleted.

Passwords are `Zeroizing` where Rust holds them, `Debug` never prints them, and the listing type (`Meta`) has no password field. The shell can:

- list logins (site, username, and whether the login has a one-time code: `hasTotp`; no password and no authenticator key) and ask for **one** password to show for 15 seconds, only inside an **unlock window**: `vault_unlock` runs the device owner check (Face ID, Touch ID, Hello, passcode; fails closed where there is none) and opens the window for 120 seconds; leaving the Passwords page closes it. A call outside the window is the `vault-locked` error;
- ask how many logins match the page's site (`vault_count_for_page`, a number, no unlock) to decide whether to show Fill;
- delete one login, or everything (the file and the key);
- add a login typed in (`vault_add_login`: address, username, password, and an optional authenticator key) and change one (`vault_update_login`). The address takes `https://` when none is typed; an `http` or hostless address is refused, and so is a second login for the same origin and username. An empty password on edit keeps the saved one; an omitted authenticator key keeps the saved one, an empty one removes it. The vault holds at most 20,000 logins;
- generate a password (`vault_generate_password`, 8 to 128 characters from the classes asked for; the Passwords page always asks for all four: lowercase, uppercase, digits and symbols). Each character is drawn from `ring`'s system random source with rejection sampling, so every character of the set is equally likely, and one character of each class is always present;
- show a one-time code (`vault_totp_code`) for a login that has an authenticator key: RFC 6238 with HMAC-SHA-1, -SHA-256 or -SHA-512, 6 to 8 digits, a 1 to 300 second period. The key is a base32 secret or an `otpauth://totp/` link (its `algorithm`, `digits` and `period` apply; the defaults are SHA-1, 6 digits and 30 seconds). The command returns only the current code and the seconds until it changes; the key is decrypted and used in Rust and never sent to the shell.

The authenticator key is stored with the login, sealed like its password; a login's listing never shows it. Nothing here is reachable from a site webview: the commands are shell commands, the native calls they make are Rust-only.

## Fill

Tapping *Fill login* in the page tools unlocks, then `vault_fill` puts the login in the page in front. Before any password is sent, `fill::allowed` requires a **secure (`https`) page** whose origin is the login's origin, or whose registrable domain equals the login's and whose login origin is also `https`; `http` pages and other sites get nothing. The script (`fill.js`) then checks `location.origin` equals the origin Rust used, so a page that navigated between the tap and the fill gets nothing. It sets one username field (the nearest visible text, email or phone field before the password field, in the password field's own form; with no password field on the page, a username is filled only when exactly one such field is visible) and one visible password field, fires `input` and `change`, and **submits nothing** (invariant 7: the person taps the site's own button). It returns two booleans and never a value. Values reach the script as JSON strings. A fill is one tap by the person; no feature fills unasked.

Late fields: `vault_fill` tries up to 4 times, 500 ms apart, until the password field is filled or the page has left the checked origin, so a page that builds its login fields late, or shows the password field only after the username step, still gets its login. Frames: `fill.js` also fills frames of the **same origin** as the page (read through `contentDocument`, checked with the frame window's `origin`); frames of other origins are out of reach and left alone.

Limits: the page can read what was filled, as with any autofill; a Mac, Windows or Linux build needs a working device owner check and, on Linux, a running Secret Service.

## My details and sample data

*My details* in the page tools unlocks the same way as Fill login, then lists the saved sets of details (`identity_list`) or offers sample data. A set holds what a sign-up form asks for: first and last name, email, phone, company, and an address with its region, postal code and country. It holds no card numbers. Sets are sealed like the vault: the same key, their own file (`identities.vault`) and their own magic bytes (`OMI1`), so a vault file can never be read as details or the other way round. Saving, editing and deleting go through `identity_save` and `identity_delete` in Rust.

Filling uses `identity_detect`, which lists the fields of the form that holds the field in focus, in page order, and then `identity_fill`, which fills the fields the person left ticked. Both require an `https` page, and the same origin the page was opened on, as Fill login does. Each field gets a kind from its name, its `autocomplete` attribute and its label. A field is filled only when it is visible, enabled, not read-only and empty. Password, card number, CVV, one-time code, IBAN and captcha fields are never filled, nor are hidden, disabled, read-only or collapsed fields. Rust sends the page only the values picked, never the whole set. The script writes through the native value setter and then dispatches `input`, `change` and `blur`, so a React-controlled form sees the change as typed input would; a plain form takes the same path.

Sample data (`identity_sample`) builds a random persona in Rust from fixed name, street and city lists. The panel shows it marked as sample data, and it is not written to the store.

Limits: a confirm field ("confirm email") takes the same kind as its partner, so one value fills both. Assistant classification of fields and persona generation from a description are not part of this change.

## Not done

Open tabs, extensions, cookies and sessions from the other browser are not imported (a session cannot be moved between browsers). Direct reading is not available where the system keeps other apps' folders out of reach (iOS, the stores' sandboxes; the sandboxed Mac uses the chosen folder above, and iOS the exported files); Firefox's and Safari's saved logins and Chrome's `v20` app-bound logins are not read directly and come through the browser's own password export.
