# Accessibility

> **Status: Implemented, not device-verified.** Reduced-motion shell styles and page styles respond to the webview's `prefers-reduced-motion` media feature; forced-colour shell tokens use the browser's `forced-colors` feature where available. No real iOS or Android page has been checked.

Settings → Accessibility holds three groups. The first two are choices that change what the app and every page look like; the third is the touch aids that were already there.

| Group | Choice | Stored as (`library.json`, `accessibility`) |
|-------|--------|---------------------------------------------|
| | Epilepsy protection | `epilepsyProtection: bool` |
| Dyslexia | Reading font: Default, OpenDyslexic, Atkinson Hyperlegible | `font: "off" \| "opendyslexic" \| "hyperlegible"` |
| Dyslexia | Wider text spacing | `spacing: bool` |
| Dyslexia | Page tint: Off, Cream, Mint, Blue | `tint: "off" \| "cream" \| "mint" \| "blue"` |
| Touch | Floating back button, bottom margin | `backButton`, `bottomMargin` (top level of the file, unchanged) |

Everything is off until chosen. A file saved before this existed has no `accessibility` key and loads with everything off; no migration. `set_accessibility(accessibility)` saves the whole object and, as a recipe switch does, hands the open pages a recompiled script. `serde` rejects an unknown font or tint, so the command is its own validation.

## System preferences

The shell already removes its decorative animations when the webview reports `prefers-reduced-motion: reduce`; injected page CSS now applies the same short-duration, single-iteration treatment in every frame and responds live to preference changes. This is intentionally only motion reduction: it does not stop autoplaying video, freeze GIFs, or detect flashing. Those stronger interventions remain the separately switchable Epilepsy protection setting. Neither behavior overrides the site's native media-query response, and both are reversible by changing the OS preference or the app setting.

With every manual choice off, the script still installs its OS-controlled reduced-motion rule and otherwise removes what an earlier run left on an already-open page (`document[Symbol.for("openmedia.accessibility")]` is the teardown). Manual settings and OS media preferences are reversible; switching a manual choice off re-runs the script. On a view the plugin has to rebuild instead of patch, the page reloads, as it does for a recipe switch.

