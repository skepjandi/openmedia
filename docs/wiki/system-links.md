# System Links

> **Status: Implemented in source on all five platforms.** Rust, Kotlin and Swift unit checks cover the scheme and gesture rules. The Android and iOS builds and every device behaviour are not verified here, and the invariant-9 site matrix has not been run. See [Verification](#verification).

A site can link to a person, a phone number or a text message. OpenMedia lets the user hand those links to the app that owns them (Mail, Phone, Messages) after confirming the address. Site pages never open another app themselves.

## What it does

Only three schemes are handed off: `mailto:`, `tel:` and `sms:`. Every other scheme (`intent:`, `market:`, `javascript:`, custom app schemes) is refused as before.

- **Mobile (iOS and Android)**: the site view refuses the navigation. It reports the link to the shell only when the user tapped it in the top frame. A link from a subframe, or one the page opens from script without a tap, is refused and not offered.
- **Desktop (Windows, macOS, Linux)**: the child webview's navigation callback refuses the link and reports it. The desktop callback receives only the URL, so it cannot see whether the user tapped or which frame made the request. The confirmation sheet is the only check on desktop.

In both cases the shell asks before anything opens. The user sees the full address, and the link is handed to the operating system's default handler only after **OK**.

## Confirmation

The confirmation uses `window.confirm` in `src/features/web/WebLayer.tsx`, the same consent pattern as the HTTP prompt. The text names the site, the kind of link (Mail, Phone or Text message) and the details:

- The address in full, after the scheme, percent-decoded by the parser, with the subject and body shown when present.
- `Cc:` and `Bcc:` lines when the link has them.

The details are unlabelled except for Cc and Bcc, to avoid adding label keys to every locale. The locale files for the new strings are hand-written and not native-reviewed.

## Parsing (Rust, `src-tauri/src/system_link.rs`)

The shell never opens the page's raw string. `parse` rebuilds a canonical address from checked parts, and the rebuilt address is what the confirmation shows and what the OS receives.

- At most 8 KiB.
- No control characters, and no fragment (`#`).
- No `//` authority part.
- At most 50 addresses across `to`, `cc` and `bcc`.
- A `tel:` or `sms:` number must have 3 to 20 digits.

Anything that fails parsing is refused with `NotSystemLink` and nothing is shown.

## Switches (invariant 10)

- **Global**: Settings has a switch, *System links*. Off means every such link is refused and never offered. Default on. It is saved in `library.json` as `systemLinks` and included in the backup keys.
- **Per site**: Page Tools has a switch for the current site, *System links on this site*. It is saved in `systemLinkDisabledSites`. Other sites and the global choice are unchanged.

`library::system_links_allowed(site)` is true only when the global switch is on and the site is not disabled. Both the prompt and the open command check it.

## Commands and events

- `siteview:system-link` (shell event, native to shell only): carries the session id, the scope's site and the URL. No command is added to a site view. A page cannot trigger it except by a link the native side accepts.
- `system_link_prompt(site, url)`: checks the switches, parses the URL and returns the checked link, or nothing.
- `system_link_open(site, url)`: checks the switches again, parses again and opens the rebuilt address through the OS opener.
- `set_system_links(enabled)` and `set_system_link_disabled_site(site, disabled)`: shell-only settings commands.

The site comes from the native webview's scope, never from page content. The commands call `checked_site`.

## Pro

System links are **not Pro-gated** on any platform. The issue does not ask for a gate, and `docs/wiki/paywall.md` does not list this feature among the Pro features. Revisit this decision if the maintainers want mobile or macOS gated.

## Verification

Run here, on this change:

- `cargo test -p openmedia system_link` (parser and switch tests).
- `yarn test` for the store and locale tests.

Not run here:

- Kotlin `DomainScopeTest` (`allowsSystemLinksOnlyFromAGestureInTheTopFrame`) and the Swift `DomainScopeCheck` cases. No Android or Xcode toolchain is available in this environment.
- A tap on a `mailto:` fixture on each platform, which opens the confirmation sheet. Not run on any device.
- Windows, Linux, Android and iOS device behaviour.
- The invariant-9 site matrix (at least three unrelated sites per platform). Not run.
