<p align="center">
  <img src="https://raw.githubusercontent.com/skepjandi/openmedia/main/assets/logo.svg" alt="OpenMedia logo" height="96">
</p>

# OpenMedia Wiki

> Project knowledge base for contributors and AI agents. All pages are automatically synced to the [GitHub Wiki](https://github.com/skepjandi/openmedia/wiki) on every merge to `main`.

**Project status: implemented, with platform verification limits.** iOS is the verified platform; Android implementation and build support exist but are not device-verified. Desktop site views remain deferred. The wiki describes current behavior and labels unverified work.

OpenMedia is a Tauri v2 app for browsing websites in native web views and customizing them with user-controlled recipes. It includes ad blocking, an optional AI assistant, and a built-in recipe library (official and community recipes ship inside the app; new ones arrive as GitHub pull requests). No analytics or telemetry about the user; the only OpenMedia-operated server is a small Worker that opens a GitHub pull request when a user shares a recipe and keeps the libraries' download counts, votes and reviews; purchases use RevenueCat.

## Pages

| Page | Description |
|------|-------------|
| [Architecture](./architecture.md) | Current components, data flow, stack, and repository layout |
| [Recipe Format](./recipe-format.md) | The declarative customization format: targets, rules, matching, versioning, trust levels |
| [Site Runtime](./site-runtime.md) | Runtime design: injection, SPA navigation, picker, snapshots, and reporting |
| [Video players](./video-players.md) | What each recipe site's mobile-web player is built with and which option lists reach it |
| [AI Assistant](./ai-assistant.md) | BYOK providers, snapshot redaction, structured generation, repair loop |
| [Approved Page Actions](./approved-page-actions.md) | Design decision and safety contract for step-by-step assistant actions on a page; not implemented |
| [Security](./security.md) | Threat model, invariants, IPC boundary, key storage, legal and store-policy risks |
| [Paywall](./paywall.md) | Pro entitlement via RevenueCat: what is free and what is Pro (page tools, collectors, recipes beyond 3, usage limits), plans, Rust-side gate, no-login restore, store setup |
| [Platform Support](./platform-support.md) | iOS and Android implementation status, desktop support, and verification limits |
| [Page recording](./page-recording.md) | Platform feasibility, privacy decisions, and the current recording-session policy model |
| [UI Design](./ui-design.md) | The floating-button interface: tone, tokens, gestures, layering, what is and is not connected |
| [Site Playbooks](./site-playbooks.md) | Per-site options for the official recipes, what every selector matched and how it was checked, what CSS cannot do, and the selector-writing rules for the in-app assistant |
| [Internationalization](./i18n.md) | 29 UI languages, message catalog, plurals, right-to-left, adding a language |
| [Accessibility](./accessibility.md) | Epilepsy protection and the dyslexia aids (reading font, text spacing, page tint): what they change in the app and on pages, and what they cannot do |
| [Profiles](./profiles.md) | Separate sets of favorites, settings, recipes, passwords and site sign-ins: what is per profile, files, switching, deleting, icons |
| [Text Snippets](./snippets.md) | Saved text with `{date}`, `{time}` and `{cursor}` variables, inserted from Page Tools or by an optional typed trigger (for example `;sig`): storage, insertion rules, switches, what a site can and cannot see |
| [QR Codes](./qr-codes.md) | Page Tools makes a QR code for the page or text and reads one from an image file; what is local, the scanned-address confirmation, and what is not built (camera, page-region scan) |
| [Dark Mode for Pages](./dark-mode.md) | Dark Reader style dark mode for sites: methods, colour settings, schedule, per-site choices, the engine, the `dark` recipe rule and the assistant |
| [Downloads](./downloads.md) | The download manager: list, segments, pause and resume, page media sniffer, batch descriptors, naming masks and rules, what a site can and cannot reach |
| [Import and the Password Vault](./import-and-passwords.md) | Bringing bookmarks, history, passwords and search from another browser's exported files; the encrypted vault, unlock window and one-tap fill |
| [Ad Blocking](./ad-blocking.md) | Bundled filter lists as WebKit content rule lists, link cleaning: engine choice, caching, limits |
| [Email tracker spike](./email-tracker-spike.md) | Why email-tracker blocking and webmail link unwrapping are not implemented without safe, measured signals |
| [Userscript Import](./userscript-import.md) | Trust boundary and design decision for bringing `.user.js` source into a personal script recipe |
| [System Links](./system-links.md) | Mail, phone and text links from a site hand off to the system app after confirmation: the three schemes, the tap rule, the switches |
| [Prior Art](./prior-art.md) | SocialLite and others: what they do, what we copy, where we differ |
| [Roadmap](./roadmap.md) | Phased build plan with exit criteria, spikes, decision log, risks |
| [Recipe Library and Sharing](./recipe-library.md) | The bundled recipes, adding and updating them, and sharing a recipe as a GitHub pull request through the Worker: flow, limits, privacy, threat model |
| [Script Policy](./script-policy.md) | The `script` rule contract: the trust tiers, the default-deny subset of JavaScript that shared and imported recipes may run (bundled recipes are reviewed instead), finding codes, conformance vectors |
| [Userscript Import](./userscript-import.md) | Importing a `.user.js` into a personal script recipe with code and scanner review |
| [Collectors](./collectors.md) | Scheduled on-device data scrapers: the format, the store, dashboards, phone widgets, the assistant contract and the shell contract |
| [Collector Playbook](./collector-playbook.md) | What the in-built assistant knows about writing collectors: grammar by example, site inspection, dashboard and widget design |
| [Data Playbook](./data-playbook.md) | What the in-built assistant knows about answering questions on collected data: what is stored, which skill answers which question, how to phrase answers, safety |
| [Development Guide](./development-guide.md) | Toolchain, commands, and conventions |
| [VM Testing](./vm-testing.md) | Driving the macOS desktop build in a Tart virtual machine without touching the host desktop: boot, input, accessibility tree, limits |
| [Slow-network testing](./slow-network-testing.md) | A loopback server that misbehaves on purpose, a Simulator recording classified frame by frame: flashes, splash and spinner overlap, failed loads; scenarios and first results |
| [Updates](./updates.md) | Desktop self-update for the Windows and Linux builds, published by `yarn updater` or GitHub Actions |
| [Store Builds](./store-builds.md) | iOS App Store and Android Google Play build, signing, and release steps |

## Quick Start

Install the prerequisites in the [Development Guide](./development-guide.md), then run `yarn install`. For mobile release builds and signing, see [Store Builds](./store-builds.md).

## AI Agent Note

If you are an AI agent modifying this repository, read [Architecture](./architecture.md) and [Security](./security.md) before making significant changes, and find the current phase in the [Roadmap](./roadmap.md). See `AGENTS.md` for the wiki-first rule and the architecture invariants.

## Documentation Philosophy

- **For contributors:** `docs/wiki/` is the source of truth; `CHANGELOG.md` records individual changes.
- **For AI agents:** names, paths, and schema fields are precise. Intent is labelled as intent.
- **Wiki sync:** edit `docs/wiki/*.md` and open a PR. `.github/workflows/sync-wiki.yml` mirrors changes to the GitHub Wiki.

## See Also

- [GitHub Wiki](https://github.com/skepjandi/openmedia/wiki)
- [CHANGELOG.md](../../CHANGELOG.md)
- [AGENTS.md](../../AGENTS.md)
