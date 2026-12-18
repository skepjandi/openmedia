# Recording a page

> **Status: Decision / no recorder shipped.** `tauri-plugin-siteview/src/recording.rs` contains a pure session-policy model only; there is no capture adapter, shell control, or playable output. This page records the platform feasibility decision for #746. A sequence of still snapshots is not a video recorder.

## Decision

Start with **iOS ReplayKit** as the first native vertical, after a prototype proves whether the app's rendered site view can be isolated from shell chrome well enough. If it records the whole app, make that limitation explicit and user-visible before implementation. Next investigate **Android MediaProjection** (also whole-app/screen, not page-specific) and **macOS ScreenCaptureKit** (best native system capture stack, but screen/window scope and screen-recording permission make it a larger, privacy-sensitive integration). Defer Windows and Linux until an OS-specific recorder can be validated and packaging/permission UX is known. Do not implement interval snapshots as video, and do not offer audio in the first vertical.

| Platform | Feasible native path | Permission and privacy | Cost / verdict |
|---|---|---|---|
| iOS | ReplayKit records the app display and can produce a playable recording. WKWebView snapshots are still images only. App-display recording may include OpenMedia shell controls, not just the page; test that boundary before committing to a page-only claim. | User-initiated recording and system recording UI; ReplayKit exposes app audio and microphone controls. Start muted/no microphone; any audio needs separate explicit opt-in and a verified source. | **Medium** for a vertical: native framework and playable output, but Swift/plugin lifecycle, app-vs-page boundary and file handoff need a device/simulator proof. Recommended first spike. |
| Android | MediaProjection can supply screen/app frames to a real encoder; PixelCopy of a WebView surface is a still-frame copy, not a recorder. Projection captures a user-selected display/app surface, not a guaranteed individual WebView. | Android's system consent flow is required; Android 14+ requires fresh consent for each projection session. Do not capture mic or playback audio by default. | **High**: foreground service/session lifecycle, consent, encoder/muxer and app-version behavior. Second after iOS. |
| macOS | ScreenCaptureKit streams display/window frames; a WKWebView snapshot is one image. ScreenCaptureKit is the viable native recording path, not a periodic snapshot loop. | Screen Recording privacy authorization/system controls apply to capture of screen/window content. Capture scope can expose shell chrome or other window contents; request the narrowest app/window scope and disclose it. System audio is a separate opt-in; no mic by default. | **High**: ScreenCaptureKit stream, permission state, window selection, encoding/finalization and Tauri child-webview composition need a running-Mac proof. Third. |
| Windows | WebView2 `CapturePreview` produces an image, not a playable stream. Windows.Graphics.Capture can provide frames from a display/window for an encoder; it is not a WebView-only API. | The Windows capture picker / system capture consent and selected target constrain screen/window capture; avoid capturing unrelated windows. Audio capture is a distinct capability and out of first scope. | **High**: no ready-made WebView2 video recorder; native WGC capture/encode integration and Windows validation. Defer. |
| Linux | WebKitGTK `get_snapshot` produces a still. XDG Desktop Portal ScreenCast plus PipeWire is the viable consented screen/window stream, not page-only capture. | Portal asks the user to select/authorize a source; compositor/portal support varies. Do not bypass the portal. Audio is not assumed. | **High**: portal/session/PipeWire integration and desktop-environment variation. Defer. |

## Privacy and local-output invariants

- Record only after a direct shell action; never expose recording controls or a recording IPC command to a site webview. A site is untrusted and must not be able to start, stop, or read a recording.
- Refuse recording whenever Incognito is active. The Rust policy model rejects it; there is no UI override or silent capture. Reconsider only with an explicit, reviewed warning/consent design that still preserves the privacy guarantee.
- Write recordings only below the app-controlled data directory (a dedicated `recordings/` subdirectory), with generated safe file names. Keep bytes on device; no upload, telemetry, or cloud destination. Sharing/export would be a separate user action and scope.
- First implementation should be video-only. Page audio, system playback audio, and microphone audio are different sources; do not imply that one captures another. Any future audio path requires a separate opt-in and platform-specific permission disclosure.
- Enforce one active session, a 30-minute maximum, and a 1 GiB output ceiling in Rust policy. Native adapters must stop/finalize the playable container on every stop path and must honor the model before writing additional data.

## Native references

- Apple [ReplayKit recorder](https://developer.apple.com/documentation/replaykit/rpscreenrecorder) and [ScreenCaptureKit](https://developer.apple.com/documentation/screencapturekit).
- Microsoft [WebView2 `CapturePreviewAsync`](https://learn.microsoft.com/en-us/dotnet/api/microsoft.web.webview2.core.corewebview2.capturepreviewasync) and [Windows screen capture](https://learn.microsoft.com/en-us/windows/apps/develop/media-authoring-processing/screen-capture).
- WebKitGTK [`WebView.get_snapshot`](https://webkitgtk.org/reference/webkit2gtk/2.39.7/method.WebView.get_snapshot.html) and the XDG [ScreenCast portal](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.ScreenCast).
- Android [`MediaProjectionManager`](https://developer.android.com/reference/android/media/projection/MediaProjectionManager), [Android 14 MediaProjection changes](https://developer.android.com/about/versions/14/behavior-changes-14#media-projection-consent), and [`PixelCopy`](https://developer.android.com/reference/android/view/PixelCopy).

## Current code and limits

The model in `src-tauri/plugins/tauri-plugin-siteview/src/recording.rs` is independent of any native API. It validates policy/state and chooses a generated path under the supplied app-data root; it does not create a file, capture frames, encode, finalize, or make playable output. The model's unit tests are not evidence of recording on any platform. No platform adapter or user-visible feature is claimed.
