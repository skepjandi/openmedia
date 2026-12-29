# Dark Mode for Pages

> **Status: Implemented, not device-verified.** Rust, the settings screen and the page engine are covered by unit tests and by runs of the engine against local HTML fixtures; nothing has been looked at on a real iOS or Android page yet.

> **Pro.** Dark pages need Pro on iOS, Android and macOS ([Paywall](./paywall.md)). Without it the page state reports dark mode off; the saved choices are kept and apply again with Pro. Windows and Linux are fully free.

**App theme** (Settings, Light / Dark / System) themes OpenMedia's own screens and nothing on a page. How pages look is the **Dark pages** feature: Settings → Dark pages for every site, a per-site choice in Page Tools → *This site*, and a button in the floating button's fan. A site with no dark stylesheet stays white until Dark mode paints it. Pages see the device's own light or dark setting as `prefers-color-scheme` (on iOS and Android the app no longer overrides it; on macOS the window's appearance is the page's, which the view cannot separate). The engine is the feature set of the Dark Reader extension, reimplemented for the page script: original code, with Dark Reader (MIT) as prior art for the approach.

Everything is off until chosen, nothing leaves the device, and the reader can switch it off globally and per site ([invariant 10](../../AGENTS.md)).

## What the reader can set

| Group | Choice | Stored as (`library.json`, `darkMode`) |
|-------|--------|----------------------------------------|
| | Dark mode for pages | `enabled: bool` |
| Method | Dynamic, Filter, Filter+, Static | `method: "dynamic" \| "filter" \| "filterplus" \| "static"` |
| Colour | Brightness 50–150 %, Contrast 50–150 %, Sepia 0–100 %, Grayscale 0–100 % | `brightness`, `contrast`, `sepia`, `grayscale` |
| Colour | Dark scheme: background and text colour, with presets (Default, Black, Graphite, Midnight, Warm) | `background`, `text` (`#rrggbb`) |
| When | Always, follow the device's light/dark setting, or between two times (wraps midnight) | `schedule: { kind: "always" \| "system" \| "time", from, to }` |
| Pages | Skip pages that are already dark | `skipDarkPages` (default on) |
| Pages | Dark form controls and scrollbars (`color-scheme: dark`) | `systemControls` (default on) |
| Pages | Themed scrollbars and text selection | `scrollbars` (default on) |
| Pages | Adapt images (icons and logos, large diagrams on white) | `images` (default on) |
| Pages | Text stroke 0–1 px in 0.1 steps | `textStroke` (tenths of a pixel, 0 to 10) |
| Per site | Follow settings, Always on, Off, and a method of its own | `darkSites: { "<registrable domain>": { mode?, method? } }` |

A file saved before this existed has none of these keys and loads with the defaults above; no migration. `set_dark_mode(darkMode)` validates (ranges, `#rrggbb`, `HH:MM`; serde rejects an unknown method or mode) and saves; `set_site_dark_mode(site, dark)` saves one site's entry (an entry with neither field removes it). Both hand the open pages a recompiled script, as `set_accessibility` does, so a change shows without a reload. Dark mode applies in normal and incognito mode alike.

## Where the reader turns it on

Three layers, the last one winning:

