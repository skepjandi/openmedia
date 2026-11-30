# Updates

> **Status: Implemented, with verification limits.** `latest.json` assembly and platform naming are unit-tested. A real publish to GitHub and the updater installing a signed Windows or Linux build were not exercised on hardware.

Only the Windows and Linux desktop builds update themselves. iOS, Android and the Mac App Store build are updated by their store, which forbids an app replacing itself; they are compiled without the `self-update` Cargo feature and show no Updates section. There is no over-the-air channel for the web layer: any change ships as a new app version.

| | |
|---|---|
| Mechanism | `tauri-plugin-updater` behind the `self-update` feature (`src-tauri/src/self_update.rs`) |
| Trust | Minisign; the public key is in `src-tauri/tauri.updater.conf.json` |
| Hosted at | The repository's latest release: `latest.json` + installers |
| Applies | On the user's tap in Settings → Updates (`UpdatesSection.tsx`), then the app restarts |

The commands (`app_info`, `app_update_check`, `app_update_install`) are shell-only app commands; none takes a URL or a key, and the plugin's own JS commands carry no capability.

## Publishing

```bash
yarn updater keygen --github   # once; see Keys
yarn updater app               # on Windows or Linux: build the installer, upload, refresh latest.json
yarn updater manifest          # rebuild latest.json from the release's signed installers
yarn updater app --dry-run     # build and sign into release/updater/, publish nothing
```

Needs the GitHub CLI logged in (`gh auth login`). The repository is `repository` in `src-tauri/Cargo.toml` (also what the app downloads from, at compile time) or `UPDATER_REPO`.

`yarn updater app` builds for the machine it runs on and refuses macOS and mobile targets (`--target <triple>` for another Windows or Linux Rust target). Installers are named `OpenMedia_<version>_<platform>.<ext>` (`windows-x86_64.exe`, `linux-x86_64.AppImage`); on Linux the `.deb` is uploaded beside the AppImage and is not part of `latest.json`. `latest.json` is rebuilt from every signed installer on the release, so builds from several machines accumulate. The notes the updater shows come from `--notes "…"`, else from the commits since the previous tag.

A release needs the version bumped in `tauri.conf.json` first (the updater compares versions). `yarn release github` tags it and lets CI build both platforms. The Windows installer is not code-signed, so SmartScreen may warn on first install.

## Keys

`yarn updater keygen` makes the Minisign key in `~/.openmedia/updater/` (`OPENMEDIA_UPDATER_KEY_DIR` to move it), writes the public half into `src-tauri/tauri.updater.conf.json` and refuses to overwrite an existing key. `--github` also stores the private half as the repository secret `TAURI_SIGNING_PRIVATE_KEY` (and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` if it has one).

- **Losing the key** means no installed app accepts another update: every installed app trusts only the public key it was built with. Back the folder up.
- **Rotating** (`--force`) needs a manual reinstall by every user.
- The private key is never committed (`*.key` is gitignored).

## GitHub Actions

`.github/workflows/release.yml` runs on a `v*` tag: `yarn updater app --no-manifest` on Windows and Ubuntu, then `yarn updater manifest` and the release notes; the `v<version>` release is marked latest. Secrets: `TAURI_SIGNING_PRIVATE_KEY`, its password if any, and `OPENMEDIA_SHARE_URL` for the desktop build (read by `build.rs`). There is no macOS job. CI's `desktop-build` job (`ci.yml`) compile-checks the crate on Windows and Linux for pull requests.

## Requirements on the repository

The app downloads without credentials, so the release assets must be public. If a fork is private every check returns "Could not check for updates."; point `repository` in `Cargo.toml` and the endpoint in `tauri.updater.conf.json` at a public releases repository (a test keeps those two in step).

## Privacy

A check is a plain `GET` to github.com: no identifier, no cookie, nothing about the user or their browsing; GitHub sees the IP address, as for any download (invariant 1, destination (d)). Checks only happen when the user taps "Check for updates", and the install always waits for a tap.

## Verification

- `yarn vitest run scripts`: `latest.json` assembly, platform names, and that the updater endpoint matches `Cargo.toml`'s repository.
- Not verified: a real publish to GitHub; `yarn updater app` on Windows or Linux and the updater installing the result.
