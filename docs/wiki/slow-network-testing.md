# Testing slow and failing networks

> **Status: Implemented (manual procedure, iOS Simulator only).** Android, the desktop builds, a physical device and the light theme were not run.

What the app shows while a page is slow, stalls or fails: black or white flashes, the splash and the loading spinner overlapping, a page that vanishes for a moment. A loopback server misbehaves on purpose, the Simulator is recorded, and a script sorts every frame of the recording into a class. It follows the method of the flash measurements in [Platform Support](./platform-support.md#verified-results); the pieces are now in `scripts/`.

## Pieces

| File | What it does |
|------|--------------|
| `scripts/slow-server.mjs` | Loopback server (`http://127.0.0.1:8765`). Every page is one flat colour (`#00a050`) so a frame is "the page", "the app's ink" or "something else". Logs each request with the UTC time. |
| `scripts/slow-run.sh` | Points the installed app's `library.json` at a scenario (`lastUrl`), records the Simulator, launches the app and prints the timeline. Switches preloading of favorites off so nothing else opens behind the page. |
| `scripts/frame-timeline.mjs` | Decodes a recording (ffmpeg) and prints runs of equal frames: `ink`, `paper`, `page`, `white`, `black`, `mixed`, with `+spinner` when accent pixels sit in the middle (only some frames of a turning ring are marked, so it says "seen", not for how long). Exits 1 when white or black ever shows. |

## Procedure

```bash
APPLE_DEVELOPMENT_TEAM=<team id> yarn tauri ios build -t aarch64-sim --archive-only --ci
xcrun simctl boot <device>; xcrun simctl ui <device> appearance dark
xcrun simctl install <device> src-tauri/gen/apple/build/openmedia_iOS.xcarchive/Products/Applications/OpenMedia.app
xcrun simctl launch <device> surf.openmedia; sleep 8; xcrun simctl terminate <device> surf.openmedia   # creates library.json
node scripts/slow-server.mjs &
SIM=<device> scripts/slow-run.sh ttfb4 "/ttfb?ms=4000" 15
SIM=<device> scripts/slow-run.sh dns http://nonexistent.invalid/ 20
```

The app opens the scenario as its start page, so it is the page the splash waits for. To see where a screen *ends up* after a failure, take screenshots at fixed offsets with `xcrun simctl io <device> screenshot` instead of a recording.

## Scenarios

| Path | Behaviour |
|------|-----------|
| `/ok` | Answers at once (the control) |
| `/ttfb?ms=N` | Waits N ms before sending anything |
| `/drip?ms=N` | Sends the headers at once, then the document in 20 pieces over N ms |
| `/css?ms=N`, `/script?ms=N` | Complete document; a render-blocking stylesheet or script in the head takes N ms |
| `/latepaint?ms=N` | Commits at once, a script draws the page after N ms |
| `/stall` | Sends the document without its end and never finishes |
| `/hang` | Accepts the connection and sends nothing |
| `/reset` | Cuts the connection |
| `/error?ms=N` | Answers 503 after N ms |
| `/redirect?ms=N&hops=H` | H redirects, N ms each |
| `/image?ms=N` | Paints at once; an image takes N ms |
| `/jump?ms=N&to=URL` | Loads, then navigates by script to `URL` after N ms (a failure after the shell is up) |
| `/linkslow` | A page whose only link goes to a slow one |
| `http://nonexistent.invalid/`, `http://127.0.0.1:9/` | DNS failure; a port that refuses (port 9 is also on WebKit's restricted list) |

## Reading the output

- Time zero is the first frame of the app's ink; the home screen before it is dropped.
- `ink` covers the splash, the native backdrop and the empty shell alike: a recording cannot tell them apart. Look at a frame for that.
- `simctl io recordVideo` writes a frame only when the screen changes, so a static screen shortens the recording. `slow-server.mjs` pages carry a blinking dot to keep it going; a failed load has none, so take screenshots for its end state.
- Durations are for a debug-free release build on a Simulator and carry its noise: an instant page kept the splash up between 2.3 s and 8.9 s over a dozen launches.

## First pass (2026-12-11)

iPhone 17 Simulator, iOS 27.2, release build of `main` at `49bcd944`, dark appearance, favorites preloading off unless said. Times are seconds from the first ink frame.

| Scenario | What the recording and screenshots showed |
|----------|-------------------------------------------|
| `/ttfb?ms=4000`, `/ttfb?ms=14000`, `/error`, `/redirect`, `/image` | No unthemed frame: ink until the page, then the page |
| Preloading on, `/ok` (5 runs) | The page, then 0.47 to 0.50 s of empty ink about 2.5 s after it painted, then the page again. With preloading off (3 runs): none |
| `/drip?ms=8000` | The splash lifts at 4.2 s; 6.3 s of black, the floating button on it; the page at 10.6 s |
| `/css?ms=5000` | Ink, 0.13 s of black, 2.9 s of ink, 3.4 s of light, the page |
| `/latepaint?ms=4000` and `20000` | The splash lifts at about 2.8 s, then a light (blank) page for 3.8 s and 19.9 s |
| `/stall` | Black at 8 s |
| `/hang` | Splash with the host and track for about 12 s after boot, then the logo with the spinner drawn over it; "The request timed out." about 60 s in, nothing to retry |
| `/reset`, `http://127.0.0.1:9/`, `http://nonexistent.invalid/` | Empty ink with the spinner and the floating button for as long as watched (up to 40 s); no message |
| `/jump?to=http://127.0.0.1:9/` | The page stays; a bottom banner with the system's text and "Tap to dismiss" |