1. **General** (Settings → Dark mode): every choice above, the default for every site.
2. **Specific** (Settings → Favorites, the expanded favorite's **Dark mode** row, which opens its own page `Dark mode: <name>`): the same controls as general (on/off for this site, method, brightness, contrast, sepia, grayscale, text stroke, scheme colours, schedule, skip dark pages, dark controls, scrollbars, images), each one either following general or overriding it. A control the site overrides shows a dot and a *Follow general* button that clears only that field; *Reset all to general* clears the site's entry. Stored as `darkSites[<registrable domain>]`, every field optional (`mode`, `method`, `brightness`, `contrast`, `sepia`, `grayscale`, `background`, `text`, `schedule` as a whole, `skipDarkPages`, `systemControls`, `scrollbars`, `images`, `textStroke`); the page engine overlays the entry on the general config (`effectiveConfig`), so a missing field follows general.
3. **The floating button:** a moon button in the fan, after Incognito and the video controls switch. A tap turns dark mode on or off for the page in view and overrides what the favorite says (it writes that site's specific `mode`; with no page open it flips the general `enabled`). Holding it opens that favorite's *Dark mode* page when the page is a favorite, and the general page otherwise.

## Grayscale look

A separate switch from dark mode, for black-and-white pages with or without a dark scheme. Settings → Grayscale (a row under Dark pages) sets the general switch and its schedule; Page Tools → *This site* sets a site's own choice (Follow general, On, Off). Stored in `library.json` as `grayscale: { enabled, schedule }` (`schedule` has the same kinds as dark mode) and `grayscaleSites: { "<registrable domain>": "on" | "off" }`; a site without an entry follows the general switch. Everything is off until chosen.

`src-tauri/src/grayscale/page.js` sets `--openmedia-grayscale: grayscale(1)` on `html` and a zero-specificity `:where(html){filter:var(--openmedia-grayscale)!important}` in the top frame; dark mode's Filter methods append `var(--openmedia-grayscale,)` to their own root filter, so the two compose instead of replacing each other. A site's choice `on` forces it, ignoring the schedule, as a dark `on` does; `off` is never grayscale; otherwise it applies when the general switch is on and the schedule matches (`system` follows the device's dark appearance, `time` is a window that may wrap past midnight, `always` is always). A `time` schedule is re-checked every 30 seconds; a `system` schedule when the device's appearance changes. Changes reach open pages without a reload (`set_grayscale`, `set_site_grayscale`).

### A soft step in usage limits

A site's usage reminder (Settings → Usage, the limit editor) has an optional *Turn the site grey* choice, stored as `grayscaleOnWarn` on the site's usage policy (an older policy without it reads as off). Once the day's usage for the site reaches the reminder, the shell sends the set of such sites to `set_usage_grayscale`; the app keeps them and the top-frame grayscale script is told, through `document.__openmediaGrayscaleUsage(true|false)`, whether this very page is one of them. It closes nothing and reloads nothing: the toggle is an `eval` on the open page, and later navigations pick the set up from the composed script. The reader's own choice for the site wins: a site set to `off` is never grey because of usage. The step needs Pro like the rest of usage limits, and only applies to pages the shell counts (`src/features/stats/tracker.ts`).

## The methods

- **Dynamic** (default). The engine reads the page's stylesheets and writes an override sheet next to each one that holds only the colour declarations, recoloured. Light backgrounds scale down to the scheme background, dark text becomes light, grey takes the scheme's hue, blue links stay readable, borders go to mid tones. Brightness, contrast, sepia and grayscale are applied to every colour it writes. Photos are never touched.
- **Filter.** `filter: invert(1) hue-rotate(180deg)` on the page with pictures, video and canvases inverted back. Works on anything, at the cost of colours that are only approximate and of a filtered root (fixed elements behave slightly differently).
- **Filter+.** Filter, with the page background painted so that white lands on exactly the chosen dark background.
- **Static.** No stylesheet reading: every element except pictures, video, canvases, SVG and frames gets the scheme's background, text and border colour, form controls a slightly lighter one, and links a readable blue, all `!important` and with one id of added specificity so a page's own `!important` utility classes lose. Light on CPU; for pages the dynamic method makes sluggish. What shows a state by its own paint keeps it, with everything inside: native checkboxes, radios, sliders, `progress` and `meter`, ARIA `progressbar`/`slider`, and anything marked `aria-selected`, `aria-pressed`, `aria-checked` or `aria-current`; so do empty `div`/`span`/`i` boxes (a dot, a bar's fill, a drawn icon). It still flattens the rest of the page: coloured buttons and badges lose their paint, a switch drawn in CSS without ARIA has the same track colour on and off (its knob still moves), and an icon drawn as a dark SVG fill stays dark.

## How the dynamic engine works

`src-tauri/src/dark_mode/page.js` is a function expression called with a JSON config, appended to the document-start script after the recipe, accessibility, feed player and video controls scripts, in every frame. It has no IPC, event or capability, so a site gains nothing it could not do already.

1. **Early paint.** As soon as `<html>` exists, a base style sets the scheme background and `color-scheme: dark`, so there is no white flash.
2. **Stylesheets.** For every readable sheet (`document.styleSheets`, adopted sheets, open shadow roots, `@import`s, and rules nested in `@media`, `@supports`, `@layer`, `@container` and CSS nesting) it writes an override sheet right after the original, so the cascade order is unchanged. A sheet the page cannot read (cross-origin) is fetched again by address, like the page did, parsed in a detached sheet and rewritten; if the fetch is refused it is left alone.
3. **Properties rewritten.** `color`, `background*` (gradient colours; `url()` images go to image analysis), `border*`, `outline-color`, `box-shadow`, `text-shadow`, `text-decoration-color`, `caret-color`, `column-rule-color`, `fill`, `stroke`, `stop-color`, `-webkit-text-fill-color`, `scrollbar-color`, `accent-color` and the like.
4. **Custom properties.** A variable that holds a colour gets three variants (`--om-bg--name`, `--om-text--name`, `--om-border--name`) and each `var(--name)` in a colour property reads the variant that fits the property. `light-dark(a, b)` is read as its first argument `a` and recoloured like any colour, so a page that keeps parts of itself on `color-scheme: light` and the rest on `dark` (the engine sets `dark` on the root) comes out with one palette, not the page's own white in one place and its own black in another.
5. **Inline styles.** Not rewritten in place: the element gets a `data-om-i` mark and the override lives in a sheet of its own, so the page's own scripts still read the style they wrote. The same sheet carries the colours HTML keeps in attributes (`bgcolor` on any element, a `<font>`'s `color`, a `<body>`'s `text`), which are in no stylesheet; they are written at zero specificity, as the browser ranks them, so a rule of the page still wins over them.
6. **Changes.** A `MutationObserver` and patches of `CSSStyleSheet.insertRule`, `deleteRule`, `replace`, `replaceSync` and `adoptedStyleSheets` re-process what a page adds later (CSS-in-JS, lazy sheets, shadow roots), debounced.
7. **Already-dark pages.** Once the document has loaded the engine reads the page's own background and text colour with its sheets off; a dark page is left alone. A site set to Always on skips this check.
8. **Images.** Where the pixels are readable (same origin, `data:`, or CORS), a dark, mostly transparent, grey image (an icon or logo) is inverted and a large, mostly white, opaque, grey one (a diagram) is inverted and hue-rotated back; everything else is left as is. Pictures whose pixels the page cannot read are not touched.

Recipe CSS (`style[data-openmedia]`) is never rewritten: it is the reader's own choice.

## Which setting wins

User's per-site entry (`darkSites`, longest registrable-domain match) → recipe `dark` rule → global settings. `mode: "on"` forces the engine on regardless of `enabled` and the schedule and skips the dark-page check; `mode: "off"` forces it off. The schedule `system` follows `prefers-color-scheme` as the page sees it, which is the device's setting.

## Recipes and the assistant

Site knowledge lives in recipes, never in the engine ([invariant 5](../../AGENTS.md)). A recipe can carry a `dark` rule:

```json
{ "id": "dark-fix", "label": "Dark mode fixes", "type": "dark",
  "mode": "off", "method": "filter", "invert": ["img.logo", "svg.chart"] }
```

| Field | Notes |
|-------|-------|
| `mode` | `"on"` or `"off"`: force the engine on (a site it should always theme) or off (a site with a good dark theme of its own, or one the engine breaks). |
| `method` | `dynamic`, `filter`, `filterplus` or `static`: the method this site needs. |
| `invert` | Up to 20 selectors, each through the usual selector validator. Elements whose light and dark are flipped: logos and icons drawn dark on transparent, charts. Used by the dynamic and static methods only; the filter methods have already inverted the page. Never for photos. |

At least one of the three is required. The rule is declarative (enums and validated selectors), so it may be shared, imported and bundled; it needs no script policy. The compiled recipe script sets `document[Symbol.for("openmedia.darkFixes")]` for the rules that apply on the page and the engine reads it; with no applying rule the symbol is removed so a switched-off option takes effect on the next run. An older app that does not know `dark` refuses a recipe that has one, as it refuses any unknown rule type.

The in-app assistant knows the dark mode: the system prompt describes the methods, the settings it cannot change, and when to write a `dark` rule (a logo that vanishes, an image inverted wrongly, a page that is already dark, a page the dynamic method cannot theme) or an ordinary `css` rule for a single element. A `dark` rule has no count to preview; the review shows its mode, method and selectors.

## Files

| File | Role |
|------|------|
| `src-tauri/src/dark_mode/mod.rs` | `DarkMode`, `DarkMethod`, `DarkSchedule`, `SiteDark`; validation; builds the config; unit tests |
| `src-tauri/src/grayscale/{mod.rs,page.js}` | The grayscale look: settings, per-site choices, the top-frame script |
| `src-tauri/src/dark_mode/page.js` | The engine: colour pipeline, stylesheet rewriting, observers, image analysis, filter and static methods, schedule, teardown |
| `src-tauri/src/library.rs` | `dark_mode` and `dark_sites` in `AppState` and `LibraryData` |
| `src-tauri/src/commands.rs` | `set_dark_mode`, `set_site_dark_mode`, `script_for` |
| `src-tauri/src/recipes/{schema,compile}.rs` | The `dark` rule and `darkFixes` |
| `src-tauri/src/ai/{patch,prompt,agent}.rs` | The assistant's dark rule |
| `src/features/settings/DarkModeScreen.tsx` | The settings screen |
| `src/features/settings/FavoritesSection.tsx` | The per-site choice |
| `src/shared/darkEngine.test.ts` | Colour maths, rewriting, schedule, image classification, teardown |

## Limits

- A stylesheet the page cannot read and the fetch cannot get (no CORS) stays light; the engine's base colours keep the page usable and the Filter methods cover it.
- A page whose Content-Security-Policy has a `style-src` without `'unsafe-inline'` refuses the engine's `<style>` elements, so it stays as the site made it (seen on `html.duckduckgo.com/html/` in headless WebKit; Chromium applies the same rule). Not measured inside the app.
- Colours set by script on every frame (canvas drawing, WebGL, a chart library drawing to a canvas) are not recoloured.
- Images whose pixels cannot be read are left as they are.
- Filter methods filter the page root, which changes how `position: fixed` elements behave on some pages. The grayscale look does the same while it is on.
- Sunrise and sunset schedules are not offered (they need a location); a time window is.
- Dark Reader's per-site fix database is not copied: fixes are recipes.

## Not verified

Measured by loading real pages in headless WebKit and Chromium on macOS with the engine injected at document start and sampling 140 points per page for light, pitch-black and low-contrast spots: `linkedin.com/login`, Wikipedia, Hacker News, Stack Overflow, DuckDuckGo's HTML page, and `example.com`, GitHub's login and MDN (which are already dark on that machine and must stay untouched). Nothing was measured inside the app on iOS, Android or macOS, nor on a signed-in LinkedIn feed (it needs a login the check cannot make); the app's own web views may differ from both engines.

On-device rendering on iOS and Android; real sites with heavy CSS-in-JS (the engine is tested on local fixtures); the cost on a long, complex page on a phone. The grayscale look on real pages, and its composition with dark mode's Filter methods.

## See Also

[Accessibility](./accessibility.md) · [Site Runtime](./site-runtime.md) · [Recipe Format](./recipe-format.md) · [AI Assistant](./ai-assistant.md) · [Prior Art](./prior-art.md)