The shell and injected pages use the browser media features [`prefers-reduced-motion`](https://developer.mozilla.org/en-US/docs/Web/CSS/@media/prefers-reduced-motion) and [`forced-colors`](https://developer.mozilla.org/en-US/docs/Web/CSS/@media/forced-colors). MDN marks reduced-motion widely available and forced-colors as supported across many browser versions; this does not establish that every OpenMedia webview/OS pairing exposes the feature.

The shell uses `forced-colors: active` system colors for its main color tokens, borders and focus indicators where that media feature is supported. Browsers/webviews that do not expose these media features cannot follow them. Contrast preferences (`prefers-contrast`) are not used as a separate switch: support and interpretation differ among engines, and forced colors is the usable high-contrast signal on supporting platforms. OS/browser media preferences apply across sites; OpenMedia does not offer per-site overrides for them. The manual accessibility choices are app-wide.

No platform matrix or manual platform verification is claimed here: mobile and desktop webviews may differ in support and timing. In particular, Android's late script fallback can miss page startup behavior; no preference change can make page-authored canvas/video effects accessible.

## Epilepsy protection

What it does, in the app and in every frame:

- Every CSS animation and transition duration becomes 1 ms, delays 0, animations play once, smooth scrolling off. Not `animation: none`: an element that fades in from `opacity: 0` would never appear.
- A `<video>` that starts playing without the reader's own tap or key press is paused (`navigator.userActivation.isActive` is false). A play the reader starts, with the page's button or the native controls, is inside that window and runs. A page that restarts a video after each pause is given up on after 20 tries. A browser without `userActivation` leaves video alone.
- An `<img>` whose address ends in `.gif` (or a `data:image/gif`) is replaced by its first frame on a canvas of the same size; the image stays in the page, hidden.
- SVG SMIL animation is paused and `<marquee>` stopped, once the document has loaded.

What it cannot do: detect flashing inside a video the reader starts, find animation drawn by a page's own JavaScript, canvas or WebGL, or stop animated WebP/APNG or CSS background GIFs. It lowers the risk; it is not a guarantee, and the Settings text says so.

## Dyslexia

- **Reading font.** OpenDyslexic (Regular) and Atkinson Hyperlegible (Regular, Bold), both SIL OFL 1.1; the licence texts sit beside the files in `src-tauri/src/accessibility/fonts/`. The files hold the Latin letters only, so other scripts keep the page's own font. The same files serve the app (`@font-face`, bundled by Vite) and the pages (`include_bytes!`, base64 in the injected config). On a page they are registered with `new FontFace(family, arrayBuffer)` and `document.fonts.add`, not a `data:` URL, because a page's `font-src` policy can block the second and does not apply to the first. The rule is `font-family: "OpenMedia Reading", sans-serif !important` on every element except those that draw with an icon font or a fixed-width face (`i`, `svg`, `code`, `pre`, `kbd`, `samp`, `.fa`, `fa-*`, and classes containing `icon`, `material` or `glyph`). Text directly inside an excluded element keeps the page's font.
- **Wider text spacing.** The WCAG 1.4.12 values: letter spacing 0.12em, word spacing 0.16em, line height 1.5 on paragraphs, list items, quotes and table cells. Paragraph spacing is not changed, because margins break layouts. In the app the spacing is gentler (0.05em / 0.12em).
- **Page tint.** A fixed, click-through `html::after` layer, `mix-blend-mode: multiply`, in the top frame only. Cream, mint and blue at 50%.

Cost: OpenDyslexic adds about 115 kB to the binary and to the script handed to every frame while it is chosen; Atkinson about 35 kB.

## Reader mode

The Page Tools Reader view reuses the bundled OpenDyslexic and Atkinson Hyperlegible fonts and
the selected page tint. Its font choice defaults to the Accessibility setting but can be changed
for the current reading view; text size and the light, sepia and dark reader themes are local to
that view and are discarded when it closes.

## Keyboard and focus in the app

- **Dialogs and sheets.** Every dialog the app draws (pickers, the command palette, filters, folder and tile pickers, the page-download and tech panels, page tools, onboarding) runs `useModalFocus` (`src/shared/useModalFocus.ts`). On open it moves focus to the first control; Tab and Shift+Tab stay inside the dialog; the page behind it is made `inert`; on close focus returns to the element that had it. The Picker's close button is 44 px.
- **Tabs and radio groups.** Each group has one tab stop, on the selected item. Arrow keys move focus and select, Home and End jump to the first and last item; in right-to-left layout the horizontal arrows swap. Disabled and locked items are skipped (`src/shared/roving.ts`).

Not device-verified: VoiceOver and TalkBack announcements of these behaviors.

## Files

| File | Role |
|------|------|
| `src-tauri/src/accessibility/mod.rs` | `Accessibility`, `ReadingFont`, `Tint`; builds the CSS and the config; unit tests |
| `src-tauri/src/accessibility/page.js` | Runs in the page: styles, fonts, autoplay guard, GIF stills, teardown |
| `src-tauri/src/accessibility/fonts/` | Font files and their licences |
| `src-tauri/src/library.rs` | `accessibility` in `AppState` and `LibraryData`, `set_accessibility` |
| `src-tauri/src/commands.rs` | `set_accessibility` command, `script_for` |
| `src/features/settings/AccessibilitySection.tsx` | The Settings section |
| `src/shared/accessibility.ts` | `<html>` attributes for the app's own screens |

## Tests

`accessibility/mod.rs` has unit tests for the CSS and config it builds. `src/shared/accessibilityPage.test.ts` runs `page.js` itself against a jsdom document with stand-ins for `FontFace`, `canvas`, `navigator.userActivation` and SVG/marquee methods: styles and top-frame-only styles, the autoplay guard (reader's own play allowed, the 20-pause limit, a browser without `userActivation`), GIF stills (data and `?query` addresses, late loads, undrawable images, no change to non-GIFs), SVG and marquee stop, font registration and a font that cannot be decoded, and teardown with every option off. There is no test of a real page, real layout, a real animated GIF or a real autoplaying video; see [Testing the injected page scripts](./development-guide.md#testing-the-injected-page-scripts) for what the harness cannot exercise.

## Not verified

On-device rendering on iOS and Android; real pages (icon fonts that do not match the exclusion list, sites whose layout breaks at 0.12em letter spacing); a flashing video; Android views whose scripts are installed through the `onPageStarted` fallback, where the script may run after the page's own.

## See Also

[UI Design](./ui-design.md#settings) · [Internationalization](./i18n.md) · [Security](./security.md)
