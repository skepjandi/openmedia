# Changelog

All notable changes to OpenMedia are documented here.

> **Format**: loosely based on [Keep a Changelog](https://keepachangelog.com/), grouped by date descending. Each entry references the originating PR (when available) and names the area from the conventional-commit prefix.
>
> **Wiki**: the [GitHub Wiki](https://github.com/skepjandi/openmedia/wiki) is the public-facing main wiki — architecture, recipe format, AI pipeline, security model, roadmap. Source-controlled editing surface is `docs/wiki/` in this repo; CI (`.github/workflows/sync-wiki.yml`) mirrors it to the GitHub Wiki on every merge to `main`. New single-PR changes belong here, not as new wiki pages.

### fix(web): a page that fails, or that you decline, always has a way back

**Area:** `fix(web)`, `fix(ios)`, `fix(usage)`

**Change:** Retry and Reload load the page that failed instead of doing nothing, the error names that site, and Back returns to the page you were on. Cancelling the HTTP warning takes you back too, or says the page was not opened and offers to open it anyway. A site your focus session does not allow shows the focus screen instead of an error, and opens once the session ends. Documented in [Platform support](docs/wiki/platform-support.md).

**PR:** n/a (issues #993, #1017, #1021)

### fix(ios): screens stay above the keyboard and follow the system text size

**Area:** `fix(ios)`

**Change:** Opening the keyboard no longer pushes a screen's title under the clock, and the page behind no longer shows through the keys. OpenMedia's own screens follow the system text size, up to 150%; sites keep their own size.

**PR:** n/a (issues #1006, #1018)

### fix(fab): Settings and the page tools are reachable on a phone held sideways

**Area:** `fix(fab)`, `fix(sheet)`

**Change:** Settings stays visible in the floating button's menu, and arrows show when there are more buttons than fit and scroll to them. In landscape, the address bar's input types and page tools fit above the keyboard.

**PR:** n/a (issues #1022, #1023)

### fix(paywall): the free plan says its limits in time and never as a code

**Area:** `fix(paywall)`, `fix(onboarding)`, `fix(library)`, `fix(usage)`

**Change:** Usage opens on the free plan again; only its limits need Pro. Adding a recipe past the free limit opens the Pro screen instead of showing `pro-required`, and closing it returns to the recipe. Every site picked during setup becomes a favorite, and setup names the recipes that need Pro. The element picker says up front when a new rule needs Pro and keeps the selection when the Pro screen closes.

**PR:** n/a (issues #994, #995, #998, #1002)

### fix(picker): new rules show at once, and Larger is only suggested when it works

**Area:** `fix(picker)`

**Change:** A rule made with the element picker appears in Settings, Recipes without a restart. The picker suggests Larger only when it can be used, and otherwise says the element cannot be picked.

**PR:** n/a (issues #997, #1004)

### fix(video): the controls panel works with screen readers and leaves the site's Play button alone

**Area:** `fix(video)`, `fix(a11y)`

**Change:** The panel's buttons and sliders have names in your language, roles and states, and work from the keyboard. A site's own Play button over a video that has not loaded yet starts it again, and a panel that cannot play a video gets out of the way. In WebKit, the panel's own Play no longer stalls a video that had not started loading. Documented in [Site runtime](docs/wiki/site-runtime.md).

**PR:** n/a (issues #1003, #1016)

### fix(snippets): a snippet goes into the field you used last

**Area:** `fix(snippets)`

**Change:** Inserting a snippet works after the keyboard has been closed. On pages that cannot take snippets, the app says so. Documented in [Snippets](docs/wiki/snippets.md) and [Security](docs/wiki/security.md).

**PR:** n/a (issue #1019)

### fix(reader): links open from Reader and saved pages

**Area:** `fix(reader)`

**Change:** Links in Reader and in saved pages open their page. Links the app cannot open show as plain text.

**PR:** n/a (issue #996)

### fix(collectors): no "Was null", and times read as dates

**Area:** `fix(collectors)`

**Change:** Rankings no longer show an empty earlier value or change. Fields can have the type `date` (Unix milliseconds), shown in your language and time zone; the earthquake collector uses it. The item button reads "Open web page". Documented in the [Collector playbook](docs/wiki/collector-playbook.md).

**PR:** n/a (issue #1005)

### fix(a11y): warnings have their colors back, and text reads in the light theme

**Area:** `fix(a11y)`, `fix(shell)`

**Change:** Warnings and errors were drawn in the normal text color because their color names did not exist. Secondary, accent and warning text now meets WCAG AA (4.5:1) in both themes, and dark-theme panels on iPhone stay readable over light pages. Tests fail on an undefined color name or a pair below 4.5:1.

**PR:** n/a (issues #999, #1000)

### fix(copy): out-of-date and misleading messages

**Area:** `fix(copy)`

**Change:** Chat no longer mentions Pro, My details says when a page is not secure, and cancelling the device check is no longer reported as a failure. The maintainer notes of a recipe are behind their own fold.

**PR:** n/a (issue #1001)

### test(rust): the Rust tests pass on Windows

**Area:** `test(rust)`

**Change:** A Windows checkout keeps LF line ends (`.gitattributes`), a test path is absolute on Windows too, and CI runs the Rust tests on Windows.

**PR:** n/a (issue #1020)

### fix(android): no black screen after the spinner

**Area:** `fix(android)`

**Change:** A page that had finished loading but not yet drawn (a site that renders with script) lost its spinner and showed the app's dark backdrop until its first paint, up to 10 s. The spinner now stays until the page paints; the same applies on iOS and desktop, which shared the check (`pageShowing`). Stop ends the spinner at once and offers Retry. Documented in [Platform support](docs/wiki/platform-support.md). Not run on a device or emulator.

**PR:** n/a

### fix(android): changing the app icon no longer closes the app

**Area:** `fix(android)`

**Change:** On Android, picking another app icon closed the app within seconds, while the user was still in Settings. The home-screen icon now changes when the user leaves the app, which then starts fresh the next time it is opened.

**PR:** n/a

### feat(ai): Moonshot (Kimi) and MiniMax presets

**Area:** `feat(ai)`

**Change:** Settings offers Moonshot (Kimi) and MiniMax by name with their OpenAI-compatible endpoints; paste a key as for any other provider. Cloudflare Workers AI stays a Custom provider because its URL carries the account id. Documented in [AI assistant](docs/wiki/ai-assistant.md).

**PR:** n/a

### feat(paywall): ad and tracker blocking is free again

**Area:** `feat(paywall)`

**Change:** Ad and tracker blocking (the switch, categories, cookie notices, popups, your own filters, the native content-blocker lists and link cleaning) needs no Pro on any platform. The Pro page tools are dark pages, the color picker and the technology detector. The paywall sheet, the wiki ([Paywall](docs/wiki/paywall.md), [Ad blocking](docs/wiki/ad-blocking.md)) and the landing page show the new split.

**PR:** n/a

### feat(paywall): AI is free for everyone; big tools, collectors and more than three recipes are Pro

**Area:** `feat(paywall)`

**Change:** Every AI feature is open to every user, with any provider: nothing in the assistant, hub builder, repair, translation, rewrite, subtitles or PDF questions asks for Pro now (collector authoring and the collector data chat stay Pro because collectors are). On iOS, Android and macOS, dark pages, ad and tracker blocking, the color picker, the technology detector and all collectors, library ones included, now need Pro; a free profile keeps its saved settings and they apply again with Pro. The free plan keeps three installed recipes (`FREE_RECIPES`), checked on every install while holding the install lock; a backup that would pass the cap is refused before anything is written. New provider sign-ins: OpenRouter and Hugging Face (browser sign-in), Sign in with ChatGPT where OpenAI allows it, and many more API-key presets. Windows and Linux stay fully free.

**PR:** n/a

### feat(settings): Pro users can change the app icon

**Area:** `feat(settings)`

**Change:** Settings, General has an App icon picker on iOS and Android with eight alternative icons (Midnight, Neon, Gold, Sunset, Forest, Grape, Rose, Graphite) next to the default. The alternatives are Pro: a free user who taps one sees the purchase page, and going back to the default icon is always free. On iOS the icons are alternate icons of the asset catalog; on Android the launcher entry is an `activity-alias` per icon. A new Rust-only plugin, `tauri-plugin-app-icon`, does the switch after `set_app_icon` has checked the name and the plan. `scripts/app-icons.mjs` renders the icons from `assets/app-icons.json`.

**PR:** n/a

### fix(windows): no light line along the edge of the title bar

**Area:** `fix(windows)`

**Change:** On Windows the window's own frame strip, drawn light and shimmering, showed above the title bar. The window is now frameless without a system shadow, so the title bar reaches the window's edge. The window has no drop shadow or rounded corners from Windows 11 any more.

**PR:** n/a

### fix(recipes): the phone sites, checked signed in

**Area:** `fix(recipes)`

**Change:** Facebook: ads, Stories, the Reels row, People you may know and the Open app bar in the signed-in phone feed can be hidden; Hide reaction counts no longer hides the Like button; Only show people and Pages I follow no longer reloads the page over and over, and hides suggestions instead. Instagram: ads are hidden, and the photo and profile picture settings work in the feed again. Open App buttons are gone from YouTube Music and TikTok, and the Turbo and Bits buttons from Twitch. New or wider switches: channel posts and view counts on YouTube Home, Who to follow and Share on X, recommended rows on Twitch, Explore on YouTube Music. Installed recipes get this through the library's update button.

**PR:** n/a

### fix(blocking): rebuild the block lists after the adblock update

**Area:** `fix(blocking)`

**Change:** The lists' ids still carried the old converter version, so an iPhone or Mac that already had compiled lists would have kept them without the new pop-up rules. They are rebuilt once after this update.

**PR:** n/a

### build(deps): dependency updates, and pop-up rules from the filter lists

**Area:** `build(deps)`

**Change:** Fourteen dependency updates together: adblock 0.14, all `oxc` crates 0.164, serde_json, plist, jni, androidx core-ktx 1.20, RevenueCat for Android 11.10.1, and the web build tools. adblock now understands the lists' `$popup` rules, so about 3,000 more rules block pop-up windows of known ad addresses on iOS and macOS. No other rule changed.

**PR:** n/a

### fix(desktop): shortcuts inside a page on Linux, and the find bar takes the keyboard

**Area:** `fix(desktop)`

**Change:** After a click into a page on Linux, the app's shortcuts (Ctrl+L, Ctrl+T, Ctrl+F, reload, back and the rest) did nothing. They run now, as on Windows. Find in page opened from a page or from the command bar left the keyboard with the page, so what you typed went there; the bar takes the keyboard and gives it back when it closes. On Linux panels over a page are nearly opaque, so their text stays readable.

**PR:** n/a

### fix(linux): a clean floating button, and no lost press after moving the window

**Area:** `fix(linux)`

**Change:** On Linux the glass of the floating button showed old frames of itself instead of the page: a dark ring in the dark theme, smeared copies after a resize. The page now shows through it, also while it moves. The title bar lost its cut corners, and the first press on the button after moving the window by the title bar works.

**PR:** n/a

### fix(linux): save files a page makes itself

**Area:** `fix(linux)`

**Change:** On Linux an export or "Save as" button that builds its file inside the page did nothing: WebKitGTK treats the download as opening a page, and the app refused that address. It is saved to Downloads now, as on Windows.

**PR:** n/a

### fix(linux): pages take clicks again

**Area:** `fix(linux)`

**Change:** Since the move to Tauri 2.13 no page could be clicked or typed into on Linux: Tauri now lays out a window's web views differently, so the app's own transparent view stayed on top and took every click. The app's view is lifted out of the new layout and cut to its controls again. CI opens a real window and checks this from now on. No released version had the fault.

**PR:** n/a

### fix(desktop): shortcuts work inside a page on Windows, and a second start shows the window

**Area:** `fix(desktop)`

**Change:** On Windows, clicking into a page switched the app's keyboard shortcuts off: Ctrl+L and Ctrl+T did nothing, and Ctrl+F opened Edge's find bar instead of the app's. They now work there as everywhere else, and characters typed with AltGr still reach the page. On Windows and Linux, starting the app again, or opening a link in it, while it was already running with a page open left its window minimized or behind the others; the window now comes to the front.

**PR:** n/a

### fix(incognito): a page still loading as you leave is not remembered

**Area:** `fix(incognito)`

**Change:** Leaving incognito switched back to normal first and closed the private pages after that. A private page that finished loading in between could be saved as the page to open at the next start. The pages are now closed first.

**PR:** n/a

### fix(desktop): a downloaded file shows its real ending

**Area:** `fix(desktop)`

**Change:** A site could put an invisible text-direction mark into the name of a download, so that a program was listed as if it were a PDF. Such marks are now replaced with "_", as the app's own downloads already did.

**PR:** n/a

### fix(collectors): a dashboard opened as a tab starts at the top

**Area:** `fix(collectors)`

**Change:** A collector's dashboard opened as a tab, which is what a tap on a home-screen widget does, had an empty band above its title: it left room for the status bar (on Windows and Linux the title bar) a second time. Its first page name also touched the left edge of the screen, and on a phone held sideways its content could sit behind the camera.

**PR:** n/a

### fix(macos): zooming a page keeps your place

**Area:** `fix(macos)`

**Change:** Each zoom step moved the page up by half a screen, so a few steps in and out left you somewhere else in the text. The page now stays where it was.

**PR:** n/a

### fix(reader): the reader is offered the first time you open the bar

**Area:** `fix(reader)`

**Change:** On an article, *Reader* was missing from the page tools until the command bar had been closed and opened again: the page was searched for an article as its address changed, before it had any text, and not when the bar opened. It is searched on every opening now, and once more when the page has loaded. *Save for offline reading* depended on the same search.

**PR:** n/a

### fix(ios): VoiceOver finds the floating button and its dial in Incognito

**Area:** `fix(ios)`

**Change:** Incognito turns every icon gray, and that made WebKit report the floating button and all buttons of its dial several times their size and partly off the screen, so VoiceOver pointed at the wrong places. The icons are now placed so that nothing on them can change the button's reported size.

**PR:** n/a

### fix(desktop): a page that opens slowly no longer leaves a view over every other page

**Area:** `fix(desktop)`

**Change:** When the computer was so busy that a new page's view was not ready within three seconds, the app said "the page did not answer in time" and dropped the tab, but the view stayed on top of all other pages until the app was restarted. The page now opens once the computer catches up. On a Mac, an action with two shortcuts, such as "Reload page", is listed only once in the menu bar.

**PR:** n/a

### fix(web): the page you asked for last stays in front

**Area:** `fix(web)`

**Change:** A link opened from another app while OpenMedia was closed could end up hidden behind the page from last time, which finished opening a moment later, or leave that page listed but never opened. The same could happen when one page was picked while another was still opening. Every page asked for now opens, and the last one stays in front.

**PR:** n/a

### fix(android): changing the text or display size no longer empties the page

**Area:** `fix(android)`

**Change:** Changing the text size, bold text, the display size or the direction of the phone's language while OpenMedia was open left the page area blank until the app was closed, and kept a second copy of the app's screen in memory. The page now stays, and the app's own text follows the new size at once. With the phone held sideways, a site no longer runs under the camera or a navigation bar at the side.

**PR:** n/a

### fix(ios): the keyboard stays while the phone is turned

**Area:** `fix(ios)`

**Change:** Turning an iPhone with the command bar open closed the keyboard, and what was typed next went nowhere. iOS hides and shows the keyboard as the screen turns, and the page took the focus in between. It now asks first whether a field is still being edited.

**PR:** n/a

### fix(picker): a page without a site name gets a readable answer

**Area:** `fix(picker)`

**Change:** *Pick an element* and the reference image cannot keep anything for a page that has no domain, such as a router at `192.168.1.1`. They answered with an internal English message ("invalid recipe: …"); they now say so in the app's language, with the sentence the rule editor already uses.

**PR:** n/a

### fix(ios): a phone held sideways keeps pages clear of its camera

**Area:** `fix(ios)`

**Change:** Turned to landscape, an iPhone kept the margins of the upright screen: an empty band at the top, and nothing at the sides, so the start of each line, the app's own pages and the floating button could sit behind the Dynamic Island. The window now follows the turn, and the app's pages, bars and buttons keep clear of both sides.

**PR:** n/a

### fix(shell): holding the floating button right after the start opens the dial

**Area:** `fix(shell)`

**Change:** While the app was still busy starting, a press held long enough could count as a tap and open the command bar instead of the dial. How long the button was held is now read from the touch itself, not only from a timer that a busy app runs late.

**PR:** n/a

### fix(desktop): site questions and new-tab links work again

**Area:** `fix(desktop)`

**Change:** On macOS, Windows and Linux, a site's "Are you sure?" question was never shown and always counted as yes, its messages did not appear, and links meant for a new tab did nothing. Two Tauri plugins put a script into every page that caused this; it is gone. A new-tab link you click opens in the same page, also to another site; windows a page opens by itself are still blocked. macOS now shows a site's messages and questions as a sheet with the name of the site that asks.

**PR:** n/a

### fix(incognito): pages opened in incognito close when it ends

**Area:** `fix(incognito)`

**Change:** Entering incognito asks for your fingerprint, face or PIN, but a page opened there stayed in the list of open sites after leaving, where anyone holding the device could open it. Those pages now close when incognito ends; pages that were open before stay. On Android, a phone without a screen lock now says that one has to be set up first, in the app's language, instead of "No fingerprints enrolled".

**PR:** n/a

### fix(tabs): open sites are readable on a phone

**Area:** `fix(tabs)`

**Change:** In the Tabs page on a narrow screen, the buttons of a row left so little room that its details ran over six lines and most addresses were cut off. The buttons now sit under the text there; wider windows look as before.

**PR:** n/a

### fix(profiles): switching profile works again, and assistant chats are saved again

**Area:** `fix(profiles)`

**Change:** Since 1.0.14 the chat store was no longer handed to the app at start, by mistake (#455). A profile switch stopped half-way and stayed on "Switching…" until the app was restarted, and no assistant chat was saved, without a word about it. Both work again; a chat that cannot be saved now says so, and a store that is left out no longer passes the checks.

**PR:** n/a

### fix(android): links from other apps open, and video calls get the microphone

**Area:** `fix(android)`

**Change:** A web link tapped in another app brought OpenMedia forward but was never opened, because the deep-link plugin drops addresses whose host is not named at build time. A page asking for camera and microphone together was refused the microphone, for good and without a question, when the app already held the camera permission. Closing a permission question without answering no longer counts as "no" forever. Back now leaves a full-screen video instead of moving the page behind it, a page closed by a limit or a lock no longer loads when its renderer restarts, and a download the page builds itself says why it cannot be saved instead of doing nothing.

**PR:** n/a

### fix(android): closing the app is no longer a crash, and a new sign-in is kept

**Area:** `fix(android)`

**Change:** Leaving the app with Back ended it in a native crash (`SIGTRAP`): the event loop finished in `process::exit`, whose destructors met web views that were still alive. Android showed nothing but counted a crash each time. The app now ends without running them. Cookies are written when the app is left; before, Chromium wrote them up to 30 seconds late, so signing in and closing the app soon after could sign the reader out again.

**PR:** n/a

### fix(desktop): a finished download is selected in Explorer on Windows

**Area:** `fix(desktop)`

**Change:** A file whose path has a space or a comma was passed to Explorer in quotes it does not understand, so it opened another folder. Not run on a Windows PC; compiled in CI.

**PR:** n/a

### fix(shell): no "This favorite is locked" on pages without a lock

**Area:** `fix(shell)`

**Change:** Every page showed the locked-favorite card, with its Unlock button, until the app had checked whether the page was locked. The page is still covered during that check, but the card appears only for a page that is locked. A profile switch also no longer opens the last link from another app again, in the other profile.

**PR:** n/a

### fix(backup): keeping both copies no longer stops a restore

**Area:** `fix(backup)`

**Change:** Restoring an archive that held both a recipe or collector and an earlier second copy of it failed with a conflict the preview had not listed. The new copy now takes a name no other entry in the archive has.

**PR:** n/a

### fix(ios): the floating button and its dial use the whole screen

**Area:** `fix(ios)`

**Change:** iOS lays the app out 96 pixels too short at first and corrects it a moment later, which the floating button did not notice. It could not be moved to the bottom of the screen, and its dial hid buttons, such as Downloads, although there was room for them. The screen is now watched instead of read once.

**PR:** n/a

### fix(ios): the keyboard comes up with the command bar, and download links answer

**Area:** `fix(ios)`

**Change:** On an iPhone the command bar opened over a page without the keyboard, so its field needed a second tap. The button acted as the finger lifted, when the page still had the focus, and iOS then gives a field no keyboard; it now acts on the click that follows, and the page waits a moment longer before it takes the focus back. A link marked as a download was opened as a page, and one to a file the page had made itself did nothing at all; both now go through the download question or say why they cannot be saved. The note on how to add a home-screen widget and the iOS wording for background refresh were never shown. VoiceOver took the floating button to be several times its size.

**PR:** n/a

### fix(deps): Tauri 2.13, and a `glib` without its known flaw on Linux

**Area:** `fix(deps)`

**Change:** Tauri 2.12 held the Linux build on `glib` 0.18, which has a memory-safety flaw in one of its iterators ([GHSA-wrw7-89jp-8q8g](https://github.com/advisories/GHSA-wrw7-89jp-8q8g)); nothing in the app or its dependencies calls that iterator. Tauri 2.13.1 moves the Linux libraries to `glib` 0.22, `gtk` 0.19 and `webkit2gtk` 3, and the web view layer (`wry`, `tao`) up on every platform.

**PR:** n/a

### fix(a11y): VoiceOver no longer reads the page behind Settings or the guide on a Mac

**Area:** `fix(a11y)`

**Change:** On macOS the app draws over the live page, so VoiceOver still read and could press the page behind Settings, the guide, the command bar or a sheet. A page that is wholly covered now has nothing for VoiceOver until it is uncovered; in a split view, only the covered windows.

**PR:** n/a

### fix(collectors): an interrupted first start no longer keeps the app from opening

**Area:** `fix(collectors)`

**Change:** On its first start the app created the collectors' database one table at a time and wrote its version last. Closed or killed in between, it left a half-made file, and from then on the app stopped at every start until it was reinstalled. The database is now set up in one step that either happens completely or not at all, and a half-made file from before is repaired.

**PR:** n/a

### fix(widgets): Android widgets keep their rows and their numbers

**Area:** `fix(widgets)`

**Change:** Each refresh of a list or checklist widget on Android added its rows below the ones already shown, until they were too thin to read. At the size a launcher gives a new widget the numbers of the metrics, trend and progress widgets were cut off. A new widget is now two cells high, each size draws only what fits in it, and an update starts from an empty widget; a color or a transparent background from an earlier choice no longer stays either.

**PR:** n/a

### fix(widgets): home-screen widgets speak the phone's language

**Area:** `fix(widgets)`

**Change:** The text the iOS and Android widgets add themselves (states and hints, *Done* and *To do*, the previous-run caption, the widget chooser, what a screen reader says) was English for everyone. It now follows the phone's language in all 29 languages of the app; ages and countdowns on Android use the system's own wording. An Android widget also printed the word "null" after a number without a unit and under a row without a subtitle, and the chooser listed internal template names.

**PR:** n/a

### fix(incognito): the lock text fits every device

**Area:** `fix(incognito)`

**Change:** The locked Incognito sections promised "Face ID, Touch ID or your passcode" on Android, Windows and Linux too. They now ask you to unlock them the way you unlock your device. In Passwords, showing a second password while the first was still being read could hide it early.

**PR:** n/a

### fix(android): pages on your own network open on Android 17

**Area:** `fix(android)`

**Change:** Android 17 lets an app reach a router, a NAS or a computer on your network only after you allow it, and OpenMedia never asked: every such address failed with *The server could not be found*. It now asks the first time you open one and then loads the page; if you decline, the page says what to change. The question whether a site may use the camera, microphone or location is also asked in the phone's language instead of English.

**PR:** n/a

### fix(desktop): an address typed into *Add a window* opens beside the page

**Area:** `fix(desktop)`

**Change:** Choosing *Add a window on the right* (or left, above, below) and typing an address replaced the page instead of splitting the view; only favorites and open pages could be added. The chosen side was forgotten while the address was being cleaned of tracking parameters. It is kept until the page opens. A page just added could also lose its place in front to the window next to it, so *Close the window* closed the wrong one: while the new page was being built, the window that still held the keyboard was taken for one you had clicked.

**PR:** n/a

### fix(downloads): the prompt says which file a page wants to download

**Area:** `fix(downloads)`

**Change:** When a page starts a download on iOS or Android, the app asks first, but the question borrowed the text of another screen ("Links to download. The links, images, video and audio this page offers") and named neither the file nor the site. It now shows the file's name and the host it comes from, without hidden characters a site could use to disguise the extension.

**PR:** n/a

### fix(a11y): screen readers no longer meet the closed command bar or the page behind a sheet

**Area:** `fix(a11y)`

**Change:** The closed command bar was only transparent: VoiceOver read all of it, a touch where it opens answered with its invisible buttons instead of the page, and Tab walked through it on desktop. It is now out of reach until it opens. On iOS and Android the page behind Settings, the guide or a sheet is hidden from the screen reader as well. Also: an `alert` from a page shows OK alone, an address on your own network typed without a scheme (`192.168.1.1`, `localhost:3000`, `printer.local`) opens over http, where https could only fail, and *Start browsing* stays on one line.

**PR:** n/a

### fix(widgets): a countdown to a date and time shows on iOS

**Area:** `fix(widgets)`

**Change:** The app accepts a countdown target with a time (`2027-01-14T12:30`, with optional seconds, fraction and zone), but the iOS widget read only a plain date or a full timestamp without a fraction, so the others drew nothing. It reads every form the app accepts now, whatever the device's clock and digits. In Downloads, links typed while the previous ones are being added are no longer cleared with them.

**PR:** n/a

### fix(a11y): the floating button is out of reach while a sheet hides it

**Area:** `fix(a11y)`

**Change:** Under an open sheet the floating button is only transparent, so TalkBack, VoiceOver and Tab still reached it and could open the favorites behind the sheet. It is now skipped while it is not on screen, as it already was when tucked into the edge.

**PR:** n/a

### fix(android): pages without a background of their own are readable in dark mode

**Area:** `fix(android)`

**Change:** A page's view stayed transparent for good, so a page that sets no background (a plain text file, a directory listing, many older sites) was drawn over the app's own backdrop: black text on near-black in dark mode. Once a page has painted it now gets the white canvas every browser gives it; until then the backdrop still shows, so opening a page does not flash white. The sign-in window does the same.

**PR:** n/a

### fix(android): the keyboard comes up with the command bar

**Area:** `fix(android)`

**Change:** Tapping the floating button opened the bar with its field focused, but Android then sent the tap's leftover mouse press and click to whatever had opened under the finger. That took the focus away, so there was no keyboard until the field was tapped, and in landscape, where the bar opens over the button, it could press one of the bar's own controls. The rest of that tap is now dropped, so you can type at once.

**PR:** n/a

### fix(desktop): closing a tiled page no longer ends the app on macOS

**Area:** `fix(desktop)`

**Change:** With two or more pages tiled, the app asks every 400 ms which page has the keyboard. When none did (the page that had it was just closed, so the window itself was first responder), the question went to the window, which cannot answer it, and the app closed. Only views are asked now.

**PR:** n/a

### fix(shell): a tab closed while it opens stays closed; answers land in the chat that asked

**Area:** `fix(shell)`

**Change:** Closing a tab before its page had opened found nothing to close, so the page then came up in front with no tab, over the page the app thought was showing. It is closed as soon as it opens, and the page in front is shown again. A folder none of whose pages open gives the front back to the page before it. An assistant answer that arrived after the reader had opened another chat was saved into that chat; it now goes to the chat that asked.

**PR:** n/a

### fix(shell): a separate sign-in survives reset, reopen and back; Forget empties Recently closed

**Area:** `fix(shell)`

**Change:** A favorite with *Separate sign-in* on opened in the profile's shared cookies, signed out or as the other account, after its tab was reset, reopened from Recently closed, stepped back to a page from before a restart, or left through a paused part of the site; tapping the favorite then opened a second page. Those paths now keep the favorite's own store. *Forget* also empties Recently closed, which kept listing the pages whose history had just been erased.

**PR:** n/a

### fix(shell): a second tap no longer repeats a save, an insert or a request

**Area:** `fix(shell)`

**Change:** Tapping twice before the first tap was answered made two profiles or two snippets, inserted a snippet twice, sent a rewrite to the provider twice on one consent, and showed an error after a rewrite or a word had been saved. Those buttons now wait for the first answer. Deleting saved identity details asks first, like every other delete. A hub with a page for a whole site and one for a part of it marks the part's tab while the reader is in it.

**PR:** n/a

### perf(i18n): a launch loads one language instead of 29

**Area:** `perf(i18n)`

**Change:** All 29 languages were part of the shell's first script, which had grown to 5.7 MB and was parsed at every launch. English stays in it as the fallback and the other languages are files loaded when they are the reader's: the first script is 1.2 MB, plus 120 to 280 KB for the language.
### fix(usage): limits survive a clock that was ahead, and the settings lock covers Clear

**Area:** `fix(usage)`

**Change:** One day recorded with the clock set ahead pushed every real day out of the usage record, so counts stayed at zero and limits never applied. Days are now pruned against the day being recorded. *Clear* handed every limit a full allowance while the settings lock was on; it is refused like any other relaxation. Two assistant hubs named in Cyrillic, Arabic or another alphabet no longer replace each other.

**PR:** n/a

### fix(downloads): Retry works after the file changed on the server

**Area:** `fix(downloads)`

**Change:** A paused download whose file had changed failed with "Retry to download it again", but every retry asked for the rest of the old file and failed the same way. What had arrived is dropped now, so Retry starts over.

**PR:** n/a

### fix(collectors): negative values, other alphabets, local midnight and unreadable next pages

**Area:** `fix(collectors)`

**Change:** Rankings skipped items whose values never rose above zero, and a change from a negative value had the wrong percent sign. Search and filters found accented and Cyrillic text only when the case matched. Daily and weekly widget counters started over at midnight UTC instead of local midnight. A list whose next page is on another host was taken as finished, so its other items were marked gone. 999,950 reads 1M, not 1000K. A webhook that only answers `POST` passes the sink test, and a full queue marks only the sinks that lost rows.

**PR:** n/a

### fix(autoplay): Ask to play also stops players built as web components

**Area:** `fix(autoplay)`

**Change:** A `play` event does not leave a shadow root, so a video inside one started without a tap even with *Ask to play* on. Roots made while asking are listened to as well. On Android, a block rule with an optional character (`https?`) also missed `http://` addresses.

**PR:** n/a

### fix(shell): the page behind a popup no longer scrolls

**Area:** `fix(shell)`

**Change:** On iOS and macOS, scrolling over a popup that opens inside a page (the library filters, *Add to folder*, the Home Screen shortcut guide) moved the page underneath. The page now stays where it was until the popup closes, and long lists inside the popup still scroll.

**PR:** n/a

### fix(i18n): the app is translated again in all 28 languages

**Area:** `fix(i18n)`

**Change:** About 480 strings had been added in English only and showed in English everywhere: the page check, element picker, QR codes, page translation, keyboard shortcuts, PDF tools, section pauses, window layouts, the widget assistant and more. All are translated, and 19 texts that were written into the components (userscript import, PDF viewer, text rewrite switches, collector run summaries and alerts) moved into the catalog. Three labels with a broken character (Spanish, French, Portuguese) are repaired, and long tool labels were shortened to fit. The translations are machine-drafted and not yet read by native speakers. See `docs/wiki/i18n.md`.

**PR:** n/a

### feat(library): download counts, likes, dislikes and reviews

**Area:** `feat(library)`, `feat(collectors)`

**Change:** The recipe and collector libraries show how often each item was added, how many people like it and what they wrote about it. *Popular* now ranks by downloads, with the maintainers' picks after them, and *Top rated* is new. Liking, disliking, reviewing and reporting use the GitHub sign-in that sharing uses; reading needs no account. Adding an item raises its public count by one with a request that carries nothing about you; *Settings → Data and help → Count my downloads* switches that off, and Incognito is never counted. Recipes and collectors still ship inside the app. The unused purchase-id lookup left over from the marketplace is gone from the billing plugin. See `docs/wiki/recipe-library.md#counts-votes-and-reviews`.

**PR:** [#918](https://github.com/skepjandi/openmedia/pull/918)

### fix(settings): shorter pages, plain words, nothing dead on arrival

**Area:** `fix(settings)`

**Change:** Every page was opened at phone size with all bundled recipes installed. Recipes was 24 screens long because the focus mode editor listed every option of every site; it now lists sites, shows On and Off instead of true and false, and stays folded until wanted. "Protect with the settings lock" no longer repeats a card's options until opened. Recipes gains a search field, Widgets folds by collector, Limits starts with the sites, and rare video, dark page, proxy and PDF settings fold away. Folded blocks say what is inside.

Also fixed: recipe cards that showed `On: {count} of {total}`, custom search engines that could not be removed, a backup that started with nothing selected, and Vocabulary's missing back arrow. Renaming a focus mode no longer replaces its values with today's, and its preview follows the editor. Deleting something for good (passwords, focus modes, AI providers and keys, chats, snippets, bookmarks, proxy sign-ins, collector data, local widgets, added recipes, favorites with their own sign-in) now asks first. See `docs/wiki/ui-design.md#settings`.

**PR:** n/a

### fix(backup): a restored recipe is held to the rules for recipes from outside

**Area:** `fix(backup)`

**Change:** Restoring a backup trusted the `origin` and the `market.official.` id written in the archive. A restored recipe is now checked as an imported one: custom scripts must pass the imported-recipe script policy, and an official id resolves to the copy bundled in the app. Rollback writes the profile's own recipes back unchanged. See `docs/wiki/profiles.md#backup-and-restore`.

**PR:** n/a

### fix(android): the first page shows when it has painted, not 10 s after it loaded

**Area:** `fix(android)`

**Change:** A new page view started at alpha 0 and was shown by its first-paint message or 10 s after its load ended, and the startup splash waits for that paint. Pages that were ready before their load ended reported the paint late: Google and a fixture that answers at once showed after about 12 s, one with a slow image after 17.6 s (arm64 emulator, release build). The view now stays at full alpha under an opaque cover that comes off on the paint message, and the same pages show after 2.3 to 2.8 s, and pages that wait on the server are unchanged. See `docs/wiki/platform-support.md#android-the-page-waited-10-s-to-be-shown` for the table and what was not measured.

### fix(siteview): no ring of the last page's colours round the Windows floating button

**Area:** `fix(siteview)`

**Change:** On Windows, switching pages from the fan left a ring of the old page round the floating button for a few frames, and dragging the button showed a stale tint in its glass and round it. The page's holes were cut from regions read before the 260 ms the old page stays hidden, when the button was still at its held size; they are read again after the wait. The picture of a page is also kept out of the page's holes while the page is in front (`siteview:backdrop-exposed`, `backdropClip`). Run on one Windows 11 PC and sampled every 50 ms by pixel colour: before, 10 of 12 fan selections showed a ring of the old colour in one or two frames; after, 0 of 12 did (10 of them changed the page's colour, 2 reselected the same one). A drag across an animated page showed no stale tint in the steady frames; the one-frame hole lag at the start of a drag and at the snap to the edge remains. Other hardware, a release build and dark-theme states remain unchecked.

### feat(collectors): TecRoot widget lists the biggest discounts

**Area:** `feat(collectors)`

**Change:** The TecRoot collector (1.2.0) replaces its average-price sparkline with *Biggest discounts*: the in-stock products with the largest discount the shop shows, from the first run (it uses the new `highest` ranking).

### feat(collectors): make the earthquake widgets say where and how strong

**Area:** `feat(collectors)`

**Change:** The USGS collector (1.3.0) now offers *Strongest this month* (the five biggest quakes with place, magnitude and expected damage, full from the first run) and *Newly reported* (new quakes with their magnitude instead of a bare "New"), next to the strongest-class and month-at-a-glance widgets, whose tiles are named plainly. For this, `ranking` gains `highest` and `lowest` (the current largest or smallest values, no history needed); `list` widgets show a new item's first tracked number. The dashboard's "Strongest of the month" panel used `atHigh`, which stays empty until a magnitude is revised, and now uses `highest`.

### fix(deps): upgrade sqlx to 0.9 (patched `rsa`)

**Area:** `fix(deps)`

**Change:** The database sinks now use `sqlx` 0.9, which moves `rsa` to 0.10.0 and clears the Dependabot alert for the Marvin timing attack. The sink's table name is still checked by `validate_identifier` before it reaches the SQL text.

### feat(hover-preview): enlarge a picture or video when you point at it (desktop)

**Area:** `feat(hover-preview)`

**Change:** A new Hover preview setting for the desktop app, global and per site, off by default: on hover, or only while Shift is held. Pointing at a small picture or video shows the larger version next to the pointer, fitted to the window, with its size. It uses links to images, `srcset`, lazy-load attributes, thumbnail size suffixes and video files that the page itself carries, and only loads them from hosts the page already uses; nothing is shown when no larger version exists. The preview ignores the pointer, and Esc, a click, a scroll or leaving the picture closes it. Tested in jsdom and in a headless WebKit browser on Wikipedia (larger `srcset` size), a CSS-gallery page (link to the full picture), IMDb (overlay over a poster; no larger version offered), BBC News and The Guardian (no larger version offered), Hacker News and example.com (no media; untouched), and hold-Shift and Esc on Wikipedia. The Tauri app on macOS, Windows and Linux, iframes and recipe-driven site resolvers are not covered.

### fix(ios): the focus watch no longer stops on one answer from the shell

**Area:** `fix(ios)`

The watch ended for good the first time the shell said a field was being edited, so one such answer left the page without focus, and without its watch, for the rest of the touch: a Reel then stayed paused, its replays paused again every 1.2 s. It now only declines to take the focus on that answer and keeps watching. A touch that began in the shell now ends its watch a second after it ends wherever the finger lifts (before, a hold dragged out of the shell's area kept the 15 s cap), and a second finger keeps the watch going. On an iPhone 18 Pro Max simulator, WebKit's media log: sixteen holds on an Instagram Reel, each recovering within 150 ms of release and none staying paused. One hold in four had stayed paused on the build before this one and the cause was never found, so this is not shown to be the cause of that, only not to have recurred.

### fix(ios): the page keeps its focus while the floating button is held

**Area:** `fix(ios)`

Holding the floating button paused a playing Reel about 250 ms after the finger went down, and the feed player's retries were paused again within 15 ms, once or twice: the stutter, then a pause until the finger lifted. The page lost the focus as the shell took it, and the watch that gave it back only began when the touch ended. The watch (`TouchObserver`, formerly `TouchEndObserver`) now runs from touch down in the shell until a second after it ends, at most 15 s, and asks the page (`document.hasFocus()`), because a web view's `UIView.isFirstResponder` is false even while its page has the focus, so the old check refocused the page every 30 ms whether or not it had lost it. It acts only when the page has lost the focus, ends when a field in the shell is being edited, and a failed check of the shell no longer counts as "no field is being edited". On an iPhone 18 Pro Max simulator (iOS 27.2), Instagram Reels, WebKit's media log: before, five of five holds paused the Reel 260 to 315 ms after touch down and replayed and re-paused it once or twice; after, four of four holds had no pause while the finger was down. A Reel still pauses for about 45 ms as the finger lifts, when the shell takes the focus before the page gets it back. Tapping the address field and typing while the watch ran kept the keyboard and the text. Not run on a device or on a site other than Instagram.

### fix(ios): the page takes its focus back after the shell has taken it

**Area:** `fix(ios)`

The refocus added for the floating button ran 100 ms after the touch ended, but the shell takes the first responder about 150 ms after it, so the call found the page still focused and did nothing: the Reel still paused and the feed player's retries were still paused again. The page is now watched for a second after each touch in the shell (every 30 ms) and is given the focus back as soon as it is seen to have lost it, unless a field in the shell is being edited.

### fix(ios): opening the floating button no longer pauses or stutters a playing Reel

**Area:** `fix(ios)`

A touch in the shell makes the shell's web view the first responder, so the page lost the window's focus as the finger lifted. Instagram pauses a video when its page has no focus: the Reel paused 23 ms later, and each replay by the feed player was paused again within 12 ms (one frame shown every 1.2 s) while the fan or a sheet stayed open. The page now takes the focus back a moment after a touch ends in the shell, unless a field in the shell is being edited, so the shell's own fields keep the keyboard.

### fix(android): release builds no longer close the moment they open

**Area:** `fix(android)`

Since `MainActivity` stopped extending `TauriActivity` (#881), Tauri's generated R8 rule no longer kept `getPluginManager()`, so release builds removed it. Rust reads it through JNI at startup, found nothing and aborted (`NoSuchMethodError`, then `PluginInitialization` panic) as soon as the app opened. Debug builds do not shrink, so only store builds were affected. `proguard-rules.pro` now keeps the method on `MainActivity`. Checked on an API 37 emulator: the 1.0.17 release build closed at launch; with the rule it stays open.

### fix(android): home-screen widgets and background refresh work

**Area:** `fix(android)`

Five siteview commands (`writeWidgetSnapshot`, `widgetStateGet`, `widgetStateApply`, `pinCollectorWidget`, `scheduleBackgroundRefresh`) read their payload through Tauri's plain Jackson mapper into Kotlin classes with no empty constructor, which Jackson cannot build, and the refresh payload also carried a field the class did not have. Every call was rejected (the shell ignores the result), so widgets never updated and background refresh was never scheduled. The payloads are now read from the JSON object, as the focus gate already was. Release builds also keep the `BackgroundRefresh` native method and its worker, which R8 would otherwise rename. Checked on an API 37 emulator with a release build: the collector widget pins and binds, and WorkManager runs `BackgroundRefreshWorker` to success.

### fix(android): ad-block rules no longer exhaust the app heap and crash the app

**Area:** `fix(android)`

`BlockingRules` parsed every converted rule list whole (`JSONArray`) and compiled a `Pattern` for each of about 180,000 rules, holding roughly 230 MB on the Java heap; the heap limit of an emulator or a Redmi-class phone is 192 to 256 MB, so opening a site ended in blocking GCs and a crash. Lists are now streamed and a rule compiles its pattern on first use, which holds about 50 MB with the same blocking results.

### fix(downloads): This page keeps its selection, Download selected stays in reach, errors wrap

**Area:** `fix(downloads)`

On the This page tab the picked items could clear on their own: the sheet passed a new error handler on every render, which re-ran the page scan and reset the selection. The handler is now stable. The Download selected button is pinned to the bottom of the sheet instead of sitting below a list that can hold over a hundred rows, and a failed download's message wraps instead of being cut off.

### fix(desktop): Linux title bar is drawn, Settings sits below it and hides site controls

**Area:** `fix(desktop)`

On Linux the title bar was not drawn at all: the shell is shaped to its `data-hit` regions and the bar had none, so the window's own background showed in its place. It is now a hit region. Settings and every page built on the desktop `Screen` started at the window's top edge, so their headers sat under the bar; they now start below it. The bar gets a hairline bottom border, and while Settings (or a page opened from it) is on screen it hides the address field, Back, Forward, Reload and the Settings button, which act on a site that is not showing.

### fix(android): camera, microphone and GPS stay optional so no device is dropped

**Area:** `fix(android)`

The camera, microphone and location permissions the site view forwards to pages made Google Play require that hardware, which is the likely reason build 1048 showed "no longer supports 489 devices" in Play Console. The app manifest now declares camera, camera autofocus, microphone, location and GPS `android:required="false"`; the device count after this change has not been checked in Play Console.

### fix(collectors): an error on a list's first page is never its declared end

**Area:** `fix(collectors)`

A failed request on a list declared to end in an error (`endAfterErrors`) only keeps the run `ok` when it is past the list's first page; a list that cannot be read at all still makes the run `partial`.

### fix(collectors): filtering, searching, sorting and paging a dashboard table no longer blanks it; ReelFren is `ok`

**Area:** `fix(collectors)`

The shell took the whole `dashboard_panel` answer (id, span, hint and result) for the result, so any search, facet, sort or page change left the panel empty; it now reads `result`. A request that fails on a list a collector declares to end in an error (`endAfterErrors`) no longer makes the run `partial`, so ReelFren shows `ok` when nothing else went wrong.

### fix(collectors): ReelFren `loveshots` stays a resumable list

**Area:** `fix(collectors)`

`loveshots` was read as a single page so that its 502 past the first page never showed; that would have hidden any growth of its list and made a failed request look like success. It is back in the error-ending group (`endAfterErrors: 2`), so runs that reach its end are `partial`, and the collector now makes up to 934 requests a run.

### feat(collectors): one ReelFren collector instead of three

**Area:** `feat(collectors)`

`market.official.reelfren-catalogue` is now the only ReelFren collector, replacing `reelfren-net`, `reelfren-net-deep` and `reelfren-net-dramabox` (a new id, because the earlier home-feed collector keyed titles by bare id and its stored titles would otherwise sit beside the new `provider:id` ones): a window over 181 lists (every provider's list, DramaBox's 60 categories and the categories of 13 other providers) that reads the next stretch of each on every run (929 requests, daily) and resumes where it stopped. A seed step may now list up to 100 addresses (was 20). Because everything is read through a window, no title is marked gone; *Last seen* shows when a title was last listed. Offset ceilings of endless lists are measured guesses.

### feat(collectors): ReelFren catalogue collectors, windows that resume, and composite keys

**Area:** `feat(collectors)`

The ReelFren home-feed collector is replaced by three: `reelfren-net` (the 36 provider lists that end, one complete run of about 600 requests), `reelfren-net-deep` (the long and endless lists and the categories of 14 providers) and `reelfren-net-dramabox` (DramaBox's 60 categories). Coverage is as much as the format allows, not everything: endless lists are read up to a measured offset ceiling, and the site's search and detail endpoints need an authorisation we do not have. The format gained `source.window` (a list that never ends: no title is marked gone), `paginate.resume` (the run carries on where the last one stopped, kept with the run's records, fair across lists even when runs are cut short) and `concat` (a key of provider and id, which two providers share for different titles). A list longer than its `maxPages` is now a `partial` run instead of a complete one. The Worker's validator does not know the new fields yet.

### feat(collectors): ReelFren home feed collector

**Area:** `feat(collectors)`

A new official collector, `market.official.reelfren-net`, reads ReelFren's home feed (`api.reelfren.net/api/home`, one request) and shows what is newly featured, which short-drama series gain episodes and how titles spread across providers. The feed rotates, so it is presented as a window onto the site rather than a complete catalogue. Tested against a synthetic fixture (a rotation, mirrored titles, unknown lengths, a thin answer) and once against the live API.

### feat(collectors): collectors read the JSON a page already holds, and the assistant learns to find it

**Area:** `feat(collectors)`

A JSON step can read data embedded in an HTML page (`embedded`: a script block such as `__NEXT_DATA__` or JSON-LD, or a pattern), build detail addresses from a list of ids or a page's build id (`links.template`), tell a genuinely empty result from a changed layout (`records.empty`) and join every match of a list into one value (`join`). The collector assistant has a new `find_data` tool and a data-ladder section in its playbook (own JSON address, embedded JSON, HTML, `render` last). The official USGS earthquakes collector (felt reports, PAGER alerts, review status, region, an Insights page, empty months), Nanotek (shop badges) and TecRoot (discount shown) were upgraded.

### fix(desktop): a larger Settings gear in the tab bar and sidebar

**Area:** `fix(desktop)`

The gear icon is drawn one size larger (`text-2xl`); the button keeps its size.

### feat(onboarding): choose floating button, top bar or sidebar on desktop

**Area:** `feat(onboarding)`

The desktop first-run guide has a new step where the reader picks how to reach favorites, tabs and tools: the floating button, a top bar or a sidebar. The choice is saved when the guide finishes and can be changed later in Settings, Controls, Floating button, Tab layout.

### feat(settings): long blocks of Settings fold away

**Area:** `feat(settings)`

The long blocks on the Settings pages (floating-button buttons, browsing, command sheet, favorites, bookmarks, accessibility, snippets, data, assistant, and the import and focus-mode blocks of Recipes) now fold under their title; a chevron shows the state. The rarely used ones start closed. Folded blocks stay loaded, so unsaved input in them survives. Open or closed is kept until the app closes.

### fix(desktop): the logo button sits after the Settings gear at the edge

**Area:** `fix(desktop)`

In the top tab bar and the sidebar the logo button that opens the command bar now comes last, after the Settings gear, at the edge of the bar.

### feat(desktop): a logo button in the tab bar and sidebar opens the command bar

**Area:** `feat(desktop)`

The top tab bar and the sidebar get a button with the app logo, above the Settings gear, that opens the command bar (address, search, assistant) without the floating button.

### fix(dark-mode): LinkedIn and other `light-dark()` sites no longer come out part light, part dark and part pitch black; Static and old table sites are readable

**Area:** `fix(dark-mode)`

LinkedIn (and any site whose colour tokens are `light-dark(light, dark)`) was rendered with the page's own colours: the engine passed `light-dark()` through, and because it also sets `color-scheme: dark` the browser picked the page's dark argument (`#000`) in some places and the light one (white) in subtrees the page keeps on `color-scheme: light`. On `linkedin.com/login` 131 of 140 sampled points were white with the default settings. The dynamic method now reads `light-dark(a, b)` as `a` and recolours it, in properties and in custom-property variants (0 of 140 light, 0 pitch black, 0 low-contrast text). Two more faults of the same kind were found while checking other sites: the dynamic method left the colours HTML keeps in attributes (`bgcolor`, `<font color>`, `<body text>`) alone, so Hacker News kept a light page with light text (112 of 140 points light; now 0), and the Static method only painted the root, so cards kept their own paint and a page's `!important` utility classes kept their own text colour (Stack Overflow 120 light and 12 unreadable; now 0 light and 1 unreadable, a cookie button with an id rule). Static now paints every element but media, state controls (native checkboxes, `progress`, ARIA-selected, -pressed, -checked and -current elements) and empty boxes (dots, bar fills), above `!important` class rules; a switch drawn in CSS without ARIA keeps one track colour on and off. Sites that use none of this are unchanged (0 of 600 elements differ on Wikipedia and Stack Overflow, dynamic, before and after). Covered by `src/shared/darkEngine.test.ts`. Not fixed: a page whose Content-Security-Policy refuses injected `<style>` stays unthemed (DuckDuckGo's HTML page).

### fix(collectors): the TecRoot price tracker reads the shop again, and collectors get their site's icon everywhere

**Area:** `fix(collectors)`

A collector that reads a page through the app's browser view failed on TecRoot (Cloudflare's browser check) for three reasons, each reproduced in the macOS app: the view sent a frozen `Safari 18.6` identity, which the check does not clear for (it now sends the engine's own); the view refused the `about:blank` frames the check is built from, so it stopped at "Verification successful" (now allowed, on macOS and iOS); and a rendered page larger than the 200,000-byte script answer could never be read, which was every TecRoot page (the document is now read out in pieces, up to 4 MiB; the home page is 2.5 MB). A full run in the macOS app now makes 212 requests and reads 4,025 products in about 14 minutes; the request budget was raised to 260 and the page cap to 100 for the shop's 211 category pages. The Colombo Stock Exchange and Finviz collectors are removed. Collectors now show their site's icon on My collectors, the dashboard header, Tabs, the Widgets screen, the library page and the assistant's proposal, and the bundled collectors' icons ship with the app. Not run on iOS, Android, Windows or Linux.

### fix(android): restore the Android Tauri activity base class

**Area:** `fix(android)`

The generated Android `MainActivity` extended `TauriActivity`, a class that lives in an ignored, generated source file, so a clean checkout did not compile. `MainActivity` now extends `WryActivity` directly with the same lifecycle, new-intent and configuration forwarding to Tauri plugins and the same `handleBackNavigation = false` (the shell applies its own Back order), and a JVM test pins the base class. Built as a debug APK and run on an Android 17 (API 37) emulator through onboarding to a start page; Back handling, deep links and most other Android features are not re-verified. Android 17's `ACCESS_LOCAL_NETWORK` permission is still missing: pages on a local network address fail to load there.

### fix(linux): the page view and the floating button follow the screen DPI

**Area:** `fix(linux)`

On a Linux display set to 144 DPI (GTK scale factor 1) the page view was placed and sized in CSS pixels, so it filled only about two thirds of the window (733 x 485 in a 1100 x 760 window) and the floating button's hole and drag region sat in the wrong place, cutting the button down to a crescent. WebKitGTK scales by the screen resolution, so the plugin now converts the shell's rectangles, the shell shape and pointer positions with the same factor (resolution / 96). A 96 DPI screen is unchanged. Run on one SteamOS (aarch64) virtual machine; a physical Linux desktop and other scale settings are not verified. The black ring around the floating button seen on the same build is a separate, still open, defect.
### fix(siteview): a newly opened site no longer shows the last page's colours around the floating button

**Area:** `fix(siteview)`

On Windows and Linux the picture of the previous page, kept on the shell for 1.5 s after an overlay closed, showed through the holes around the floating button on the page that had just opened. The picture is now tied to the page it was taken of and dropped as soon as another page is in front.

### feat(desktop): Windows and Linux get a browser-style title bar

**Area:** `feat(desktop)`

The system title bar and the File / Edit menu strip above the page are gone on Windows and Linux. One bar of the app's own replaces them: Back, Forward and Reload, an address field (an address opens, other text is searched), Settings, and minimize, maximize and close buttons; dragging it moves the window. The Settings gear in the top bar and sidebar is drawn larger, in the same size button. Keyboard shortcuts and the command palette still work. macOS keeps its native bar.

### fix(fab): keep the Windows hit region inside the button shadow

**Area:** `fix(fab)`

The Windows page hole was 80 px wide around a 64 px button because its hit region added 8 px on every side. On a dark page that exposed the shell background as a black annulus. Windows now uses 4 px of padding for the FAB, leaving the touch padding of other controls and Linux's geometry unchanged. After the build, only the light-page resting button was visually checked; dark-page and overlay states remain unverified.

### fix(sheet): the command sheet no longer runs its tools together on desktop

**Area:** `fix(sheet)`

A library saved before the inline-tool choice existed kept every tool in one row, so on a desktop-width sheet the labels overlapped ("Pick anCheck thi..."). Such a library now shows the defaults (Find and Share) inline with This site and More, the same as a new one, and Settings, Command sheet shows those two as ticked. Anyone who had chosen tools keeps their choice. Checked in unit tests and a rebuilt macOS app; not tried on Windows or Linux.

### fix(desktop): the top bar and sidebar no longer shrink the page, and Settings blocks have room between them

**Area:** `fix(desktop)`

With the top bar or sidebar on, the page could stop at about half the window and leave an empty strip beside it: its size was computed in script from the window size at start-up and not refreshed until the strip was active. The page now sits at CSS insets from the window edges, so it always matches the window. In Settings, the Tab layout choice sits in its own padded row with a label, and the blocks in Snippets (trigger switch, list, New snippet) have space between them. The sidebar's icons are centered in their groups, an open tab's close button appears on hover instead of being clipped, and the settings button is larger. Checked on a macOS 27.2 VM; Windows and Linux not run.

### fix(paywall): the free profile limit cannot be passed by creating profiles at once

**Area:** `fix(paywall)`

The two-profile limit was checked before the add, so two creations at the same moment could both pass it. `Profiles::create` now takes the number of profiles the user may have and checks it under the same lock as the add; a test creates eight at once and gets exactly one.

### feat(paywall): what is free and what is Pro

**Area:** `feat(paywall)`

Usage Activity (time on each site) is now free, and the shell counts time for everyone; the Limits tab, with limits, schedules, pause screens, focus sessions and the settings lock, shows a Pro row without Pro, and the Pro badge is gone from the Usage fan button. A third profile and beyond, download ranges (`photo[001-020].jpg`) and download sorting rules need Pro, all enforced in Rust with the `pro-required` code that opens the paywall; existing sorting rules and profiles are kept. Windows and Linux stay fully free. Checked in Rust unit tests and the tracker test; not yet on a device with a real free entitlement.

### feat(widgets): search, filters and folding sections on the Widgets screen

**Area:** `feat(widgets)`

The Widgets screen lists your own widgets first, then collectors that are on, then the ones that are off. Every section folds, and collectors with nothing on start folded. The search field, Filters button (Status: On, Needs attention, Off; Type) and removable chips match the two libraries. Turning on a search or filter opens the sections, and you can still fold them. "On" means the collector is switched on, not that its last run worked. Reordering your own widgets is off while a filter is set. Device testing remains unverified.

### feat(ui): the tools say what they do

**Area:** `feat(ui)`

Rewrite text, Snippets, QR code, Page translation, Saved pages and the rest of the command sheet's tools had a name and nothing else. The More list now has an info button that explains every tool in a sentence or two, the tool pages carry the same button beside their title, and Settings, Browsing, Command sheet shows the line under each tool. The floating-button switches in Settings, Controls (Usage, Tabs, History, Profiles, Bookmarks, Video controls, Dark pages) got a one-line description too. All 28 languages are translated. Checked on an Android 17 emulator (More popup and its scrolling, Android Back closing only the popup, the Snippets and Rewrite title buttons, the Controls and Command sheet rows); not run on iOS or desktop.

### fix(downloads): Open on a downloaded file works on Android

**Area:** `fix(downloads)`

On Android, Open on a finished download always showed "this device has no app to open that file": the opener plugin gives Android a bare file path rather than a link an app can read. Open now starts the viewer for the file's type through the app's file provider (plugin `open_file`). Found on an Android 17 emulator (a downloaded PNG).

### feat(ai): search the model list and mark OpenRouter's free models

**Area:** `feat(ai)`

The model picker in AI provider settings has a search field that filters as you type (every word must match, any order). On OpenRouter, models with the `:free` suffix carry a "Free" badge, and typing "free" finds them. Models are still listed by the provider; the badge reads the id, not a price. Device testing remains unverified.

### fix(android): the app no longer stops responding at launch when the store answers

**Area:** `fix(android)`

On Android the billing plugin reports the store's answer on the main thread, and the entitlement handler then looked up the app data folder through a plugin call that needs that same thread, so the app hung on its splash screen and Android showed "OpenMedia isn't responding". The state is still updated in event order, and only the publishing (which reads the data folder) runs on a background thread, one at a time. Found on an Android 17 emulator (where the store is unavailable), from the main-thread stack in the ANR trace; after the fix the app opens to the first-run guide.

### fix(widgets): a countdown preview shows how far away the date is, and the date field fits

**Area:** `fix(widgets)`

A countdown widget's preview in Collectors, Widgets showed its target date ("2026-1...", cut off) instead of the distance the home-screen widget shows. It now reads "in 12 days", "tomorrow" or "today" in the app's language (two lines when it does not fit), and the Target date field no longer sticks out past its card on iOS. Seen on the iPhone 18 Pro Max simulator with a countdown to 2026-12-31 on 2026-12-19. The home-screen widgets themselves were not looked at.

### fix(i18n): import counts read correctly for one

**Area:** `fix(i18n)`

"Imported 0 recipes, 1 favorites" is now "Imported: recipes 0, favorites 1, history entries 3, passwords 0.", and the found-in-files line is worded the same way. Seen on the iPhone 18 Pro Max simulator while importing a bookmarks file (3 bookmarks found, one favorite and three history entries added).

### fix(ios): turning on "Ask before using HTTP" no longer freezes the app

**Area:** `fix(ios)`

Switching "Ask before using HTTP" on or off froze the whole app on iOS: the command ran on the main thread and waited for the site-view plugin, which answers on the main thread. Found on the iPhone 18 Pro Max simulator (main thread sampled inside `set_ask_before_http`, taps no longer reaching the app). The same wait existed in the commands for allowing an HTTP page once, turning a rule on or off, undoing a rule repair, saving snippets and their triggers, mute words, block lists (save and import), a favorite's separate sign-in store, the rule-health check, stopping subtitles, and opening Shortcuts. They are now `#[tauri::command(async)]`, so they run off the main thread. Verified on the simulator: the switch changes the setting and the app keeps answering; the other commands were changed the same way and not each exercised.

### fix(shell): questions the app asks are shown by the app, not by `window.confirm`

**Area:** `fix(shell)`

On iOS the app's own web view shows no dialog for `window.confirm` and answers "no", so these actions did nothing and said nothing: "Forget" (Settings, Data and help), turning off a favorite's separate sign-in, "Save the media I'm looking at", the "{host} uses HTTP, continue?" prompt with Ask before using HTTP on (the page stayed on its spinner), and the mail, phone and text link prompt. They now ask in the app's own dialog (`confirmAction`, `src/features/confirm/`). Seen on the iPhone 18 Pro Max simulator: pressing Forget did nothing and History kept its 15 sites. Not verified after the change: see the pull request.

### fix(export): Backup, QR picture and block-list exports reach the user on mobile

**Area:** `fix(export)`

"Export selected" in Backup and restore said "Backup exported" on iOS and nothing came out: the three exports (backup, QR "Save PNG", block lists) clicked a download link on a blob, which the mobile web views ignore. They now go through the shell-only `save_export_file` command: a save dialog on desktop, the share sheet (with "Save to Files") on mobile; the temporary file is removed afterwards. Seen on the iPhone 18 Pro Max simulator: the backup and the QR picture both appeared in the share sheet under their file names. On Android the share sheet now advertises the file's own type (from its extension) instead of always `image/png`. Not verified: Android (the Kotlin change was not compiled here), the desktop dialog, block-list export (same call).

### fix(ui): Reader, Page translation and Rewrite use the app's own controls

**Area:** `fix(ui)`

The Reader's "Return to page" was plain text; it is the round back button every other page has, and Look up words and Translate page are two pills that open their panel instead of two stacked boxes above the article. Page translation and Rewrite text use the shared field and button styles. English counts read "Recipes: 1" and "Items: 1" instead of "1 recipes" and "1 items", and a single dashboard panel reads "1 panel". Seen on the iPhone 18 Pro Max simulator.

### fix(shell): sheet above the keyboard, collapsed Page actions, iOS download Open

**Area:** `fix(shell)`

Found by driving the iOS simulator. With the keyboard up, iOS scrolled the shell and the command sheet lost its top edge and, in Chat, its input; the sheet now sits in the visible area above the keyboard and scrolls the field into view. An opened More or This site panel scrolls into view. The Page actions card in Chat is a collapsed row until opened. Open on a finished download failed on iOS ("no app to open that file"); it now opens the share sheet for the file. A saved download path pointed into the previous app container after a reinstall or restore ("no longer in the download folder"); the same file under the current download folder is found again.

### fix(audit): Check this page reads the page, and the sheet opens collapsed

**Area:** `fix(audit)`

Check this page always answered "The page could not be read." The plugin's `evaluate` already wraps the script in `JSON.stringify`, and the audit script stringified its own result, so Rust got a string holding JSON. The script now returns the object. Found by driving the iOS simulator (Reddit and Google pages); the findings list, outline and drag-to-close were checked there. The command sheet also kept its open tool panel and scroll position between uses, so it reopened on This site scrolled down; each open now starts collapsed at the top.

### fix(ios): the share sheet is a full-width sheet again

**Area:** `fix(ios)`

Share and Save as image opened the system share sheet as a 164 x 363 pt card clipped in the bottom right corner on the iOS 27.2 simulator. The webview's own view controller gave the sheet that size, and setting a presentation style does nothing for the activity controller. It is now presented from a transparent host view controller the plugin owns, which gets the standard sheet. Checked on the iPhone 18 Pro Max simulator: opens full width and a tap outside dismisses it. iPad's popover is unchanged and not run.

### fix(sheet): scrolling command sheet, closable Page check card, native share sheet

**Area:** `fix(sheet)`

The command sheet is capped at the screen height: its content scrolls and the navigation row stays pinned, so a long chat or the open More list no longer runs off screen. More has dividers above the tools and above Print, tool labels wrap to two lines, and Print has an icon. The Page check card was missing `data-hit`, so taps on its buttons fell through to the page and it was hard to close; it now takes touches, has a larger close button and closes on a downward drag. On iPhone the system share sheet is no longer given a forced presentation style or any popover setup (iPad keeps its popover); whether that fixes the small clipped share card has not been verified. Device testing remains unverified.

### fix(sheet): command sheet sub-views cover the screen, and every sheet tool can be chosen

**Area:** `fix(sheet)`

QR code, Snippets, Rewrite text, Translate this page, Saved pages and the reader opened inside the frosted command sheet, where `position: fixed` measured against the sheet instead of the screen and left a clipped strip. They now render in a portal as full-screen pages with the standard back button. Choosing "Save the media I'm looking at" as an inline tool failed because Rust had no `saveMedia` variant; it does now. The tool row uses drawn icons instead of text glyphs. Device testing remains unverified.

### fix(android): erase stores and profiles that are not loaded, and build with Java 11

**Area:** `fix(android)`

Android now deletes a favorite store or a profile without first loading it, since WebView's `deleteProfile` refuses one that is loaded; a `false` return means it was already gone. The siteview plugin and the app module now build for Java 11, because the WorkManager 2.12 bump (#823) ships Java 11 bytecode and stopped `BackgroundRefresh.kt` from compiling at Java 8.

### feat(profiles): separate sign-in per favorite

**Area:** `feat(profiles)`

A favorite can have its own cookies and storage, so two accounts of one site run side by side. It is off by default and opt-in per favorite; the store starts empty, stays on the device and is not exported. Deleting the favorite or profile, Forget and clear-by-type erase it, and switching it off asks first. Refs #696. Closes #837.

### feat(userscript): review imported scripts with the configured assistant

**Area:** `feat(userscript)`

The Recipes importer can show an exact Rust-redacted script payload and estimate before a reader explicitly sends it to their configured provider. The bounded, single-use review result is displayed as untrusted plain text and never changes or accepts the import; device testing remains unverified. Closes #728.

### feat(capture): full-page images on Android and desktop

**Area:** `feat(capture)`

Full-page capture now scrolls and stitches viewport snapshots on macOS, Windows, Linux and Android, with page-height and pixel limits. Temporary captures are removed after save/share completion, and Incognito refuses before creating the capture cache. Fixed and sticky page elements may repeat in stitched images. PR #840. Closes #745.

### feat(shortcuts): pin Android favorite shortcuts and guide iOS Home Screen setup

**Area:** `feat(shortcuts)`

Android can request a user-confirmed home-screen pin for a saved favorite when the launcher supports it, using its cached favicon or a monogram fallback. iOS favorite settings explain how to add the existing *Open favorite* action to the Home Screen through Shortcuts; desktop launcher entries and device verification remain outstanding. Refs #798.

### feat(proxy): a reader-supplied proxy per iOS profile

**Area:** `feat(proxy)`

Profiles can route site views through a reader-supplied HTTP(S) or SOCKS5 proxy on iOS 17+; credentials are saved in the OS secure store and read only in Rust. Other platform support is withheld where per-profile routing cannot be guaranteed, and collector requests remain unproxied. The separate-account-per-favorite request is documented as design only, not implemented. See `docs/wiki/platform-support.md` and `docs/wiki/profiles.md`. Refs #726 and #696.
### feat(pdf): merge, extract and split finished downloads

**Area:** `feat(pdf)`

The Files list can merge finished PDFs, extract selected pages, or split a PDF into one file per page. Processing stays local; outputs use sanitized, unique names in the configured downloads folder and do not overwrite existing files. The Rust implementation uses `lopdf` (MIT), with 64 MiB per-file, 128 MiB batch/output and 200-page limits. Signing, arbitrary picked files and provider-backed ask/summarise/translate are deferred. Refs #739; PR #807.

### feat(usercss): ask the assistant to recover dropped UserCSS declarations

**Area:** `feat(usercss)`

When the deterministic converter skips content, the reader can preview the exact redacted text sent to their configured provider, consent once per session and review a Rust-validated recipe before saving. The assistant cannot broaden the CSS whitelist or add scripts, `url()` or `@import`; device/site testing remains unverified. Refs #729; PR #801.

### feat(shortcuts): Siri and Shortcuts, Spotlight and Android launcher shortcuts for favorites and focus modes

**Area:** `feat(shortcuts)`

On iOS, the Shortcuts app, Siri and Spotlight offer two actions, *Open favorite* and *Apply focus mode*; on Android, the launcher's long-press menu lists the first favorites. Automation can only tighten: a focus mode is applied through the same write the settings screen makes, so a change the usage lock would refuse is refused here too and reported. The shell publishes only the ids and short names of the normal (never incognito) favorites and focus modes. Android has no focus-mode shortcut, because a launcher shortcut is an intent any app can send. Names the system shows are English on iOS. Verified on the iOS 27.3 simulator and an Android 17 emulator (see `platform-support.md`); running the intents themselves from Siri or the Shortcuts app is not verified. Closes #697.

### fix(usage): the settings lock now refuses to switch the grayscale step off

**Area:** `fix(usage)`

With the usage lock on, lowering or dropping a warning or limit was already refused, but turning off a site's grayscale step was not, so it could be removed without the cooling-off wait. Both the Rust check (`policy_relaxed`) and the editor's (`policyRelaxes`) now treat it as loosening; switching it on stays allowed.

### feat(ad-block): My filters can import a file, and Android honours `#@#`

**Area:** `feat(ad-block)`

My filters gains an *Import a file* button: a local `.txt` or `.list` file (up to 256 KB) is read in place and added to the text, then goes through the same Check and Save; nothing is fetched. On Android, where hiding comes from a page script, `example.com#@#.ad` now lifts a hide the way it does on iOS and macOS. Limits, stated plainly: Windows and Linux do not block requests and take nothing from My filters; on Android a hide edit applies from the next page opened, and `##` hiding needs document-start script support; the wiki's verified results list what was and was not run on a device.

### feat(ad-block): My filters, the reader's own block and hide rules

**Area:** `feat(ad-block)`

Settings > Ad blocking > My filters takes pasted rules (`||host^`, `/path.js`, `##.selector`, `example.com##.selector`, exceptions) and applies them as one more rule list, with a count of the lines kept and refused before saving. Scriptlets, redirects, header and body rewrites and procedural rules are refused. The text stays on the device and is not part of a backup. Android, which reads only network rules, hides `##` selectors through a page script. Verified on an iOS simulator, a macOS VM and an Android emulator; see the ad-blocking wiki page. Closes #694.

### feat(display): a soft grayscale step in usage limits

**Area:** `feat(display)`

**Change:** A usage reminder can now turn the site grey for the rest of the day (off by default, per site, Pro like usage limits). It does not close the site or reload the page; the reader's own per-site grayscale choice wins over it. Checked with page-script, policy and Rust tests, and in the running app: Android emulator, iOS simulator and macOS (Tart VM), each with the step on (page goes from no filter to `grayscale(1)` when usage crosses the reminder, report counter continuing) and off (filter stays none). See the PR for what was run.

### fix(siteview): the page script reaches iframes on desktop

**Area:** `fix(siteview)`

**Change:** On macOS and Linux the page script was injected into the top frame only, so a video inside an embedded player ignored the autoplay setting (Ask) and every other iframe-dependent rule, while iOS, Android and Windows already ran it in every frame. It is now injected in every frame on desktop, as `site-runtime.md` says. Checked on a macOS 27 VM with a cross-origin iframe player (Ask holds it, Allow plays it) and a real click that starts a held video.

### feat(privacy): optional Global Privacy Control signal

**Area:** `feat(privacy)`

**Change:** A new Global Privacy Control setting, global and per site, off by default. When on, pages can read `navigator.globalPrivacyControl === true`. The `Sec-GPC` header is not sent (a page script cannot add it). Checked with page-script tests and in WebKit/Android; see the PR for what was run. Refs #690.

### fix(recipes): the page script is valid JavaScript again

**Area:** `fix(recipes)`

**Change:** Merging the scroll-stop and target-predicate changes left the generated page script with a stray `}` and without its closing `catch`, so the browser refused the whole script on every page and no recipe rule, option or built-in page feature ran. The template is repaired, and tests now parse the generated script with Node (the recipe script and the composed script for normal and incognito mode).

### feat(autoplay): ask before media starts on its own

**Area:** `feat(autoplay)`

**Change:** A new Autoplay setting, global and per site. In Ask to play, video and sound that start without the reader's tap or key press are paused in every frame; the page's own play buttons still work. Allow (the default) leaves pages as the site made them. Verified on an Android emulator and in WebKit on local pages; iOS, macOS and live sites are not yet checked. Refs #688.

### fix(siteview): Android no longer crashes at launch registering the permission launcher

**Area:** `fix(siteview)`

**Change:** `SiteViewPlugin` registered its web-permission launcher in its constructor, which AndroidX refuses once the activity is started (`LifecycleOwner ... is attempting to register while current state is RESUMED`), so the app aborted at startup on an Android 37 emulator. The launcher is now registered on first use through the activity's result registry, as the file chooser already is. Seen and fixed on an emulator; other Android versions and devices unchecked.

### fix(data): quarantine unreadable state, portable backups, vault and download-list saves

**Area:** `fix(data)`

**Change:** A corrupt or newer `library.json` or `profiles.json` is set aside as `.corrupt-<time>` and the app starts from defaults with a notice, instead of failing to launch. Backups export and restore an allowlist of portable settings, so local switches such as Forget on exit no longer travel, and valid exports with keys like `1password.com` are accepted. A vault file whose key is gone is set aside, and the download list is saved atomically. PR: #703.

### fix(collectors,downloads,import): timeouts, naming and CSV

**Area:** `fix(collectors)`

**Change:** Database sinks time out instead of hanging. A stalled download range request can be stopped and its `Content-Range` is checked. File names are capped by bytes and keep their extension, and `Content-Disposition` handles quotes and `filename*`. CSV export only escapes text cells. Browser import sweeps stale temp folders and runs helpers by absolute path with a deadline. The Linux owner check runs `/usr/bin/pkexec`. PR: #701.

### fix(siteview): Android Clear data reaches HttpOnly cookies

**Area:** `fix(siteview)`

**Change:** Android erases a site's data through `WebStorageCompat.deleteBrowsingDataForSite` and no longer clears the whole profile cache. Not yet confirmed on a device. PR: #699.

### fix(a11y,i18n): keyboard, dialogs, tabs and locale formatting

**Area:** `fix(a11y)`

**Change:** The floating button opens from the keyboard. Dialogs take focus, trap it, make the page behind inert and restore focus on close. Tab strips and radio groups use arrow keys, Home and End. Sizes, speeds, dates and numbers follow the app language, Clear data is hidden on Windows and Linux, and more strings are translated. PRs: #700, #704.

### feat(privacy): clean links on share, copy and typed addresses; grayscale look

**Area:** `feat(privacy)`

**Change:** The link cleaner now also runs on Share, a new Copy clean link action and addresses typed or pasted into the shell. A separate grayscale look has its own schedule and per-site switch. With dark mode's Filter methods only one root filter applies at a time. PR: #707.

### feat(passwords): add logins, generate passwords and one-time codes

**Area:** `feat(passwords)`

**Change:** The vault takes logins typed in by hand, generates passwords from the system random source and stores an optional TOTP key (RFC 6238) that never leaves Rust. Vaults in the older format still open. PR: #706.

### feat(recipes): hand-written rule editor

**Area:** `feat(recipes)`

**Change:** Recipe details have a rule editor for a selector plus declarations, validated in Rust with the same rules as recipes and saved into the user's own recipe, free and without AI. PR: #705.

### ci: gate formatting, clippy and cargo-deny, pin actions, assert the IPC allowlist

**Area:** `ci`

**Change:** CI runs format, suffix and shared-manifest checks, clippy with warnings as errors and cargo-deny; third-party actions are pinned to commit SHAs; a test asserts the site-view permission set. PR: #702.

### fix(ui): widget values no longer clip descenders

**Area:** `fix(ui)`

**Change:** The big headline value on a widget (for example "30 mpg" or "Sunny") was cut off at the bottom of g, p and y; it now has room for them.

### fix(ui): text boxes share one look

**Area:** `fix(ui)`

**Change:** The custom search engine form (name, nickname, URL template) had unstyled browser inputs. It and every other text box that drifted from the shared `field` style (widget form and assistant, page translate, folder names, tab search, mute words, pause intention, schedule times, keep-sites, restore conflicts) now use the same rounded box, border and accent focus ring as the rest of Settings. Screen titles with a back button no longer clip descenders (the "g" in Browsing).

### feat(recipes): bundled recipes and collectors use the current formats

**Area:** `feat(recipes)`, `feat(collectors)`

**Change:** Every official recipe is now schema 2. Miruro opts its two poster rules into local rule health (`expect: "match"`): its notes record live matches for them and its saved pages show them on every page; the other recipes do not, because a rule written for one site's desktop or phone layout, or for one route, would count a normal zero on the other and warn wrongly. The USGS collector (1.1.0) gets four widgets: new earthquakes of the week (the old list ranked changes of a magnitude, which an event rarely has), a *Strongest quake* status (Moderate, Strong, Major, Great), a 30-day sparkline of the largest magnitude, and a month summary. Installed copies update from the library; `lastVerified` is unchanged because no live site was opened.

### revert(ui): back to CSS blur for floating panels and buttons

**Area:** `revert(ui)`

**Change:** The Liquid Glass UI kit (#530) and the page-picture switch (#532) are removed. The floating button, fan, back button, panels, dialogs, switches, sliders and tabs return to the CSS blur look (`.glass`, `.fab-glass`) they had before; the `snapshot_page` command, the `glassPageBackdrop` setting and the `@ui-sdk` dependencies go with them. A `glassPageBackdrop` field left in an existing `library.json` is ignored. The picker bar and the page-download confirmation, written against the kit since, use the same blur panels.

### feat(assistant): make a widget from a prompt, with live preview

**Area:** `feat(assistant)`

**Change:** *Create a widget with the assistant* on the Widgets screen (Pro; the manual form stays free). Describe a widget in a sentence: the assistant proposes a local countdown, counter or checklist, or a new widget for one of your own collectors, or says what is missing instead of making a placeholder. The proposal is validated in Rust and shown as the widget preview before anything is saved; "make it green" changes it. Only the shape of your collectors goes to your provider, and you can see the exact payload first. Widgets never ask the model on a tap. (#628)
### test(widgets): refreshing the snapshot never changes widget state

**Area:** `test(widgets)`

**Change:** A regression test proves the snapshot builder only reads widget state, so a refresh cannot overwrite what a tap saved; the state-contract wiki pages move from Partial to Implemented now that the shared operation vectors (Rust, Swift, Kotlin) and the native buttons have landed. (#619)

### feat(widgets): buttons on local counter and checklist widgets

**Area:** `feat(widgets)`

**Change:** Medium and large local counters get `+` and `−` buttons and local checklists tick on tap, from the home screen with the app closed (iOS App Intents in the widget extension, Android broadcast actions). Both apply the same reducer as the app, proved by shared operation vectors that the Rust, Swift and Kotlin versions all pass, and patch the snapshot so the tap shows at once. Each local widget has an interactive switch (default on); small widgets and collector widgets stay display-only. Adds `decrement` to the operation set. Not verified on a device. (#622)

### feat(widgets): themes, tinted and clear looks, Material You

**Area:** `feat(widgets)`

**Change:** Widgets follow the home screen: Android 12+ uses the wallpaper accent and the system corner radius; iOS marks the headline, dot and gauge accentable so the tinted and clear looks tint them. A widget can ask for a closed `theme` (named accent, compact density, transparent background), resolved in the snapshot and drawn by the SwiftUI, Android and in-app preview renderers from one palette. A test checks every accent's contrast against both surfaces and that the renderers share the palette. Not verified on a device: tinted/clear rendering, launcher differences. (#626)

### feat(collectors): iOS background refresh with BGAppRefreshTask (best effort)

**Area:** `feat(collectors)`

**Change:** The same opt-in switch now covers iOS. The app registers a `BGAppRefreshTask` handler at launch, asks for the next refresh no sooner than the shortest eligible collector interval (never under 15 minutes), and when iOS grants a slice runs the due collectors that need no hidden page view for about 20 seconds in the live shell, rewrites the widget snapshot, reloads the widgets and always completes the task (also from the expiration handler). iOS decides whether and when this runs; the UI says so, and says when Background App Refresh is off for the app. Widget "updated" text now counts by itself between timeline reloads. Adds `UIBackgroundModes: fetch` and the permitted task identifier. No push service. Not verified on a device: real cadence, widget reload budget, Low Power Mode, force-quit apps. (#625)
### feat(widgets): progress and status widget templates

**Area:** `feat(widgets)`

**Change:** Two more closed-grammar widget templates, precomputed in Rust like the others: `progress` (a metric against a target, as a bar or a ring) and `status` (one word from ordered thresholds on a metric, coloured by tone). They render on iOS, Android and the in-app preview; an older reader that does not know them still shows the headline. `bars` and `table` from the issue are not built: no bundled collector needs them, and the dashboard already has both as panels. (#627)

### feat(collectors): Android background refresh with WorkManager

**Area:** `feat(collectors)`

**Change:** On Android, an opt-in switch (Widgets screen, off by default) keeps collector data and home-screen widgets fresh with the app closed. One unique periodic WorkManager job runs at the shortest interval of the enabled, background-eligible collectors (never below 15 minutes; cancelled when none), needs a connection and a battery that is not low, calls `background::run_due` over JNI, and redraws widgets only when the snapshot changed. Each collector can be kept out. Also repairs the Android build on `main`: `WidgetSnapshotArgs` and `PinWidgetArgs` had been deleted by #644 and `createViews` lost the app widget id in #649. Not verified on a device: Doze/standby behaviour, OEM battery managers, real cadence, battery use. (#624)

### refactor(collectors): a runner that needs no window

**Area:** `refactor(collectors)`

**Change:** `background::run_due` runs the due collectors of the active profile through a `BackgroundRuntime` within a time budget and returns the widget snapshot, so the Android and iOS background tasks can refresh data with the app closed. Rendered collectors are skipped without counting as failures; sinks and their credentials are not touched; the last known plan is kept in the app data folder. The native schedulers are issues #624 and #625. (#623)
### feat(widgets): expose counter step and goal controls

**Area:** `feat(widgets)`

**Change:** Let users configure and edit the counter increment and optional target in the local widget form; persist the values through the existing Rust validator. (#620)

**PR:** [#646](https://github.com/skepjandi/openmedia/pull/646)

### docs(wiki): reconcile runtime, recipes, UI and playbooks

**Area:** `docs(wiki)`

**Change:** Align implementation claims and the rule inventory across the wiki; remove repeated site-playbook blocks. (#574)

**PR:** [#643](https://github.com/skepjandi/openmedia/pull/643)
### feat(widgets): open dashboard destinations from widgets

**Area:** `feat(widgets)`

**Change:** Add ID-only widget deep links for collectors, dashboard pages, and items on iOS and Android, plus a global switch to return taps to the Widgets screen. Malformed or unavailable routes fall back to the Widgets screen; device behavior remains unverified. (#621)

**PR:** pending

### feat(widgets): persist widget-owned state separately

**Area:** `feat(widgets)`

**Change:** Add native widget state storage and shell-only plugin operations on iOS and Android. Rust reads local widget state when projecting refreshed snapshots; a newer state schema is ignored without deletion. Cross-language operation vectors and refresh regression coverage remain open. (#619)

**PR:** pending

### fix(widgets): read additive snapshot schema 3

**Area:** `fix(widgets)`

**Change:** Emit the additive widget snapshot schema 3 and keep iOS and Android readers compatible with existing schema-2 snapshots. The separate native widget-state store and commands remain unimplemented. (#619)

### feat(recipes): add optional local mute words

**Area:** `feat(recipes)`

**Change:** Let users add bounded, profile-local mute phrases to text-aware hide/CSS rules. Phrases use whole Unicode-token matching, stay out of recipes, prompts, logs and shares, and are excluded from profile backups. (#586)

**PR:** pending

### docs(ai): assess native on-device provider

**Area:** `docs(ai)`

**Change:** Record why the existing local-server path is preferable for now, with platform availability, context, storage and quality evidence. No native provider is added. (#568)

**PR:** pending

### feat(ai): add opt-in compact semantic snapshots

**Area:** `feat(ai)`

**Change:** Add an off-by-default compact snapshot choice that preserves the redacted semantic fields and existing preview/Send flow. Validation-only retries omit repeated page context; labelled offline fixtures record size measurements. (#580)
### feat(settings): add named focus modes

**Area:** `feat(settings)`

**Change:** Save profile-scoped snapshots of selected recipe options, preview changes, apply or edit a mode, and restore current recipe defaults. Missing options are shown rather than guessed; every write uses the existing settings-lock check. Device-wide usage policies remain separate. (#587)

**PR:** [#638](https://github.com/skepjandi/openmedia/pull/638)

### feat(widgets): add local widget authoring and rendering

**Area:** `feat(widgets)`

**Change:** Adds validated, SQLite-backed local countdowns, counters and checklists; authoring and reorder controls; snapshot-backed previews and iOS/Android rendering, with a 3-widget free / 8-widget Pro cap. Widget action state remains in-memory only pending the native state follow-up. (#620)

**PR:** [#639](https://github.com/skepjandi/openmedia/pull/639)

### design(widgets): separate widget state from collector snapshots

**Area:** `design(widgets)`

**Change:** Records the #619 ownership, scoping, concurrency and export decisions for widget-owned action state. Runtime storage and commands are not implemented in this PR; #619 remains open.

**PR:** pending
### fix(ai): keep hostile page data in typed prompt fields

**Area:** `fix(ai)`

**Change:** Encode redacted snapshots as JSON data and make the prompt explicit that page text cannot change the user's request, privacy or consent. This formatting mitigation cannot prevent semantic prompt injection; validation and explicit acceptance remain authoritative. (#579)
### feat(widgets): validate local widget definitions

**Area:** `feat(widgets)`

**Change:** Adds a Rust validator and tests for bounded local countdown, counter and checklist definitions. Storage, authoring, preview and native rendering remain unimplemented; issue #620 stays open.

**PR:** [#636](https://github.com/skepjandi/openmedia/pull/636)

### feat(reader): translate visible page text with the configured provider

**Area:** `feat(reader)`

**Change:** Adds a bounded, redacted translation flow for Reader with an exact prompt preview,
explicit send consent, Rust-only provider keys, and an in-place reversible result. Issue #594.
**PR:** pending

### feat(reader): save articles for offline reading

**Area:** `feat(reader)`

**Change:** Page Tools saves bounded, inert article snapshots in the active profile, with a Saved pages list and a clear stale/incomplete notice. Profile deletion and Forget remove its archive; no site resources or cookies are fetched. Issue #596.
**PR:** [#637](https://github.com/skepjandi/openmedia/pull/637)
### feat(blocking): turn blocking off for one site and opt in to cookie-notice filters

**Area:** `feat(blocking)`

**Change:** Page Tools can now turn ad and tracker blocking off for one registrable domain in the active profile without changing the global switch or other sites. The optional bundled EasyList Cookie group is off by default and obeys both global and per-site blocking. Issue #521.
### feat(recipes): add a free no-AI element picker

**Area:** `feat(recipes)`

**Change:** Page tools gains *Pick an element*: tap an element, widen or narrow the choice, read the proposed rule with its match count, preview it, then add it as a switchable `hide` rule in your own recipe for the site, with undo. Rust validates the page's candidate; nothing is sent anywhere and no key is needed. Issue #575.

### feat(page-tools): unify current-site controls

**Area:** `feat(page-tools)`

**Change:** Page Tools now provides per-site dark-page and video-panel choices alongside its existing site actions, with links to advanced settings. Settings distinguish the app theme from website darkening, and Auto shows its destination with a per-input override. The fan can optionally stop or reload the current page, off by default, and all fan buttons are configured in Settings → Controls. Selected items from issue #529; other suggestions remain open.

### test(recipes): runtime-effect fixtures and a `lastVerified` review process

**Area:** `test(recipes)`

**Change:** The official `script`, `prune`, `sponsorBlock` and `dislikeCount` rules are now run, not only parsed: the four script rules on fixtures (new `twitter/home-tabs.html`, `linkedin/feed-suggested.html`) with cleanup and option-off cases, and the YouTube prune and crowd rules as Rust compiles them (`recipes/fixtures-compiled/youtube.json`, pinned to the compiler) through their runtimes with mocked network. A Rust check keeps the count of rules only a synthetic or hand-written fixture reaches from growing, and requires empty-body fixtures to declare an address. `yarn recipes:freshness` and a monthly workflow list recipes whose `lastVerified` is over 90 days old, missing or malformed (warnings only, no live-site checks); the review procedure is in the recipe library page. Issue #570.

### test(runtime): verify the injected page scripts

**Area:** `test(runtime)`

**Change:** Deterministic jsdom tests now run the shipped `snapshot.js`, `accessibility/page.js`, `fill.js`, `find_in_page.js`, `tech_detect.js` and `page_scroll.js`: snapshot redaction and bounds, teardown, hostile and dynamic DOM, and the user-facing behavior of each. The development guide lists what the harness cannot exercise. Fixes `fill.js` filling the last text field when a page has several and no password field. Issue #572.

### feat(usage): pause configured path sections without blocking a site

**Area:** `feat(usage)`

**Change:** Usage can pause a user-configured path glob independently of whole-site and first-segment limits. The page keeps loading under a shell cover only while it is in the matching section; the cover offers a same-origin exit or Close site even when Settings is locked. Matching is generic and boundary-correct, ignores query and fragment, follows current SPA URLs, and fails open with an explanation when no safe exit can be built. Section usage is local and records only host, glob and seconds. Issue #585. PR #634.

### feat(usage): opt-in open budgets, session length and minimum gap

**Area:** `feat(usage)`

**Change:** Each site can carry a daily budget of opens, a longest session and a shortest gap between visits, all off until switched on in Limits. An open is a site coming to the front for the first time or after a minute away (the pause-screen signal); reloads, redirects and short looks elsewhere are not counted, and a refused open is not counted. The controls are device-wide, reset at local midnight, cover only the page rectangle, never block Close site and respect the settings lock. Issue #582.

### feat(recipes): local rule health and a reviewed repair for stale rules

**Area:** `feat(recipes)`

**Change:** A `hide` or `css` rule can declare `expect: "match"` (recipe schema 2; schema 1 files load unchanged). The app counts, on the device only, how often such a rule found nothing on pages it is written for, and after three counted zeros in a row (at least ten minutes apart, after the page had time to fill in) shows a warning with *Inspect rule*, *Turn rule off* and *Dismiss*. For a recipe you made, *Propose repair* previews the exact redacted snapshot, asks your assistant for a replacement selector for that one rule, shows a diff and applies it only when you accept; *Undo repair* restores the old rule. No telemetry, no automatic repair. The share Worker accepts schema 2 and `expect`. Issue #583.
### test(security): exercise Android site-view IPC isolation

**Area:** `test(security)`

**Change:** A native Android WebView test exercises the production bridge installer with a remote-origin fixture, checks bridge delivery, and attempts non-bridge Tauri commands. Issue #571.

### feat(collectors): add opt-in local alerts

**Area:** `feat(collectors)`

**Change:** Adds profile-local numeric threshold rules with opt-in notifications, repeat suppression and missing-value handling. Notification content is generic; alerts run only after collection while the app is open. Issue #565.
### feat(recipes): report catalog coverage and evaluate demand privately

**Area:** `feat(recipes)`

**Change:** Add a repository-local coverage report derived from bundled recipes and collectors, plus an opt-in, request-only demand and candidate evaluation policy. (#578)

### ci(tests): run frontend and workspace Rust tests on pull requests

**Area:** `ci(tests)`

**Change:** Pull requests now run Vitest, TypeScript checking and all workspace Rust tests. Linux Rust
test dependencies and Rust/Yarn caches are explicit; tests use local fixtures and mocks only. Issue #567.
### feat(collectors): add the USGS earthquake feed

**Area:** `feat(collectors)`

**Change:** Adds an official collector for USGS's unauthenticated significant-earthquakes GeoJSON feed, with a deterministic synthetic fixture. RSS/Atom remains out of schema 2 because no source justifies its XML parsing and cross-validator surface. Issue #564.
### feat(accessibility): respect system motion and contrast preferences

**Area:** `feat(accessibility)`

**Change:** Reduced-motion preferences now affect injected page styles as well as the shell; forced-colour shell tokens and focus outlines use system colors where supported. The wiki records platform limitations. (#573)
### test(ai): add offline selector robustness fixtures

**Area:** `test(ai)`

**Change:** Added synthetic baseline, DOM-variant and negative-control fixtures with deterministic
selector-count checks; AI repair and preview tests continue to use canned model outputs only. Issue #569.

### feat(usage): configure pause-screen behavior

**Area:** `feat(usage)`

**Change:** Pause screens can ask for an intention, offer an in-page pause-again control, and
increase the delay after each explicit resume. These options default off, remain local, and the
settings lock refuses to disable them; leaving and closing a page stay available. Issue #581.

**PR:** #605
### docs(runtime): decline universal annoyance detection

### feat(page-tools): add local print and PDF output

**Area:** `feat(page-tools)`

**Change:** Page Tools now opens the platform's native print preview for the full page. Users can
print or save a PDF through iOS, Android or desktop system UI; OpenMedia does not upload or retain
the output. Issue #595.

**Area:** `docs(runtime)`

**Change:** The runtime and roadmap record why generic sticky-bar and overlay heuristics risk hiding navigation, sign-in, consent and access UI. Reviewed recipe targets remain the safe path; per-site blocking stays in #521. Issue #566.

### docs(recipes): record the class, attribute and scroll-unlock decision

**Area:** `docs(recipes)`

**Change:** Schema v1 remains on its existing reversible primitives. The recipe format and roadmap now record why generic class/attribute writes and scroll unlocks lack fixture-backed need and cannot guarantee safe teardown or shared-recipe safety. Issue #576.
### feat(recipes): pause a finite feed at a reader-set cap

**Area:** `feat(recipes)`

**Change:** A local `scrollStop` rule pauses the next matching `IntersectionObserver` load trigger at the reader's item cap. The on-page control shows the cap, lets the reader adjust it, double it with **Show more**, or turn the feature off. In-flight batches may overshoot; sharing and importing the rule are refused. Issue #584.

**PR:** #601

### feat(recipes): add bounded semantic target predicates

**Area:** `feat(recipes)`

**Change:** Recipe targets can combine bounded accessible-label, role, href-path and visible-text
predicates with descendant, ancestor and OR scopes. Matching is local, budgeted and reversible.
Issue #577.
### feat(tabs): search open tabs by title and host

**Area:** `feat(tabs)`

**Change:** Tabs now filters open sites by a case-insensitive match against page title or host. Filtering is temporary and does not change sessions or saved data; drag reordering is paused while a search is active. Issue #592.

### feat(browser): open external web links

**Area:** `feat(browser)`

**Change:** Desktop and Android can receive HTTP(S) links from other apps; the shell validates
incoming URLs before opening them. iOS default-browser registration is not included. Issue #593.

### feat(data): export and restore profile data

**Area:** `feat(data)`

**Change:** Settings can export selected favorites/settings, recipes, and collector definitions to a
versioned local archive, preview conflicts, and restore them to the active profile. Secrets,
site storage, and device-wide usage policy are excluded. Issue #588.

### fix(siteview): scope Android grants to approved resources

**Area:** `fix(siteview)`

**Change:** Android now grants only supported camera or microphone resources covered by the user's
approval, and denies unknown WebView permission resources. Issue #520.
### feat(downloads): confirm downloads opened by a page

**Area:** `feat(downloads)`

**Change:** iOS and Android ask before sending page-started attachments or unsupported responses
to the cookie-free download manager. Canceling never starts a download; session-only files fail
without page cookies. Issue #524.

### feat(reader): add an optional sanitized Reader view

**Area:** `feat(reader)`

**Change:** Page Tools offers Reader only when local semantic extraction finds an article. The
shell sanitizes extracted markup, reuses accessibility fonts and tint, and leaves the source page
unchanged with one-tap return. Issue #525.
### feat(page-tools): add per-site page zoom controls

**Area:** `feat(page-tools)`

**Change:** Page Tools now adjusts page zoom in 10% steps from 50% to 300%, and resets to 100%. The setting is saved per registrable domain in each profile and is applied to new sessions; desktop keyboard shortcuts update the same saved value. Issue #522.

### feat(siteview): show HTTP security state and request consent

**Area:** `feat(siteview)`

**Change:** Site views show when a page uses HTTP, cancel certificate failures without a bypass, and can ask before top-level HTTP connections. Remembered host approvals expire after two weeks and are profile-scoped. Release webviews now permit HTTP pages the user chooses to open. Issue #523.

### feat(siteview): show typed navigation failures and allow stopping a load

**Area:** `feat(siteview)`

**Change:** Main-frame navigation failures carry typed reasons to the shell instead of raw platform
error text. Android replaces a dead renderer in the same tab and treats main-frame HTTP 5xx
responses as failed loads. iOS and desktop also report main-frame HTTP 5xx failures; desktop uses
first-contentful-paint for page reveal and native load progress where available. Issues #518 and #519.

### feat(siteview): answer JavaScript dialogs and remember site permissions

**Area:** `feat(siteview)`

**Change:** iOS and Android now answer page `alert`, `confirm` and `prompt` natively and ask before camera, microphone or location access. Decisions are stored per profile and registrable domain, shown in Page Tools and revocable; Android also checks the system runtime permission. Issue #520.

### feat(search): add per-profile custom search engines

**Area:** `feat(search)`

**Change:** Readers can save HTTPS search templates containing one `%s` marker and address them in the command bar with `!nickname query`. Rust validates templates before saving them in the profile library; suggestions are not fetched from search providers. Issue #526.

### feat(privacy): add active-profile Forget controls

**Area:** `feat(privacy)`

**Change:** Settings can clear the active profile's site data, open sessions and history, while preserving a per-profile keep-list on iOS. Android disables the keep-list and wipes the whole profile because `CookieManager` cannot enumerate cookies or restore their `HttpOnly`, `Secure`, path and expiry attributes safely. An optional clear-on-exit setting runs the cleanup at next launch. Issue #527.

### fix(startup): a favorite with an odd id no longer aborts the app at launch

**Area:** `fix(startup)`

**Change:** `library.json` read every favorite's `id` as a UUID, so one hand-edited, imported or damaged favorite (`"id": "f1"`) made the whole file unreadable, setup returned the error and the app aborted on every launch with no way to recover. Favorites (and the incognito set) are now read entry by entry: an id that is not a UUID gets a new one, an entry that still cannot be read is dropped, and the repaired file is saved. Issue #554.

### fix(siteview): a favorite that fails to warm up no longer puts a message over the page in front

**Area:** `fix(siteview)`

**Change:** Every page failure was shown as a message over whatever page was in front, so a favorite loading quietly in the background (off, slow or blocked) interrupted the one being read. Failures that carry a session id now reach the shell only on `siteview:session-error`, and the shell shows one only when that session is the page in front (`visibleSessionError`). The unscoped `siteview:error` event stays for failures no session owns. Seen on the iOS Simulator: a favorite that could not load (a plain `http` address) put an App Transport Security message over the page in front. Issue #514.

### fix(siteview): reveal an unpainted iOS page only after its load ends

**Area:** `fix(siteview)`

**Change:** A page that has not painted was revealed 1.5 s after it committed, or as soon as it finished loading, so a slow or script-drawn page showed an empty white web view. iOS now waits for the first paint and, failing that, reveals the page 10 s after the commit, and only once its load has finished; a page still loading stays covered and the shell's wait panel (Retry, Cancel) handles it. A reload's timer cannot reveal an older page early. Checked on the iOS Simulator (iOS 18.6) with the slow-network fixtures: `ok`, `drip`, `latepaint`, `ttfb` and `stall`, with no white or black frame; a script that draws later than 10 s after the commit can still show an empty view first. Issue #515.

### fix(shell): stop the splash's theme rules from painting over the page

**Area:** `fix(shell)`

**Change:** The splash styles in `index.html` gave `html` and `body` a themed opaque background (`html[data-theme] body`). That outranks the shell's `transparent`, so the shell sat opaque over the native page and no page ever showed, even though it had loaded and painted. Only `#splash` takes the themed colour now, and `src/app/indexHtml.test.ts` fails if a rule paints `html` or `body` with more than a plain element selector. Regression from #531; issue #534.

### fix(shell): bound the wait for a page that draws nothing

**Area:** `fix(shell)`

**Change:** A page that has drawn nothing for 15 s shows its host with Retry and Stop under the spinner; after 45 s the spinner stops and the same panel says the site did not answer. Retry starts the wait again, Stop closes the page. The phases are `openingPhase` in `features/web/openingPhase.ts`. The `web.slow` and `web.timedOut` strings are English in every language for now.

### fix(startup): replay page errors emitted before the shell listens

**Area:** `fix(startup)`

**Change:** iOS navigation failures and Android main-frame failures now carry their session id on `siteview:session-error`; boot buffers and replays only errors for its own session after shell listeners attach, then removes the temporary listener. The existing `siteview:error` string event remains unchanged. Startup failures reach the shell error handler without replaying unrelated profile sessions. Issue #516.

### fix(release): give the iOS widget extension a display name

**Area:** `fix(release)`

**Change:** App Store Connect rejected the iOS upload with `Missing Info.plist value ... 'CFBundleDisplayName' ... OpenMediaWidgets.appex (90360)`. The widget extension now sets `CFBundleDisplayName` (`OpenMedia Widgets`) in `project.yml` and its checked-in `Info.plist`.

### fix(release): export the iOS widget extension with its own App Store profile

**Area:** `fix(release)`

**Change:** `yarn release ios` archived but failed at export: the widget extension (`surf.openmedia.widgets`) has no profile in the export options and the app profile lacked the App Groups capability. `yarn release doctor` now checks for an App Store profile for the app and one for the widget, each carrying `group.surf.openmedia.widgets`; `setup` and `ios` install both and list both in the export options; `IOS_WIDGET_PROFILE` overrides discovery. The ios build now stops before the archive when either profile is missing.

### fix(release): give the widget extension the Apple team before the iOS archive

**Area:** `fix(release)`

**Change:** `yarn release ios` failed at the archive with `Signing for "OpenMediaWidgets" requires a development team`: Tauri writes the team into the app target only. The release CLI now writes it into the widget target's build settings first. The export step still needs an App Store profile for `surf.openmedia.widgets` (with the App Group) and is not covered by this change.

### feat(feedback): request and report buttons answer a tap

**Area:** `feat(feedback)`

**Change:** The Request a feature / recipe / collector buttons and the first-run guide's Report an issue link had no pressed state and said nothing during the short wait while the app read its version and asked the system to open GitHub. They now dip under the finger and show a ring in place of the label for at least 500 ms while the issue opens; the label keeps its space, and reduced-motion drops the dip. No new strings. PR #509.

### feat(feedback): ask for features, recipes and collectors on GitHub, and report an issue from the first-run guide

**Area:** `feat(feedback)`

**Change:** People who cannot or would rather not set up an AI key can now ask for what is missing. Settings > Data has a *Request a feature* section beside *Report an issue*; the Recipe library and the Recipes page end with *Request a recipe*; the Collector library and the Collectors page end with *Request a collector*; and the first-run guide has a *Report an issue* link in its top bar. Each opens a new issue on `skepjandi/openmedia` in the system browser from its issue template (which carries the label; blank issues are off, so a link without a template would lose its prefill), with a title prefix and the template's questions filled in, plus the app version and system for the platform line. The user edits and submits it on GitHub; the app sends nothing itself (`issueUrl` in `issueLinks.ts`, replacing `reportIssueUrl`). Issue templates added for recipe and collector requests. Six new strings (`request.*`) in all 29 locales, machine-drafted.

### feat(onboarding): explain collectors in the guide and list them on the paywall

**Area:** `feat(onboarding)`

**Change:** The first-run guide has a new step, *Collect data from sites*, before the quick-access picks: what a collector is, that it reads while the app is open and keeps the data on the device, and where the Collector library is. The paywall's Pro list now names Collectors (your own with the assistant, 25 switched on at once, export and sinks) beside the AI assistant and Usage, and its subtitle mentions them. Strings for all 29 languages. The step carries no Pro wording, so Windows and Linux, which show no upsell, read the same guide.

### feat(bookmarks): a button to make a bookmark a favorite

**Area:** `feat(bookmarks)`

**Change:** Each bookmark in Settings > Sites > Bookmarks has a star button. It adds the bookmark's site as the last favorite, with the bookmarked page as its landing page (none for a site's root page), then removes the bookmark. It is hidden when the site already is a favorite, and if Rust refuses the favorite the bookmark stays. Frontend only (`addPageAsFavorite`, `bookmarkToFavorite`); one new string (`bookmark.toFavorite`) in all 29 locales, machine-drafted. `docs/wiki/ui-design.md` updated.

### fix(collectors): a rendered read behaves like the profile's tabs and reports a browser check

**Area:** `fix(collectors)`

**Change:** The hidden view a rendering collector step reads through now reports the same user agent as the profile's tabs (iOS: Safari's; desktop: the tab builder's), so a Cloudflare clearance earned by opening the site once in a tab is accepted by it. On iOS it also sits in the app's window at zero opacity instead of detached with no size, so a challenge's scripts run. Its readiness check looked for a browser check only once, while the view still showed its blank page, so a check that appeared a moment later ended as "the page never showed the element the collector waits for" after 20 seconds (TecRoot price tracker on iOS); it now looks on every poll, a blank page never counts as settled, and a page without the awaited element names its title in the error. On iOS and Android the view also follows the tab's desktop-site choice for the host, for its user agent and viewport. Android already attached its view.

### feat(collectors): ask questions about a collector's data from its dashboard

**Area:** `feat(collectors)`

**Change:** The floating button now stays on a collector's dashboard (as a page and as a tab), above it. Tapping it opens the command bar in Chat mode, whatever mode Settings chose, and Chat there is a conversation about that collector's stored data. The assistant answers through ten read-only skills (describe, search, aggregate, statistics, movers, events, item history, metric history, run log and a calculator) and a data playbook built into the app; the steps in the chat show what was read and how many rows went to the provider, the *preview before send* setting applies, fields a collector flags `sensitive` are never read, and data read with the signed-in session is sent only after you allow it for that chat. Needs Pro (free on Windows and Linux) and an AI provider with a key. New commands `collector_data_ask`, `collector_data_preview`, `collector_data_reset`; see [AI Assistant: questions about collected data](docs/wiki/ai-assistant.md#questions-about-collected-data).

### feat(bookmarks): bookmarks are a list with folders, kept apart from favorites

**Area:** `feat(bookmarks)`

**Change:** Favorites stay the main list; bookmarks are pages to remember. The single bookmark slot is now a list, newest first, with folders (create, rename, delete, file a bookmark in one or take it out) managed in Settings > Sites > Bookmarks. The bookmark button on the fan is off by default (Settings > Controls > Bookmarks turns it on; a library that already saved the switch keeps its choice), and an open page that is only a bookmark no longer shows in the floating button's ring (it stays in Tabs). Stored as `bookmarks` and `bookmarkFolders` in `library.json`; the old single `bookmark` is moved into the list on load. Commands: `set_bookmark` (optional folder), `remove_bookmark`, `move_bookmark`, `add_bookmark_folder`, `rename_bookmark_folder`, `remove_bookmark_folder`; `clear_bookmark` is gone. Eight new strings in all 29 locales, `bookmark.replace` removed, `bookmark.note`, `bookmark.empty` and `fab.saveBookmark` reworded, machine-drafted. `docs/wiki/ui-design.md`, `security.md` and `paywall.md` updated.

### fix(ui): collector table filter chips are pills again, not tall ovals

**Area:** `fix(ui)`

**Change:** The "All" and option chips above a collector table (Category, Brand, Stock) were 44 px tall and only as wide as their short label, so they rendered as tall ovals. They are now 32 px tall with side padding, and a transparent layer around each keeps the 44 px touch target.

### feat(collectors): the assistant knows client-rendered sites, partial lists and live data

**Area:** `feat(collectors)`

**Change:** The collector assistant's playbook has a new section from the Colombo Stock Exchange work: spotting an app shell, partial client-side paging, unsigned change columns, selectors that survive a deploy (never generated class names), one record fed by several pages, label rows as keys, and live-data schedules. `fetch_page` also takes a `waitFor` selector with `render`, so the assistant can wait for a client-rendered page to fill in before it reads it.

### feat(ai): the collector assistant checks robots.txt and avoids common selector mistakes

**Area:** `feat(ai)`

**Change:** The collector assistant now fetches a site's `robots.txt` first (plain-text pages used to be cut to their first line) and reads only URLs it allows, checks which element holds a `data-` attribute, picks the page view that actually has the fields, keeps abbreviated numbers such as `44.07M` as text instead of reading them as `44.07`, leaves out pictures hosted on undeclared hosts, and treats leaderboard pages as boards (new-on-the-board feed, no "gone" noise). Its test result now reports `duplicates`, so a ticker listed twice is no longer silently dropped. The playbook gained a worked movers-board example.

### feat(collectors): TecRoot price tracker, a collector for a site behind a browser check

**Area:** `feat(collectors)`

**Change:** An official collector: price and stock history for every product on tecroot.lk, a game and audio store in Sri Lanka (about 2,000 products across eight top-level categories, read daily through their pagination). Cloudflare answers the site's plain reads with a browser check, so both of its steps declare `render` and read through the app's browser view of the active profile — which needs the site opened once in a tab of that profile before the first run, and is not available on Windows and Linux, where rendered reads do not exist. Its fixtures come from July and September 2026 copies of the shop's pages and its test runs it against them. The in-built collector assistant learned from it: its playbook now covers sites behind a browser check (ask for the tab, render every step, tell the user to open the site once), storefront platforms such as WooCommerce (selectors, sale prices, stock held in a class), checking a sold-out item before choosing a key, and sizing a crawl so nested categories are not read twice.

### feat(collectors): a Colombo Stock Exchange market board ships as an official collector

**Area:** `feat(collectors)`

**Change:** `market.official.cse-lk` reads cse.lk every hour: ASPI, S&P SL20 and total-return indices with their previous close, turnover and flow figures, all 20 GICS sector indices with turnover, P/E, P/BV and yield, and the stocks that traded recently with price and change. The site is a client-rendered app with a POST-only API, so each of the three steps reads a rendered page (macOS, iOS and Android only; Windows and Linux fail the run by design). Fixture tests cover the crawl, the numbers, the dashboard and the widgets against saved copies of the rendered pages.

### feat(collectors): a Finviz movers board collector

**Area:** `feat(collectors)`

**Change:** `market.official.finviz` reads the Finviz homepage once a day (the movers tables robots.txt allows) and keeps every ticker on the day's board — gainers, losers and unusual volume — with its price, move, volume and signal, so each ticker gets a running price history, the dashboard shows advancers against decliners, the biggest daily moves and a searchable board, and home-screen widgets list the biggest gainers and the tickers you watch. One request per run, tested against a saved copy of the homepage.

### fix(splash): the site name is no longer cut off at the bottom

**Area:** `fix(splash)`

**Change:** The launch splash's site name had a line box exactly as tall as its text and clipped overflow, so the bottoms of letters such as g and p were cut off. The line box is now taller and the label keeps its place above the progress track.

### feat(ai): the page chat can read other open tabs

**Area:** `feat(ai)`

**Change:** The command bar's chat has an "Attach open tab" picker (up to three tabs of the profile you are in). Each attached tab is sent to your own provider as its own redacted snapshot beside the page on screen, shown in the request preview first, so you can ask about several sites at once. Tabs are read-only and for that chat only; changes still apply to the page on screen. Closing a tab or deleting the chat ends the access.

### feat(collectors): free users can switch on one collector at a time

**Area:** `feat(collectors)`

**Change:** Without Pro, one collector can be switched on at a time (it was three); switch it off to turn on another. Pro keeps 25. Export and sinks were already Pro only, in Rust and in the shell. Windows and Linux are unchanged: every feature is unlocked there.

### fix(command-bar): the field takes the keyboard every time the bar opens

**Area:** `fix(command-bar)`

**Change:** The command bar only focused its field the first time it opened, so after that you had to tap the field before typing. It now focuses the field on every opening, so you can type straight away. On desktop it also takes the keyboard back from the page first, so this works after clicking into a site.

### feat(collectors): the collector library looks like the recipe library

**Area:** `feat(collectors)`

**Change:** The collector library now has the recipe library's layout: a search field, a Filters button (source, status and category chips, with the same sheet the recipe library uses), active chips you can remove, and one row per collector that opens its page, where *Add* is. It starts on the official collectors, and your own collectors and community ones are one chip away. A row's logo is the icon of the site the collector reads; a collector that reads several sites shows the folder tile of their icons, as folders do. Missing icons are fetched from the sites once the row comes into view.

### fix(fab): the Collectors button sits at the top of the fan's tool column

**Area:** `fix(fab)`

**Change:** With the Collectors button switched on, it was the fifth button in the lower group of the vertical column. It is now the first button of the column when the main button is in the lower half of the screen. In the upper half, where there is little room above the button, it sits right above the button so it is never the first to scroll off. Hiding it in Settings still works.

### feat(collectors): collectors recognise blocked sites, retry, and can be unstuck

**Area:** `feat(collectors)`

**Change:** A collector turned away by Cloudflare, Akamai, DataDome, Imperva, HUMAN, AWS WAF, Vercel, Sucuri or Anubis now says so ("Cloudflare showed a browser check instead of the page...") instead of "found 0 items" or "layout may have changed". A page is tried up to four times with a growing pause that honours `Retry-After`; a page that is turned away is skipped and the crawl goes on, but three in a row end it and keep what was read. A failed run is tried again after 15 and 45 minutes (a block waits a full interval). *Run now* replaces a run that has made no progress for four minutes, and no run can hang for more than an hour and five minutes. Rendered steps wait out a protection's non-interactive browser check. Requests send a `Mozilla/5.0 (compatible; OpenMedia/...)` user agent, `Accept-Language`, gzip, brotli and HTTP/2. Nothing solves captchas, imitates a browser or falls back to a browser read on its own.

### feat(collectors): the collector assistant lives in the command bar chat

**Area:** `feat(collectors)`

**Change:** The separate collector assistant screen is gone. In Chat mode, a request like "track the price of every laptop on this shop" opens the collector assistant inside the command bar, with its steps, the proposal card (what it reads, the test result, the widgets, the dashboard pages on demand) and Accept / Discard. It needs no open page, and the field takes up to 1,500 characters for collector requests (the page chat keeps 400). *Create with the assistant*, *Edit with assistant* and the chat's *Collect data from this site* button open it in any language. Closing an assistant opened from a dashboard no longer returns to that dashboard page; accepting opens the new dashboard as a tab.

### fix(collectors): Back from a collector dashboard returns to the page it was opened from

**Area:** `fix(collectors)`

**Change:** Opening a dashboard from My collectors, the collector library or the assistant used to close every page under it, so Back (the arrow, the edge swipe or Android's button) landed on the site. The dashboard now opens above those pages, which stay mounted beneath it: Back returns to the collector page, then to Settings. Widgets, the assistant and Share a collector opened from the dashboard return to it. A dashboard opened from Tabs is still a tab, and Android's Back now closes it instead of leaving the app.

### feat(collectors): redesign the collector widgets

**Area:** `feat(collectors)`

**Change:** Home-screen widgets (iOS, Android) and their previews in the Widgets screen and the collector assistant share one look in the app's own colors: a header with the widget name and the age of the saved data (amber when stale), the change as a tinted pill with an arrow, a trend chart with a filled area and an end point, metrics as tiles, ranked rows with dividers, and a clear icon and hint when a collector is off, broken or has no data. The widget snapshot (schema 2) is unchanged.

### feat(collectors): add collectors from the library to My collectors, and remove them there

**Area:** `feat(collectors)`

**Change:** *Add* in the collector library puts a collector on the My collectors page, where it is switched on and off. Every row there now has *Remove*; a library collector goes off the page and keeps its saved data, one of your own is deleted. Collectors you had switched on or run before stay on the page.

### fix(collectors): the collector pages use the same side margins as the rest of the app

**Area:** `fix(collectors)`

**Change:** The collector list, library, widgets, assistant and item pages added their own padding inside the page's, so their content sat twice as far from the edge as other pages. They now use the page's own margins, and the collector list's on/off switch looks like the app's other switches.

### fix(collectors): the dashboard, tools and share screens match the rest of the app

**Area:** `fix(collectors)`

**Change:** A collector's dashboard now has the same header as other pages, and its menu, interval choice and remove confirmation are bottom sheets like the ones in Settings. Export and sinks are a full page with the usual switches and choices instead of a custom overlay, sharing a collector from the dashboard opens the guided Share a collector page, and inputs, selects, notices and cards across the collector screens use the app's shared styles.

### fix(collectors): Turn on reacts, and the collector buttons match the rest of the app

**Area:** `fix(collectors)`

**Change:** In the collector library, *Turn on* now shows that it is working, then becomes *On* (and, on a collector's page, *Open dashboard*); a failure such as the limit of active collectors is shown next to the button, and a Pro-only action opens the paywall. The library list uses the same rows as the rest of the app. The buttons across the collector screens use the app's shared button styles.

### fix(collectors): redesigned collector screens, working home-screen widgets, a Collectors button for the floating menu

**Area:** `fix(collectors)`

**Change:** The collector screens are redrawn to match the rest of the app: a list of running and idle collectors with a switch each (the actions moved into the dashboard's More menu), a dashboard with a compact header, scrollable page tabs and clearer stats, charts, rankings, a phone-friendly catalogue and item pages, widget previews that look like the real widgets, and a conversational assistant screen. Home-screen widgets showed "Open OpenMedia" forever until a default was chosen: the snapshot now always names a widget to show, the iOS widget no longer requires a configuration before it can draw, the Android pin request carries its widget id, the Android picker no longer resets the choice when a header is tapped, widgets re-render on resize, and the layouts draw real rows, tiles and trend lines. Settings > Controls > Floating button menu has a new *Collectors button* switch (off by default).

### feat(settings): recipes and collectors grouped, and a page to share a collector

**Area:** `feat(settings)`

**Change:** Settings → Sites, recipes and collectors now shows two cards: *Recipes* (Recipes, Recipe library, Share a recipe) and *Collectors* (Collectors, Collector library, Widgets, Share a collector). The new *Share a collector* page lists your own collectors, previews the exact definition, and sends it through the same GitHub flow as a recipe; readings and history are never part of it. The share progress, account and thanks steps are shared between both pages (`ShareParts.tsx`).

**Verified:** `ts:check`, `lint`, `format:check`, Vitest for the sheet store, i18n and library. **Not verified:** on an iOS, Android or desktop device.

### fix(pages): the back swipe uncovers the page Back goes to, never the site

**Area:** `fix(pages)`

**Change:** Swiping back from a Settings part, from Folders, Favorites or History opened from Tabs, from a recipe in the library or from a collector in the collector library let the site show through for a moment: the page you were coming from was gone or swapped in place, so nothing sat under the page being dragged. The earlier page now stays mounted and `inert` under it (`Screen` takes `inert`), and `sheetParent` also records Tabs, so Back from Folders, Favorites or History goes to Tabs. History opened from Tabs now has a back arrow and returns to Tabs. The back button of a recipe in the library no longer goes through `backTarget`, which is removed.

**Verified:** Vitest with jsdom (a new dev dependency) drags, cancels and commits real touch events on each stack (`pageStack.test.ts`); the store tests cover the parent of each Tabs child. **Not verified:** on an iOS or Android device.

### feat(collectors): rebuilt as data scrapers with dashboards, widgets and an assistant

**Area:** `feat(collectors)`

**Change:** Collectors are rebuilt from scratch. A collector is now a small crawl of a site or API (HTML selectors or JSON paths, no script) that runs while the app is open on an interval the user picks (15 minutes to 30 days), keeps only the changes to the fields it tracks, and shows them on its own dashboard: stats, trend charts, rankings of the biggest drops, a feed of what changed, a searchable catalogue and a page with the full history of every item (watch an item to follow it). Phone widgets (Android App Widget, iOS WidgetKit; stat, sparkline, metrics, ranked list and watchlist templates) draw a snapshot the app writes, and the user chooses which collector a widget shows. The in-built assistant writes and edits whole collectors, dashboards and widgets: it fetches and tests against the real site, shows a preview of the dashboard over the test data, and saves nothing until the user accepts (Pro). The first official collector tracks every product and price on nanotek.lk. Pro keeps export and sinks to the user's own HTTPS endpoint or PostgreSQL/MySQL database. Local collectors can be shared as a pull request; only the definition is sent. Removed: single-value `http`/`page` collectors, on-page widgets, HTML dashboards, the start-page widget and native widget extraction. Existing collector data is cleared on first open; sink settings are not carried over.

### feat(settings): Floating button menu split into Browsing and Page tools

**Area:** `feat(settings)`

**Change:** Settings > Controls > Floating button menu now has two titled groups, each with a short description: *Browsing* (Usage, Tabs, History, Profiles, Bookmarks) and *Page tools* (Video controls, Dark mode, Color picker, Technology detector). The Bookmarks row note is gone, covered by the group description (`settings.fanBrowsing`, `settings.fanPage` and their `Note` keys, machine-drafted in all locales). `GroupLabel` takes an optional `note`.

### fix(settings): an OpenMedia Pro row on the first page of Settings

**Area:** `fix(settings)`

**Change:** App Review 1.0.9 could not find the in-app purchases: the only way in was a card inside Settings > AI Assistant. A new `ProRow` (`src/features/paywall/ProRow.tsx`) now opens the purchase page from the top of the Settings list on a phone or iPad and the top of General on desktop. It is hidden once Pro and on Windows and Linux (no store). The AI Assistant card uses the same component. The shipped 1.0.9 (1039) binary declares no `UIBackgroundModes`, so nothing changed for the background-audio finding.

### fix(settings): the Open GitHub button stays on one line

**Area:** `fix(settings)`

**Change:** In Settings > Report an issue the *Open GitHub* button wrapped onto two lines beside the note. It no longer shrinks or wraps; the note takes the squeeze.

### feat(settings): one titled section for the fan's switches

**Area:** `feat(settings)`

**Change:** Settings > Controls now groups the Bookmarks, Color picker and Technology detector switches with the new fan button switches under one *Floating button menu* title, with a note saying what the switches do (`settings.fanButtons`, `settings.fanButtonsNote`, machine-drafted in all locales). `docs/wiki/ui-design.md` updated.

### feat(fab): hide any fan button in Settings

**Area:** `feat(fab)`

**Change:** Settings > Controls gains a switch for each of the floating button's fan buttons that had none: Usage, Tabs, History, Profiles, Video controls and Dark mode. Settings and Incognito cannot be hidden. The choice is stored as `fanHidden` (`set_fan_button_hidden`, names checked in Rust). `docs/wiki/ui-design.md` updated.

### feat(recipes): reviewed community recipes are exempt from the script policy

**Area:** `feat(recipes)`

**Change:** Bundled community recipes may carry scripts that click and navigate and `videoMenu` rules, as official ones do. Only official recipes may carry `sponsorBlock` and `dislikeCount`. Shared and imported recipes are still held to the script policy. The change is in the app only; the share Worker still scans shared submissions.

### fix(linux): keep the edge handle visible

**Area:** `fix(linux)`

**Change:** The floating button stays visible while being dragged beyond the edge, so it can be tucked and restored without resizing the window.

### fix(linux): keep the floating button visible while moving

**Area:** `fix(linux)`

**Change:** Moving or holding the floating button no longer waits for a page picture before its visible area follows the button.

### fix(linux): keep the live page visible and interactive

**Area:** `fix(linux)`

**Change:** Fix stale page content and misplaced clicks when switching pages on Linux with X11. The current page now remains visible and usable without opening the floating button first.

### fix(fab): the page picture is taken at the press on Linux too, and the page keeps its width

**Area:** `fix(fab)`

**Change:** Linux took the picture of the page the overlay dims on demand, after the overlay had opened, so the dimming showed over a strip of the window before the page was under it (a hold showed only the button's column gray first). It is now taken when the button is pressed, as on Windows, and drawn where the trimmed page is rather than stretched over the whole page area. The trim also lands on an 8 px grid, so the half pixel by which a held button's centre differs from its resting one no longer changes the page's width. Checked in a Plasma session in a VM, frame by frame: a hold now dims the whole window at once. A quick tap, which leaves no time to take the picture before the command bar opens, is unchanged: the dimming still takes about four frames to appear.

### fix(fab): the page no longer reflows when the floating button is pressed on Linux

**Area:** `fix(fab)`

**Change:** On Linux the page is made narrower around the floating button so the button stays reachable, and the page was fitted to the button's size at that moment: pressing the button made it grow, so the page shrank by about 10 px and reflowed at every tap and hold. The page is now fitted around the size the button has held (`layout::steady`), so a press changes nothing. Measured on a Plasma session in a VM with the page's own viewport: 712 px wide at rest, 702 px during a hold before; 700 px throughout after. Dragging the button still moves the trimmed area and reflows the page; the layout work for that is not done.

### feat(windows): a plainer, branded installer

**Area:** `feat(windows)`

**Change:** The Windows installer no longer asks you to click through a welcome page, a license page and a folder page: it opens on a progress bar, installs for the current user, and ends on a finish page with the OpenMedia sidebar, "Run OpenMedia" and a desktop shortcut. Its header and sidebar carry the OpenMedia mark. Built and clicked through on a Windows PC.

### fix(fab): no gray circle for a second after the hold on Windows

**Area:** `fix(fab)`

**Change:** Holding the floating button opened the fan, but the page was not hidden until its picture was taken, and `CapturePreview` took about 1.5 s on a Windows 11 PC. Meanwhile the fan's dimming showed through the button's hole as a gray circle over a bright page, and the fan's buttons were hidden under the page. The page's window is now printed (`PrintWindow`, about 170 ms in the same test), and `CapturePreview` only answers where printing fails. Timed on the PC with the log of the Rust side; the hold was driven with real mouse input.

### fix(fab): no gray circle when the floating button is tapped again at once (Windows)

**Area:** `fix(fab)`

**Change:** Tapping the button several times in a row showed the old gray circle for a frame or two each time the command bar opened again. Found with 10 taps in under 2 seconds, frame captures and a trace of the native side: (1) the picture of the page was taken anew at every press, and an overlay opening meanwhile waited behind it with the page still shown; a picture taken at a press or left by an overlay that just closed is now reused for 700 ms. (2) The page was shown again at the end of an overlay's closing while a tap was already opening the next one; it now stays hidden then. (3) The command bar's dimming appeared at once; on desktop it now fades in after 50 ms, by which time the page is hidden. Re-run on the PC: 10-tap bursts, mixed taps and holds, single taps, single holds: no gray circle.

### fix(deps): cross-spawn and cookie updated for two security advisories

**Area:** `fix(deps)`

**Change:** `cross-spawn` 7.0.6 to 7.1.2 (a development tool that runs the linter; Windows batch-file command injection) and `cookie` 0.18.2 to 0.18.3 (private cookie nonces can repeat in forked processes; used by Tauri). The `glib` advisory stays: its fix is in gtk-rs 0.20, while Tauri's Linux stack uses 0.18 and has no newer release; OpenMedia does not use the affected `VariantStrIter`.

### fix(fab): the hold animation on Windows (stray ring and dash, hard shadow, black focus ring)

**Area:** `fix(fab)`

**Change:** Four glitches in the floating button's hold, found by frame captures on the Windows PC. (1) A smaller ring and a short blue dash showed inside the live ring: the picture of the page taken at the press held the shell's own button (printing a window with a hole shows what shows through it), and it sat under the live, larger button. The holes are now painted over in the picture with the colour round them (`layout::fill_holes`, unit-tested). (2) A dot appeared at the top of the ring as the hold began: a zero-length dash still draws its round cap in Chromium; the ring now fades in with its first bit. (3) The soft shadow was cut off along the hole's edge as a hard gray ring: on Windows and Linux (`data-platform="desktop"`) the shadow stays inside the hole. (4) The browser's dark focus ring showed after the fan was closed with the keyboard; the button now has an accent focus ring. Checked frame by frame on the PC: hold, fan open, close with Escape.

### fix(fab): a press whose page picture failed leaves nothing for the overlay to rely on

**Area:** `fix(fab)`

**Change:** The picture taken when the floating button is pressed was counted as ready even when no page (or only some) could be pictured, so the overlay then skipped its own capture and hid the page over nothing. It now counts only when every page in front was pictured; otherwise the shell's pictures are cleared and the overlay takes its own, as before. The rule is a unit test (`pictured_all`); a real capture failure was not forced on the Windows PC.

### fix(fab): the button stays and no gray disc shows as an overlay opens or closes on Windows

**Area:** `fix(fab)`

**Change:** The picture of the page that sits under the fan and the command bar is now taken when a control is pressed (the floating button grows), not when the overlay asks for it, so the overlay opens over a picture that is ready: the dimming fades in over the picture, the button never blinks out, and no gray disc shows through its hole (it did, then blinked, when the picture was taken on demand). On closing, the page stays hidden behind its picture until the dimming has faded out (260 ms), and the picture is kept 60 ms more after the page is shown. A press that opens nothing (a drag) drops the picture after 1.5 s. Windows only. Checked on the Windows PC with real mouse input and frame captures of a release build: tap, hold, closing with Escape, each frame by frame.

### fix(fab): no gray disc over the button when an overlay opens on Windows

**Area:** `fix(fab)`

**Change:** A tap on the floating button (command bar) or the end of a hold (fan) showed the overlay's dimming through the button's hole, as a gray disc, until the page's picture was taken and the page hidden. The holes are now closed just before the picture is taken, so the page covers the button for that moment (about one frame) and the overlay then opens clean. Checked on the Windows PC with real mouse input and frame captures of a release build: tap, hold, and the button coming back after Escape. The button blinks out for that one frame.

### fix(fab): a window shape Windows refused is tried again

**Area:** `fix(fab)`

**Change:** Windows remembers the hole shape it gave each page so an unchanged one is not applied again. It was remembered before the main thread applied it, so a shape the system refused (or a window it could not find) was skipped from then on and the floating button stayed covered. It is now recorded only after `SetWindowRgn` accepted it, and a region the system refused is deleted. Checked by clippy on the Windows target, not on a Windows machine.

### fix(fab): the floating button no longer vanishes or leaves a white square on Windows, and is drawn on Linux

**Area:** `fix(fab)`

**Change:** On Windows the page sits above the shell with a hole cut where the floating button is, and the hole trailed the button. While it was dragged or held, the page covered it and the old hole showed the shell's white. Three causes: a held button's hole (99 px) was past the limit for a round hole and was cut as a rounded square with white corners; every report of the button's place ran a whole view sync (media, keyboard, view placement) instead of only moving the holes; and the hole was measured when the hold's grow transition started and ended, not during it. The holes now follow the button every frame of a transition, only the holes move while nothing else changes, and Windows no longer re-applies a window shape or size it already has. On Linux, run in a SteamOS VM (X11 under Xvfb), the button was never drawn at rest: the page view's window shape only decides where clicks go, GTK still painted the page over the button. Linux now trims the page around the button, as it already did on Wayland, and the shape code is removed. macOS, iOS and Android are untouched. Checked by type, lint, unit tests, a Windows cross-compile with clippy and, for Linux, by running the app in the VM; not on a Windows machine.

### fix(tabs): a Manage folders button on the Tabs page, and folder icons no longer print their name

**Area:** `fix(tabs)`

**Change:** The Tabs page has a *Manage folders* button under Quick access that opens the folders page (Back returns to Tabs; from Settings it still returns to Settings). A folder's icon is stored as a glyph name, so a folder with a chosen icon showed that name in front of its own ("money Work") in the Add to folder dialog and in the favorite editor's Folder picker. The dialog now draws the folder's tile, as the Tabs list does, and the picker shows the folder's name alone. Checked by type, lint and tests only, not on a device.

### fix(tabs): an Add to folder button instead of dragging sites onto each other

**Area:** `fix(tabs)`

**Change:** Dragging a site onto another to make a folder (#412) was unreliable and is removed, together with its hold-and-drag code. Every open tab and every favorite on the Tabs and Favorites screens now has a folder button that opens "Add to folder": pick an existing folder, type a name to start a new one (it proposes "Folder", "Folder 2", ...), or, for a favorite already in a folder, choose "No folder". An open tab filed this way becomes a favorite at its site with the page as its landing page. Tabs reorder with the arrows or by holding and dragging, as before #412. Two new strings in all 29 locales, English for now. Not driven on a device: the dialog and its buttons are checked by type, lint and logic tests (`fileInFolder`) only. PR #413.

### fix(fab): no titles beside the fan buttons

**Area:** `fix(fab)`

**Change:** The fan no longer draws a text title beside its buttons. The incognito button's "tap to leave" title ran into the title of the site button next to it; the favorite, folder and open-tab titles are gone with it. Every button keeps its accessible name. The `fab.leaveIncognitoHint` string is removed from all locales.

### feat(desktop): keyboard-first onboarding, shortcut conflicts refused, drag a site onto another to make a folder

**Area:** `feat(desktop)`

**Change:** (1) Keyboard shortcuts: recording keys that another action already uses, or that begin or continue another action's sequence, now shows an error under that row and leaves the bindings alone; before, the new keys were taken from the other action and ran the new one. Chords the system owns show the same kind of error. (2) The first-run guide on desktop opens with three keyboard-first steps (the browser is keyboard first, the shortcuts you reach for with the keys now bound, Standard, Vim and Emacs key sets) before the floating-button steps; phones keep the old guide. (3) On the Tabs and Favorites screens, hold a site and drop it onto another site or a folder to put them in a folder: a loose pair becomes a new "Folder" (renamed in Settings > Folders), a site dropped on a folder, or on a favorite in one, joins it. An open tab dropped this way becomes a favorite at its site with the page as its landing page, as saving windows as a folder does. Open tabs still reorder by dragging toward the top or bottom of a neighbor; the middle of a row groups. New strings are English in all 29 locales, not yet translated. Not run on a device: the drag gestures (covered by logic tests of `groupIntoFolder` only, not driven with a pointer, including the tap after a drop), and recording a `Mod` chord another action uses (the menu bar is silenced while recording, `checkBinding` is unit tested; the Command key is also unreliable over VNC in the Tart VM). PR #412.

### feat(import): redesigned import screen, and Dia

**Area:** `feat(import)`

**Change:** Settings > Import from another browser lists browsers as rows in grouped cards (initial tile, name, folder path on one line, *Copy path* chip, arrow) instead of stacked pill buttons with loose text, folds the folder help into a collapsible section with a proper disclosure arrow, and puts the file picker in its own dashed card. Errors and the locked-passwords notice are tinted notes (the error text was using an undefined color). Dia (macOS) is now a known Chromium browser: it is detected, its folder is offered in the picker (`~/Library/Application Support/Dia/User Data`) and its saved logins are read through the `Dia Safe Storage` Keychain item. Layout checked by type and lint only, not on a device.

### feat(import): choose a browser's folder when the app cannot see it

**Area:** `feat(import)`

**Change:** The Mac App Store and TestFlight build is sandboxed, so the list of browsers it can read directly is empty. Settings > Import from another browser now also lists the known browsers with where each keeps its folder and a *Copy path* button; tapping one opens the system's folder picker in that folder (`import_from_folder`, `import_folder_choices`, `browsers::read_folder`), and the folder's bookmarks, history and search engine go into the same preview. Passwords are not read from a folder (counted, with the browser's CSV export as the way in). Desktop only. Selected-folder access under the real sandbox entitlements, and Safari under macOS privacy protection, are not verified.

### feat(settings): choose the mode the command bar opens in

**Area:** `feat(settings)`

**Change:** Settings > Browsing has a new "Command bar opens in" choice under Start page: Auto (the default, unchanged behavior), Link, Search or Chat. Stored in `library.json` as `commandBarMode` (`set_command_bar_mode`); a library saved before the setting opens in Auto. Chat is Pro: without Pro its row shows a crown and opens the paywall, and a saved Chat choice opens the bar in Auto until Pro is active. The bar now starts every opening from this mode instead of keeping the last one picked in it. Two new strings in all 29 locales, machine-drafted.

### docs(wiki): testing the macOS desktop build in a Tart VM

**Area:** `docs(wiki)`

**Change:** New page [VM Testing](docs/wiki/vm-testing.md): how to boot a macOS VM headless, drive it with real pointer and keyboard input over VNC, find shell controls through the accessibility tree and send a debug `.app` in, without touching the host desktop; the input quirks measured on a macOS 27.2 guest and what a VM cannot show. `AGENTS.md` points to it.

### fix(siteview): pages can be clicked and scrolled again on macOS 27

**Area:** `fix(siteview)`

**Change:** On macOS 27 the site view showed the page and answered hover, but nothing on it could be clicked and it could not be scrolled. AppKit 27 no longer asks the `hitTest:` replacement the shell installs when it routes a click, a drag or a scroll: a block in its hit-testing compatibility layer calls the original `WKWebView` implementation, which answers the shell (always topmost, transparent) for every point, so the shell took each event and swallowed it. `shell.rs` now also hooks the event methods (`mouseDown:`, `mouseDragged:`, `mouseUp:`, the right and other buttons, `scrollWheel:`, pinch, smart zoom, rotate, swipe, gesture begin and end) on the shell's class; an event that reaches the shell where the shell drew nothing is passed to the web view under the pointer, a press also gives that page the keyboard, and its drags and release follow it. The key window's presses, drags and releases are given to the page from an `NSEvent` local monitor before AppKit dispatches them, because dispatched alone the first press on a page after typing in one of its fields was dropped; the method hooks stay for a press that arrives while the window is not key. Inside the shell's own regions (floating button, fan, command bar, sheets) nothing changes. `docs/wiki/platform-support.md` (The macOS site view) and the roadmap decision log describe the cause and what was checked.

**Verified:** a debug `.app` (ad-hoc signed, frontend embedded, nothing installed or uploaded) in a Tart VM running macOS 27.2 (build 26B123; the reporting Mac runs 27.2.1) with real pointer events from the VM's VNC server. Before: every page counter stayed at 0 for clicks and wheel notches and the log showed `mouseDown:` and `scrollWheel:` arriving at the shell. With the method hooks alone: two clicks gave `mousedown`, `mouseup` and `click` 2 each, eight wheel notches moved `scrollY` to 80, typing reached a field, a link click navigated, a drag selected text, a right click opened the page's context menu, the floating button still opened the command bar and a click on its backdrop closed it; on Wikipedia a link click navigated and the wheel scrolled, and on Apple Music a click on *Radio* changed the route. That build lost the first click on a page after typing in one of its fields (one click in 5 of 6 rounds; a Safari control lost none); with the event monitor added, 30 clicks in ten such rounds all arrived, and a link click, a right click, a drag selection, wheel scrolling and the floating button were checked again on the fixture page (Wikipedia and Apple Music were not). **Not verified:** macOS 26 and earlier, trackpad gestures (pinch, swipe, momentum), the cursor shape over a page, tiled windows, a signed or TestFlight build, and the Mac the report came from. What inside AppKit swallowed the press was not found; the monitor avoids it without depending on that.

### chore(updater): remove over-the-air web updates; keep desktop self-update

**Area:** `chore(updater)`

**Change:** The signed web-bundle channel (`src-tauri/src/ota/`, the `ota` release, the web key, `ota_status`/`ota_confirm`/`ota_check`) is gone; every change ships as a new app version. Desktop self-update stays, simplified: `app_info` replaces `ota_status`, Settings → Updates is a version and a Check/Install button and is hidden on store builds, and `yarn ota` became `yarn updater` with `keygen`, `app`, `manifest` and `notes` only. `.github/workflows/ota.yml` is now `release.yml` (tag-triggered installers and `latest.json`), `tauri.ota.conf.json` is `tauri.updater.conf.json`, and the key folder is `~/.openmedia/updater`. The `ring` and `flate2` dependencies are dropped. `docs/wiki/updates.md` rewritten.

### fix(siteview): a video no longer leaves a zoomed native player over the app after the phone is locked (iOS)

**Area:** `fix(siteview)`

**Change:** After locking the phone while a video played, coming back could leave the video zoomed in under a native player layer, with the app's controls below it and nothing tappable until the app was closed. The recovery that closes native players (`closeAllMediaPresentations`) ran only after `protectedDataWillBecomeUnavailable`, which iOS does not always send (no passcode, or an unlock within a moment). It now runs after every return from the background (`leftForBackground`, set on `didEnterBackground`), unless the reader left a video in fullscreen on purpose, and repeats at 0, 0.3, 0.8, 1.5 and 3 s because one call straight after the app is active comes before the screen has restored the layer. The page reload for a half-finished player layer still needs a lock, so going Home and back does not reload a page.

**Verified:** the Swift plugin type-checks for `aarch64-apple-ios-sim`. **Not verified:** on a phone. The bug was not reproduced (the Simulator has no lock-screen player or picture-in-picture), so this is a fix for the one gap found in the recovery code, not a confirmed fix of the report. If the zoomed state still appears after this build, it is not WebKit's restored presentation and the next place to look is the page's own fullscreen request.

### fix(siteview): picture-in-picture and keep-playing no longer promise what a platform cannot do, and the small player is off until asked for

**Area:** `fix(siteview)`

**Change:** A test of every path found why both worked only sometimes. iOS: `UIBackgroundModes: audio` was removed for App Review 1.0.4 (#336), so iOS freezes the app seconds after it is left; neither keep-playing nor a picture-in-picture window can be promised there, so the iOS shell shows neither switch and Rust gives the plugin empty lists (`offered`; saved lists are kept). The iOS guard that keeps videos from offering picture-in-picture now also covers videos in open shadow roots, runs at injection and from a 2.5 s sweep, and never touches a video already in a window. Android: a site that keeps playing now holds a `mediaPlayback` foreground service whose notification is Pause while playing and Play while paused (without a service the OS froze the process after seconds to minutes); a page paused from it stays with the service until the app returns, and returning clears the hold without playing; a held page's media is paused again when it starts playing later or its page reloads, the view's pause no longer waits for the page's answer, the app's away state reaches the feed player as on iOS, and delayed runnables no longer touch a closed page. macOS: a page that does not answer the picture-in-picture check in time is no longer suspended (that closed the window), a held page is paused again on a later poll, and picture-in-picture is off per site in every frame (`desktop/pip_guard.js`; a frame asks its top page over `postMessage`) with a switch in the favorite's editor. Windows and Linux are unchanged: picture-in-picture is left to the web view and has no switch. "Drag a video down to shrink it" is off by default (saved choices are kept). `docs/wiki/platform-support.md`, `security.md` and `site-runtime.md` updated, including a wrong claim about iframes on macOS.

**Verified:** Vitest, `cargo test --workspace` (676 + 55), clippy and fmt, the Swift plugin type-checked for `aarch64-apple-ios-sim`, the Kotlin plugin built with 36 JVM tests and the merged manifest checked, the Android service started on the emulator from the app's own uid, the iOS guard, the desktop guard (top frame, iframe, nested frame) and the hold/resume/pause-then-play scripts run in jsdom/Node harnesses, and the desktop guard in a real macOS `WKWebView` (top frame, same-origin iframe, shadow root, a video added later). **Not verified:** a physical iPhone, a live app on macOS, whether WebKit honors `disablepictureinpicture` for the system window, a cross-origin iframe, the Android Play action on a device or through a real keep-playing page; on a feed page the paused current video can still be restarted by the feed player's next settle after the app returns. Play Console needs the media-playback foreground service declaration for the Android build.

### fix(siteview): on Linux the floating button floats over the page, and the fan no longer blanks it

**Area:** `fix(siteview)`

**Change:** Same two bugs as the Windows fix, on Linux: the page was trimmed around the floating button (the site re-laid out when it moved) and hidden behind every overlay. On X11 the page view's window is now shaped with a hole where each control is (`cut_holes`); a Wayland session, which ignores window shapes, still trims. Before an overlay hides the pages, a snapshot of each (`webkit_web_view_get_snapshot`) goes to the shell as `siteview:backdrop`, on both. `Clearance::Trim` is gone: `Cut` falls back to `fit_page` per view when `cut_holes` fails. Compiled and clippy-clean on Linux in a container; not run on a Linux desktop.

### fix(siteview): the screen stays on while a video plays (iOS, Android)

**Area:** `fix(siteview)`

**Change:** The phone no longer goes to sleep during a video. While the page in front plays a video in view (full screen or at least 15% of the screen, muted or not), iOS disables the idle timer and Android sets `FLAG_KEEP_SCREEN_ON`; both are released when the video stops, the app is left, a new tab covers the page or the page is closed. `docs/wiki/platform-support.md` updated.

### fix(siteview): on Windows the floating button floats over the page, and the fan no longer blanks it

**Area:** `fix(siteview)`

**Change:** Windows trimmed the page around the floating button, so moving the button resized the page and the site re-laid out, and any overlay (the fan, the command bar) hid the page and left a blank window behind it. The page now keeps its full size and has a hole cut in its window where each control is (`layout::holes`, `SetWindowRgn`), round for a button. Before an overlay hides the pages, the plugin takes a picture of each (`CapturePreview`) and sends it as `siteview:backdrop`; the shell draws it under the overlay (`PageBackdrop`), so the page shows behind the fan. Linux still trims. `Clearance` replaces `CLICK_THROUGH`. Not run on Windows: it compiles and passes clippy for `x86_64-pc-windows-gnu`, and the hole geometry has unit tests; a Windows machine is needed to check the holes, the picture and the delay before the pages hide (60 ms).

### feat(fab): tapping the bookmark button on the bookmarked page asks to remove it

**Area:** `feat(fab)`

**Change:** When the page in view is the saved bookmark (the button shows the filled glyph), a tap asks "Remove this page from your bookmarks?" with Cancel and Remove; Remove clears the slot (`clear_bookmark`). One new string (`bookmark.removeConfirm`) in all locales, machine-drafted. `docs/wiki/ui-design.md` updated.

### fix(fab): the bookmark button saves on tap, opens Settings on hold, and can be switched off

**Area:** `fix(fab)`

**Change:** The fan's bookmark button now always saves the page being shown on a tap; holding it opens Settings > Sites, where the saved page can be opened, replaced or removed. On a favorite site, while incognito, or with no page open it stays for the hold only. Settings > Controls gains a *Bookmarks* switch (`bookmarkButton`, `set_bookmark_button`, on by default) that removes the button. `fab.openBookmark` and `fab.saveBookmarkHint` removed; `settings.bookmarkButtonNote` added and `bookmark.note` rewritten in all locales, machine-drafted. `docs/wiki/ui-design.md` updated.

### chore(ota): refuse a web bundle when native code changed since the version was set

**Area:** `chore(ota)`

**Change:** `yarn ota web` now skips publishing, and names the files, when Rust, a plugin or a capability changed after the current `version` was set, since apps on that version may lack what the new shell calls; `--force` overrides. `yarn ota` with no command means `yarn ota web`. The workflow checks out full history so the check works in CI. `docs/wiki/updates.md` updated.

### feat(settings): Report an issue opens a pre-filled GitHub issue

**Area:** `feat(settings)`

**Change:** Settings > General gains a *Report an issue* row that opens a new GitHub issue (label `bug`) with the bug-report template filled in with the app version and operating system. The app sends nothing itself; the user reads and edits the issue on GitHub before submitting. Three new strings in all locales, machine-drafted.

### feat(recipes): "Only show people I follow" on the social recipes

**Area:** `feat(recipes)`

**Change:** a `following-only` option (content, off by default) on nine recipes. YouTube, Threads, TikTok and Twitch redirect Home to Subscriptions / Following / Following / Following directory; Reddit sends `r/popular` and `r/all` back to Home. Instagram (`/?variant=following`) and Facebook (`/?filter=all&sk=h_chr`, the Most recent feed) need a query on the same path, which `redirect` cannot express, so they use a `script` rule that redirects Home (guarded to 3 redirects in 5 seconds) and follows in-page navigation. X selects the Following tab on `/home`; LinkedIn hides posts labelled Suggested (English label). To make that possible, scripts in `recipes/official/` are no longer held to the script policy (shared and imported recipes still are, in Rust and in the Worker), and the page script now calls and empties `window[Symbol.for('openmedia.cleanup')]` each time it runs, so scripts can undo timers and listeners when the option is switched off. Snapchat, Discord, Telegram and WhatsApp have no following feed and are unchanged. Selectors for X, LinkedIn, Instagram and Facebook are not verified against a logged-in account; the redirect fixtures are address-only.

### fix(feed): stop restarting a video the site paused under an open sheet or dialog

**Area:** `fix(feed)`

**Change:** opening a sheet over a reel (Instagram's share menu) made the site pause the video, and the feed player restarted it every 300 ms, so it stuttered between play and pause. Autoplay is now idle while a visible `[role="dialog"]`, `[aria-modal="true"]` or `dialog[open]` is on the page, and resumes on the next settle after it closes.

### feat(fab): a free bookmark button in the hold menu

**Area:** `feat(fab)`

**Change:** Holding the button now shows a bookmark button in the page column, right after Tabs, free for everyone. Empty, a tap saves the page being shown; filled, it shows the site's icon and a tap opens that exact page (or switches to it if it is open). Settings > Sites > Bookmark shows it and can replace it with the current page or remove it. Stored in `library.json` as `bookmark` (`set_bookmark`, `clear_bookmark`, shell-only; `http(s)` only; the title is cleaned and cut to 80 characters; its site icon survives icon pruning). Hidden while incognito, and Rust saves nothing then. Nine new strings in all 29 locales, machine-drafted.

**Verified:** see the PR. **Not verified:** the fan on a device or simulator; the Rust side was not compiled (see the PR); native-speaker review of the new strings.

### feat(tabs): reopen recently closed sites from the Tabs screen

**Area:** `feat(tabs)`

**Change:** The Tabs screen has a "Recently closed" section under Open sites. It lists up to ten sites closed since launch, newest first: the ones the user closed and the ones the app closed by itself to save memory. A tap reopens the page where it was (or switches to it if it is open again). Resetting a tab to its start page does not list the old page. Kept in memory only (`closedTabs`), never written to disk, and emptied when incognito starts or ends and when history is cleared. The Tabs page now mounts only while open, so its "used … ago" times count from the moment it opened. Five new strings in all 29 locales, machine-drafted.

**Verified:** see the PR. **Not verified:** on a device or simulator; native-speaker review of the new strings.

### feat(settings): the app can start on the search engine's home page

**Area:** `feat(settings)`

**Change:** Settings > Browsing has a new "Start page" choice under Search engine: "The last page I was on" (the default, unchanged behavior) or "<engine> home page", which makes every launch open the picked engine's front page (`https://www.google.com/` for Google, `https://duckduckgo.com/` for DuckDuckGo, and so on). Stored in `library.json` as `startPage` (`set_start_page`); a library saved before the setting keeps opening the last page. Core still opens the start page itself at launch (`Library::start_url`), so the choice applies from the next launch. Four new strings in all 29 locales, machine-drafted.

**Verified:** see the PR. **Not verified:** a launch on a device or simulator; native-speaker review of the new strings.

### fix(siteview): close the native fullscreen video left over after returning from picture-in-picture (iOS)

**Area:** `fix(siteview)`

**Change:** minimizing the app while a short-form video played could, on return, leave the video in a native fullscreen player that covered the app: nothing could be tapped and the floating button was hidden. On return the page's video is now set back to inline (at once, then again after 0.5 s and 1.5 s while WebKit settles), unless a video was already fullscreen when the app was left. Not verifiable in the iOS Simulator; a device is needed.

### fix(siteview): a video playing as the screen locks no longer leaves a native player layer over the app (iOS)

**Area:** `fix(siteview)`

**Change:** after unlocking, the video could sit in a half-sized layer over the app (the floating button half under it, nothing tappable) until the app was restarted. The page that was playing when the screen locked is now loaded again on unlock (after the native players are closed), which removes the layer. The unlock is recognised at `didBecomeActive`, not at the earlier data-available notification, which could arrive first and hide that a lock had happened. Not verifiable in the iOS Simulator; a device is needed.

### fix(siteview): a page frozen by a screen lock is stopped natively and reloaded on return (iOS)

**Area:** `fix(siteview)`

**Change:** after a lock the page could keep its last frame and its sound, take no touch and show the video zoomed, until the app was restarted, and the lock screen's pause did nothing (the page's script was not answering, so no script-level pause could reach it). Media is now also paused natively (`pauseAllMediaPlayback`) whenever it is suspended, native players are closed on lock and after it (`closeAllMediaPresentations`), and on return a page that does not answer a script within 2.5 s is reloaded. Not verifiable in the iOS Simulator; a device is needed.

### fix(siteview): locking the screen during a short-form video stops it, and the lock screen's pause works (iOS)

**Area:** `fix(siteview)`

**Change:** locking the phone while a Reel or Short played kept the video going, the lock screen's pause button was undone at once by the feed player (it restarts any video that stops), and on unlock the app could be left under a zoomed native player with nothing to tap and no floating button. Now a lock (`protectedDataWillBecomeUnavailable`) closes any picture-in-picture window and suspends the page's media unless its site is on the keep-playing list; the app tells pages when it is away (`window.__openmediaAway`) so the feed player never restarts a video while away; and on return native fullscreen is closed (also the `webkitEnterFullscreen` kind, five tries over 3 s) and the page's zoom is reset. Not verifiable in the iOS Simulator; a device is needed.

### chore(store): remove store listing artwork and its render script

**Area:** `chore(store)`

**Change:** deleted `assets/store/` (screenshots, captures, feature graphic) and `scripts/render-store-assets.mjs`, and the matching wiki references. Earlier entries below still name them as history.

### fix(siteview): a page in front is focused, so Reels play without a first tap (iOS)

**Area:** `fix(siteview)`

**Problem:** On a fresh launch a Reel showed a still frame until the reader tapped it.

**Cause:** an untouched web view has no focus (`document.hasFocus()` false) and Instagram's player pauses every video it starts then (its own code, seen with a stack trace on `pause`). One tap gave the page focus.

**Change:** `focusActivePage` makes the page in front the first responder on show, first paint, return to the foreground, uncovering and keyboard hide, and not while the keyboard is up, the shell covers the page or a sign-in window is open. Details: `docs/wiki/platform-support.md#short-form-video-feeds-ios`.

**Verified:** simulator, no tap: `hasFocus` true, 1.80 s of progress in 1.8 s (before: false, 0.03 s); the video kept playing after the app went home and came back; typing in the shell's address field still worked. **Not verified:** a device, a software keyboard.

### fix(recipes): Instagram Reels fit above the bottom bar and no longer show the end of the previous Reel

**Area:** `fix(recipes)`

**Problem:** the name, caption, audio row and buttons of a Reel sat under Instagram's bottom bar, and the end of the previous Reel showed over the top of the next.

**Cause:** the list is `100% - 45px - safe-area` tall (815 px) and each player `100dvh` (894 px).

**Change:** new `reels-layout` option (annoyance, on by default) and rule `reel-fits-slot` (`height: 100%` on the player wrapper chain), scoped to `/reels/` and `/reel/`; fixture `logged-in-reels.html`; recipe 2.4.0.

**Verified:** simulator, logged in: video 815 px in an 815 px slot, lowest overlay row 795 px against the bar at 810 px (before: 894 px video, 874 px), no overlap of neighbors over 6 swipes, 8 fast flicks and 3 back. **Not verified:** a device; Facebook Reels and Stories; a recipe already added keeps its old copy until updated.

### perf(shell): the favorites you are most likely to open next load quietly behind the page in front

**Area:** `perf(shell)`

**Problem:** Most of a page's load time is the site's own server, which the app cannot speed up; every first switch to a favorite waited for it.

**Change:** `warmFavorites` (store) opens the two favorites with the most recorded time in the last 14 days, 2.5 s after the front page has drawn, as ordinary sessions behind it (one `openAll` action focused on the front page). New setting *Preload favorites* (`preloadFavorites`, on by default, all 29 locales). Skipped in incognito, in window layouts, on a blank tab, while anything plays. Details: `docs/wiki/platform-support.md#preloading-favorites`.

**Verified:** Vitest for the prediction; on the simulator the app's web content processes went from 2 to 4 about 2.5 s after the page painted and the front page stayed in front. **Not verified:** the saving when switching, a flash of the warmed page during its open, memory and data on a device, Android and desktop.

### fix(recipes): Reddit's "Get the Reddit app" bar is hidden when logged in

**Area:** `fix(recipes)`

**Change:** `app-sheet` matched `div[id^="configured-xpromo-"]`; the logged-in feed's bar is `rpl-alert-banner#configured-xpromo-…`, so the selector now matches the id prefix on any element (3.0.1). Fixture `feed-with-promos.html` carries it.

**Verified:** on the simulator with the rule installed the bar was gone while scrolling a feed. **Not verified:** a device.

### feat(worker): accept `recipe.performance`

**Area:** `feat(worker)`

**Change:** `openmedia-worker` `src/validate.ts` accepts and canonicalizes `performance` (`adBlock`, `entry`) with the app's rules (one site is the last two labels, stricter than the device's list). Committed in the worker repository, not pushed.

### perf(recipes): a page the site redirects is opened at its final address (`performance.entry`)

**Area:** `perf(recipes)`

**Problem:** YouTube, Facebook, Twitch and WhatsApp Web answer a phone's request for their usual address with a redirect (`www.youtube.com` to `m.youtube.com`), one more round trip and one more secure connection before the first byte, every time the page opens.

**Change:** a recipe may carry `performance.entry` (`from`, `to`, optional `platform`): when the app is asked to open exactly `from` it opens `to`. `open_session` asks `Recipes::entry_for`, so launch, favorites, hub tabs and typed addresses all use it; only an exact address is rewritten, both ends must be covered by the recipe and on one site, and the YouTube, Facebook, Twitch and WhatsApp recipes mark theirs `mobile` because a computer is not redirected. Format: `docs/wiki/recipe-format.md#performance`.

**Verified:** `cargo test recipes::` (schema, validation, platform and exact-address cases). iPhone 17 Pro Max simulator, with the updated YouTube recipe installed: the page was opened at `https://m.youtube.com/` (native log), and load to first commit took 0.65 to 0.73 s against 0.92 to 0.99 s through `www.youtube.com` (three runs each, alternated). **Not verified:** a device; Facebook, Twitch and WhatsApp end to end (their redirects were read with `curl` and an iPhone user agent); the Worker's `validate.ts` still refuses a shared recipe that carries `performance`. A recipe already added from the library keeps its old copy until it is updated there.

### perf(recipes): a recipe can leave the ad blocker's element-hiding rules off for its site (`performance.adBlock`)

**Area:** `perf(recipes)`

**Problem:** The ad blocker's lists carry about 37,000 element-hiding rules (`css-display-none`). On Instagram, whose ads are posts in its own feed, they hide nothing and slow every page: first contentful paint 735 to 841 ms with every list, 557 to 615 ms without those rules, 432 to 470 ms with no lists at all (three runs each, iPhone 17 Pro Max simulator). YouTube and Reddit showed no measurable difference.

**Change:** `performance.adBlock.elementHiding: false` in a recipe. `open_session` asks `Recipes::skips_element_hiding` and passes the native side `AdBlock::rule_lists_without_hiding`: each list's id plus `-net`, the same rules minus the `css-display-none` ones, derived from the full file once and cached beside it. The iOS and macOS stores keep both versions of a list while either is asked for (`ruleListBase`, `is_kept_in_store`), otherwise opening Instagram would delete the lists every other site uses. The Instagram recipe sets it. Request blocking is untouched. Switching ad blocking off and on in Settings keeps such a page on the variant lists on iOS (`OpenRequest.element_hiding`, `SetContentRuleListsRequest.variants`); on macOS the full lists apply again until the page is reopened, Android has one list set for all pages.

**Verified:** `cargo test` (variant content, cache cleaning, store keep rule), `cargo clippy -D warnings`; with the feature built in, on the simulator, four alternated runs of Instagram: first contentful paint 551 to 625 ms with `elementHiding: false` and 735 to 832 ms without. **Not verified:** a device; Android; macOS; that no ad slot Instagram shows is now left visible (none was seen).

### fix(recipes): Instagram's "Use the app" bar above the tab bar is hidden when logged in

**Area:** `fix(recipes)`

**Change:** the Instagram recipe's `app-prompts` option gains `use-the-app-bar`, which hides the fixed strip (a button and a close icon) that stays above the tab bar of a logged-in feed. Both `:has` conditions together matched exactly that one element on the live page; the first alone matched 6. Fixture `logged-in-feed.html` carries the strip.

**Verified:** `cargo test recipes::`; on the simulator with the rule installed, the strip's computed `display` was `none` and the tab bar and the post below filled the space with no gap (screenshot). **Not verified:** a device; other languages' wording (the selector uses structure, not text).

### fix(shell): one `set_rect` at a time

**Area:** `fix(shell)`

**Change:** `useSiteViewRect` keeps one `set_rect` in flight and reads the rectangle when it sends it, so a rectangle taken before the layout settled cannot arrive after a newer one and leave a strip of empty space under the page. Hardening beside the `adopt_boot_session` fix below, which was the cause found for the strip.

**Verified:** TypeScript, ESLint, Prettier. **Not verified:** that the old behaviour ever reordered two commands; there is no automated test for the hook.

### fix(video): the reader's mute carries to the next reel; the floating button's controls toggle is per site

**Area:** `fix(video)`

**Change:** `video_controls.js`: a sound change the reader makes with the site's own button (not only the panel's) is kept for the next video; the sound is also put on a video whose `loadstart` the page never saw (on its first `loadedmetadata`, `play` or `playing`); and for 2 s after a video starts, a site putting its own sound back is undone. The iOS volume check no longer reads a missing `navigator`. The floating button's video-controls toggle sets the open site's own setting (`videoSites[site].panel`) and only the general one when no site is open.

**Verified:** Vitest for the controls. **Not verified:** a device; the intermittent unmute was not reproduced.

### feat(video-controls): the controls panel starts off

**Area:** `feat(video-controls)`

**Problem:** The tap panel replaced the site's own tap on every feed from the first launch, before the reader had chosen it.

**Change:** `panel` now defaults to off in `VIDEO_CONTROLS_DEFAULT` and `VideoControls::default()`. It is one tap on the floating button's video controls switch (or Settings > Video controls) to turn on, still per site as well. A library that never saved video controls, or saved them without `panel`, loads with it off; one that saved `panel: true` keeps it. Drag to shrink stays on.

**Verified:** see the PR. **Not verified:** on a device.

### fix(siteview): a page no longer stops short of the bottom of the screen (iOS)

**Area:** `fix(siteview)`

**Problem:** On iOS a page often ended about 96 pt above the bottom of the screen (the safe areas' height), leaving a strip of app background under it. It came with a fresh install's first launch and stayed until something resized the shell.

**Cause:** The shell lays out more than once as it starts. `adopt_boot_session` (the shell taking over the page Rust opens at launch) was given the rectangle the shell read at its first layout, waited for the page's open to finish, and then applied that rectangle with `set_rect`, replacing the settled one the shell had sent in the meantime. Nothing sent another, because the shell's size had not changed since.

**Change:** `adopt_boot_session` no longer applies a rectangle to the page it adopts. The shell's own `set_rect`, sent at every layout, is the only source; the rectangle the command takes is now used only when the page has to be opened afresh.

**Verified:** `cargo clippy --workspace -D warnings`, `cargo fmt --check`, TypeScript, Prettier; in the iOS Simulator (iPhone 17 Pro Max), a fresh install and first launch left the page short in 3 of 4 runs before the change and in 0 of 8 after it (read from the pixels under the page, and from the rectangles the plugin received, where the stale one arrived last). **Not verified:** on a device, Android or desktop (the same command runs there, but the problem was only looked for on iOS).

**PR:** n/a

### fix(siteview): Mobile site brings the mobile page back

**Area:** `fix(siteview)`

**Problem:** After *Desktop site*, tapping *Mobile site* left the page on its desktop layout.

**Change:** When a site's desktop choice changes, the iOS and Android plugins load the page's address as a new navigation (iOS also past the cache) instead of `reload()`, which kept the content mode, user agent and zoom the page was first loaded with. A hidden iOS page does the same when it is shown again.

**Verified:** nothing run. **Not verified:** on a device or simulator; the cause is inferred from the code, not reproduced.

### feat(settings): phone Settings is a list of parts, each its own page

**Area:** `feat(settings)`

**Problem:** After the desktop Settings got a sidebar of parts, a phone still showed them as a row of chips above one long list of folding sections: seven names to scroll sideways, and a page that said nothing about what was in each part.

**Change:** The first page of Settings on a phone is a list of the parts, each with an icon and the names of what it holds. A tap opens that part as a page with a back arrow; Back, the edge swipe and Android's back return to the list. Blocks no longer fold away on a phone: a quiet label over the card, the note under it. Reopening Settings starts on the list. Desktop is unchanged. No new strings.

**Verified:** TypeScript, ESLint, Prettier, Vitest; the list, a part page, back and the Android back handler (off while a page sits over Settings) in a browser harness at 390 px, and the desktop layout at 1200 px. **Not verified:** on an iOS or Android device; the edge swipe off a part page.

### fix(desktop): the app stays clickable after a cold start or a minimize with media playing

**Area:** `fix(desktop)`

**Problem:** Sometimes after launch, and most often after minimizing while media played, nothing in the app could be clicked. Two causes: the shell's click regions were remembered as sent even when the send failed (and not re-sent after the window came back), and native code answers every click outside the regions it holds with "not the shell"; and a pause decided as the window was minimized could finish after the resume decided as it came back, leaving the page's media suspended.

**Change:** `regionReporter.ts` forgets a failed send and `useHitRegions` re-sends the regions when the window becomes visible or focused. In the desktop plugin, `settle_media` decides and applies each pause or resume under one gate, so they finish in the order they were decided.

**Verified:** Vitest for the reporter, `cargo clippy -D warnings` on the plugin. **Not verified:** in the running desktop app; the freeze was not reproduced here.

### feat(tabs): a speaker badge on sites that are playing media

**Area:** `feat(tabs)`

**Change:** A site playing audible sound or video gets a small speaker badge on its icon's top corner in the Tabs screen, the floating button's fan and the folder popup. The site views report a new `playing` flag in `siteview:state`, found by asking the page every ~2 s (macOS, Windows, Linux, iOS, Android). Muted media and media inside iframes do not count.

**Verified:** Vitest, TypeScript, ESLint, Prettier, `cargo test`/`clippy -D warnings` on the plugin (macOS). **Not verified:** on a running app, iOS, Android, Windows, Linux (Swift, Kotlin and the portable desktop path are not compiled here).

### fix(desktop): the color picker reads the pixel the page shows on macOS

**Area:** `fix(desktop)`

**Problem:** On the Mac the picker only guessed from the page's CSS backgrounds, so images, video, gradients and text read as the page background (often white).

**Change:** The macOS site view's Rust-only `sample_color` now takes a one-pixel `WKWebView` snapshot at the loupe's center (scaled by page zoom), as iOS does. Windows and Linux still use the page's own guess.

**Verified:** `cargo check`, `cargo clippy -D warnings` on the plugin. **Not verified:** in the running desktop app; Windows and Linux are unchanged.

### feat(profiles): profiles, each with its own favorites, settings, recipes and sign-ins; drawn icons instead of emoji

**Area:** `feat(profiles)`

**Change:** The app can hold up to 10 profiles. Each has its own `library.json` (favorites, folders, every setting, history, assistant providers, incognito set), recipes and their choices, chats, password vault with its own key, keyboard shortcuts, and site data store, so its sign-ins and cookies are its own; usage limits, downloads and purchases stay shared. The floating button's tool column gains a Profiles button, Settings → General a Profiles row, and the keyboard an `nav.profiles` action; the Profiles page switches (closing the open pages and reloading into the profile), adds, renames, gives an icon and deletes. Deleting erases the profile's files, secrets and site data (`remove_profile`, Rust-only, on macOS, iOS, Android, Windows and Linux). Folder icons are now the app's line-drawn icons, stored by name; a folder saved with an emoji icon is migrated on load. See [Profiles](docs/wiki/profiles.md).

**Verified:** `cargo test --workspace`, `cargo clippy --workspace -D warnings`, Vitest (including every locale's new keys), TypeScript, ESLint, Prettier. **Not verified:** switching, sign-in isolation or erasing a profile's site data on any device, simulator or desktop build.

### feat(import): import straight from a browser on this computer

**Area:** `feat(import)`

**Problem:** Leaving another browser meant exporting bookmarks, history and a passwords CSV by hand and choosing each file. Most browsers import in a few taps.

**Change:** On Windows, macOS (direct build) and Linux, Settings > Import from another browser lists the browsers found (Chrome, Edge, Brave, Vivaldi, Arc, Chromium, Firefox, Safari) with their profiles; one tap reads bookmarks, history, the default search engine and saved logins into the same preview as before (`import/browsers/`, commands `import_browsers` and `import_from_browser`). Chromium passwords are opened with the key the OS keeps for that browser (Keychain, DPAPI, Secret Service), fetched only when the profile has logins; the OS may ask the person to allow it. Logins Firefox or a newer Chrome seals themselves are counted and the person is pointed at the browser's own export. iOS and the store sandboxes find nothing and keep the exported-file path. Choosing the same profile twice counts once.

**Verified:** Rust unit tests over generated Chromium, Firefox and Safari fixtures (CBC and GCM round trips), read-only probe of the Chrome, Chromium and Firefox profiles on a Mac (counts only), clippy, Vitest catalog test, TypeScript, ESLint, Prettier. **Not verified:** the Keychain, DPAPI and Secret Service prompts and the Windows and Linux builds on real machines (the DPAPI call type-checks for `x86_64-pc-windows-msvc`).

### fix(page-tools): the Desktop site button reads Mobile site while a site gets its desktop page

**Area:** `fix(page-tools)`

**Problem:** On iOS and Android the Page tools button kept the label *Desktop site* after it was turned on; only its colour changed, so going back to the mobile page looked impossible.

**Change:** The button names what a tap does: *Desktop site* with a monitor icon, or *Mobile site* with a phone icon while the site is in `desktopSites` (new key `pageTools.mobileSite` in every locale, `MobileIcon`). The toggle and the plugin path are unchanged.

**Verified:** Vitest catalog test (every locale has the new key), TypeScript, ESLint, Prettier. **Not verified:** on a device or simulator.

### feat(incognito): no Pro gate

**Area:** `feat(incognito)`

**Change:** Incognito mode is free. Rust no longer calls `require_pro` on `unlock_incognito`, `enter_incognito`, `get_incognito_favorites` or `set_incognito_favorites`; the shell no longer redirects to the paywall when entering or unlocking incognito; the crown badges on the Incognito button in the fan and on the Incognito entries in Settings are gone; and the paywall list no longer names incognito. Losing Pro no longer switches incognito off (`leave_incognito` and `Transition.pro_lost` are removed). Pro still gates the AI assistant and Usage (stats and limits).

### feat(favorites): no Pro gate, and hold a site button before dragging it

**Area:** `feat(favorites)`

**Change:** Free users now get everything Pro had for favorites: all five quick-access slots, the More favorites page, and adding past three without a paywall; no grayed-out slots or crowns on favorites. Rust no longer refuses a save past three (`favorites_need_pro` and the Entitlement check on `set_favorites`/`set_site_favorite` are gone), and the guide, the importer and the recipe library share one `FAVORITE_LIMIT` of 5. On desktop, a favorite, tab or folder button in the fan (and a favorite in a folder popup) is dragged out only after a 350 ms hold: the button swells with a filling ring, then lifts; moving before then keeps turning the dial. Sliding past the dial carries the last favorite only if the finger rested on it for the same time.

### feat(keybindings): shortcuts for every favorite and folder

**Area:** `feat(keybindings)`

**Change:** Each favorite and each folder is now an action (`fav.<id>`, `folder.<name>`) in a *Favorites and folders* group of the Keyboard shortcuts screen, the palette and the menu bar, so any of them opens from a key of the user's choosing, not only the five in the floating button. They follow the set the fan shows (incognito's while incognito); `effectiveBindings` skips saved choices for ones that no longer exist, without deleting them. `useBindings` supplies the live action list and bindings; `runAction` resolves the dynamic ids.

### feat(tabs): number and arrange open tabs

**Area:** `feat(tabs)`

**Problem:** The Tabs screen listed open sites active-first then by last use, while `tab.select1`..`tab.select8` and `tab.last` index the store's `sessions` order, so nobody could tell which number a tab had.

**Change:** The Tabs screen lists `sessions` in shortcut order and shows each tab's number (1 to 8). The visible tab is marked, not moved. Tabs can be reordered with up/down buttons or by holding a row (350 ms, lifted with scale and shadow) and dragging (`moveSession`, `moveTab`). The fan keeps `orderedTabs`.

**Verified:** Vitest for `moveTab` and `tabNumber`. **Not verified:** drag by touch on a device.

### fix(video-controls): drag to shrink works with the panel off, and the iOS float shows its page at once

**Area:** `fix(video-controls)`, `perf(siteview)`

**Problem:** Dragging a video down into the small player only worked while the tap panel was on: the drag, the frame's drag and the pull-to-refresh hold were all gated on `panelOn()`. And on iOS the float took the reader to the page before the video in a brand-new web view loaded cold, which left an empty screen for a second or more.

**Change:** The drag has its own switch, Drag a video down to shrink it (`dragToMini`, on by default, also per site; `dragOn()` in `video_controls.js`), in the playback settings, whatever the panel is. iOS keeps one *standby* page: it is built and starts loading, under the page in front with its media suspended, as soon as the small player comes up (the drag has engaged), and the float shows it instead of loading; a replacement page is shown at its first commit rather than its first paint; expanding the corner window keeps the page that took its place as the standby, so floating again is instant. It is dropped when the drag falls short, after 5 minutes, on a memory warning, in the background, when another page is shown or its own closes or is blocked, when its process dies, and when scripts, rule lists, site choices or site data change. Its redirects open nothing over the page in view.

**Verified:** Vitest (839, 3 new drag cases: panel off, switched off app-wide and per site), Rust tests and clippy, the iOS plugin builds for the simulator. iOS 26.5 simulator (iPhone 17 Pro Max), driven with idb on m.youtube.com: a drag down on a watch page showed the home page's layout at the moment of release and the full page about 1 s later, with the video in the corner; after expanding, a second drag showed the home page fully drawn at once; with the panel switched off from the fan, the drag still floated the video. **Not verified:** a device; sites other than YouTube (invariant 9); memory use of the standby on a device; Android has no corner window, so only the drag fix applies there. A drag that starts on a site's own control is left to the site, and at the top of the page the app's pull to refresh can then take it (seen once on YouTube with its controls up; unchanged by this). The 27 new translations are machine-made.

### feat(desktop): folders are window layouts, and keys to change the layout

**Area:** `feat(desktop)`

**Change:** The saved-layout list is gone: a folder is the saved layout. Dragging a folder from the floating button's dial onto the page (or *Open all in windows* in its popup) opens its favorites in the layout the folder was saved in, or a default one (two side by side, three a main window and a stack, four a grid) when it has none; opening the folder and dragging one favorite still works like any site. *Save the windows as a folder* files each window's page as a favorite in the named folder and keeps the arrangement. New actions: `tile.flip` (turn the window's split between side by side and stacked), `tile.arrangeRow` / `arrangeColumn` / `arrangeGrid`, with Standard `Mod+Alt+/` and `Mod+Alt+1/2/3` and Vim `Ctrl+w x`. `Folder.layout` in `library.rs`; `set_workspaces` and `Window layouts` in Settings are removed.

**Verified:** vitest (layout arrangements, folder defaults and merging, folder saving, store flows), `cargo test` for `tiles` and folder persistence. **Not verified:** in the running desktop app.

### feat(video-controls): a reworked panel with double-tap skip, a speed list, live streams, keys and a skip length

**Area:** `feat(video-controls)`, `fix(video-controls)`

**Change:** `video_controls.js`: the panel is laid out as a player's (small player and full screen in the corners, back/play/forward, a row with mute, volume, the site's options and speed, and the seek bar between the time played and the time left, which a tap turns into the length); buttons are 40 px to hit whatever their icon, the card is at most 560 px wide and fades in. A double tap on the left or right third of the video skips, adding up as taps follow, with the total shown over that side. The speed button opens a list (0.5× to 3×) instead of stepping. The seek bar shows what is loaded, grows while held with a bubble giving the time under the finger, seeks at most every 150 ms while dragged (`fastSeek` where there is one) and exactly on release. A live stream gets a seek bar over its `seekable` window and a dot that says how far behind live it is and goes back to live on a tap. While the panel is up, Space/K, arrows, J/L, M, F and Escape work it. Videos over an hour read `h:mm:ss`. A new setting, Skip by (`skip`: 5, 10, 15 or 30 s, 10 by default, per site too; Rust snaps any other value), replaces the fixed 6 s, and the settings preview draws the new panel.

**Fixes:** a speed picked in the panel was saved and applied on every page even with Remember off; it now carries over within the page only, and is saved only with Remember (the review finding left open in the seek-knob fix). The small player kept its size and position from when it opened, so turning the phone could leave it off screen; it now refits on `resize`. Opening an option list whose items the player had changed since the last read showed it stale and then closed it at once; the opener reads the options again first.

**Verified:** Vitest (`videoControls.test.ts`, 94 cases, 9 new or rewritten: remembered speed gating, in-page speed carry, the speed list, skip length per site, double-tap skip, keys only while shown, throttled and exact seek, live window, small-player refit), Rust tests for `skip` (default, snapping, per site, page config). The panel was looked at in a WebKit tab on a local page with a 90 s file at 400×800 and 1000×600: layout, the speed list, the double-tap total, the seek bubble while dragging, and Space and M from the keyboard. **Not verified:** a device, a real feed or watch page, a live stream (unit-tested only); the headless WebKit there did not complete seeks on that file, so the skips were seen only in the tests. New translations of the four Skip by strings are machine-made. The panel's buttons still have no accessible names: the page script has no way to get the app's strings.

### feat(desktop): window manager, tile pages side by side

**Area:** `feat(desktop)`

**Change:** Drag a favorite (or an open page) from the floating button onto the page: the window under the pointer shows which side the new page takes (left, right, above, below, or in place), and the drop opens it there. On an empty tab the drop opens the page alone. Windows have a title strip (focus, drag to move, close) and resizable handles. Keys: *Windows* actions for adding (`Mod+\`, `Mod+Shift+\`, and with Alt for left and above), focusing, moving, resizing, closing; Vim `Ctrl+w` and Emacs `C-x` sets. The command palette adds windows too: the add actions open a second list of favorites, open pages and a typed address. *Save the windows as a favorite* keeps a layout, which the floating button lists and Settings can rename or delete; opening it brings back its pages side by side. Plugin: `set_layout` (desktop only), `siteview:focus`, macOS first-responder detection; app: `set_workspaces`. Layout logic is `src/features/tiling/layout.ts`; wiki: platform-support.md#windows-desktop-window-manager, security.md.

**Verified:** the shell flows run in a browser against a mocked Tauri IPC (throwaway page, not kept): holding the floating button and sliding a favorite out of the dial, the highlight for the right half and for an empty page, the drop, the `set_layout` rectangles sent for two and three windows, resizing by the handle and evening out by double-click, `Mod+\`, the page picker, the focus key, saving a layout and reopening it from the dial with live pages reused, dragging a window by its title strip below another, and an empty-tab drop. Rust: `validate_layout` and `workspaces` tests; `cargo clippy` and `cargo test` pass on macOS.

**Not verified:** in the running desktop app: native placement of the page views, the macOS first-responder detection (`has_keyboard`), and drag over the native views were never run; Windows and Linux were not compiled, and there a click inside a page does not bring its window to the front. `ts:check`, lint, format and `vitest` pass.

### fix(desktop): page scan, color picker and technology detector work on desktop

**Area:** `fix(desktop)`

**Problem:** On the Mac and other desktop builds, Downloads > Page said "Scanning a page needs a page open inside the app, which this device does not have", and the color picker and technology detector had no Settings switches or fan buttons. The shell hid them whenever `desktop` was set, but the desktop site view has implemented `evaluate` since the Windows and Linux builds.

**Change:** The shell no longer gates these three features on `desktop`: the page scan runs on open, and the two fan-button switches and buttons show. The `downloads.sniffDesktop` string is removed from every locale. The keyboard actions `tool.colorPick` and `tool.techDetect` already reached them.

**Not verified:** in the running desktop app; `ts:check`, lint, format and tests pass.

### feat(desktop): Spotlight-style command bar and palette, and a video controls page with a live preview

**Area:** `feat(desktop)`

**Change:** On desktop the command bar and the command palette open as a centered panel over a dimmed page, with key hints (`Esc`, `Enter`, arrows), hover states, and each action's group in the palette. The video controls pages split into Panel and Playback, with a sketch of the feed that moves the panel as its height changes. The general page now has the controls panel switch itself, and the action `tool.videoControls` (palette, any key) turns it on or off, so it is reachable with the floating button hidden.

**Not verified:** visually, in the running desktop app; `ts:check`, lint, format and tests pass.

### feat(desktop): hide the floating button, and Settings laid out for a desktop window

**Area:** `feat(desktop)`

**Change:** A desktop switch, Settings > Controls > Floating button (and the shortcut `Mod+Shift+F`, also in the command palette), hides the floating button for keyboard-only use; it cannot be hidden while shortcuts are off or no key leads back to Settings. Full-screen pages now have a compact title bar and a centered column on desktop; Settings has a sidebar of parts (a row of chips on phones), theme choices show a preview, rows have hover and keyboard-focus states, and pickers are a centered dialog on desktop.

**Not verified:** visually, in the running desktop and phone apps; `ts:check`, lint, format and tests pass.

### fix(siteview): leave a page's full screen when the Android app goes to the background

**Area:** `fix(siteview)`

**Change:** A page's full-screen video was left in place when the app was minimised, and came back zoomed over the shell with the floating button gone and the app unresponsive until restart. The activity's pause now leaves full screen first, and the box's close button is raised above the video surface.

**Not verified:** on a device; Android only.

### fix(video-controls): clear the site's hold-for-2x badge after the small player is dismissed

**Area:** `fix(video-controls)`

**Change:** Dragging a full-size player down starts as a press-and-hold, which YouTube reads as "double speed"; the app keeps the rest of the drag from the page, so the page never saw the touch end and its 2x badge stayed on the video after the small player went back to normal. When an engaged drag ends, the element the touch began on gets `pointercancel` and `touchcancel`.

**Not verified:** on a device or on a live site; depends on the site honouring untrusted cancel events.

### feat(favorites): folders are chosen from a list, managed on their own page, and can have an icon

**Area:** `feat(favorites)`

**Change:** A favorite's folder is picked from a dropdown instead of typed. "Manage folders" opens a page to create, rename, delete and give a folder an emoji icon; without one the folder shows the icons of what is in it. Folders (and empty ones) are saved by Rust per set, normal and incognito apart.

**Verified:** Vitest for rename, duplicate names, listing and delete; a Rust test for validation and per-set storage; clippy. **Not verified:** a phone or the desktop window by eye.

### fix(fab): the same room above and below the floating button on the tool line

**Area:** `fix(fab)`

**Change:** The first tool button below the floating button sat closer to it than the first one above (75 against 132). Both are now the same distance (104), clear of the button while it is open and of the ring.

**Verified:** Vitest for equal room and for clearance from the ring. **Not verified:** a phone by eye.

### feat(fab): the tool line is one run that hops over the floating button

**Area:** `feat(fab)`

**Change:** The tool buttons keep their usual places, with room left for the floating button, but sliding them no longer fades them out near it. The list is one run: a button that slides up to the floating button jumps to its other side, so once slid the whole list can sit on one side with no empty patch. They still fade out near the top and bottom of the screen.

**Verified:** Vitest for the hop, the single run and the sliding range. **Not verified:** a phone or the desktop window by eye.

### feat(favorites): quick access is five, with two locked without Pro

**Area:** `feat(favorites)`

**Change:** Quick access is now five favorites for Pro; without Pro the first three are usable and two are shown locked (it was six, four and two). The favorites limit for free (`FREE_FAVORITE_LIMIT`) is three, Pro's onboarding and import picks stop at five, and the Tabs, Settings and ring lists lock from the fourth favorite. A free list already longer keeps its entries, shown grayed out; nothing is deleted. Favorites past the fifth stay unlimited and are reached from the ring and folders.

**Verified:** Vitest (slots, usable limit, onboarding limit, session budget) and `cargo test --lib`.

### feat(desktop): keyboard shortcuts for every action, with Vim and Emacs key sets

**Area:** `feat(shell)`, `feat(desktop)`

**Change:** Settings > *Keyboard shortcuts* (desktop only) lists every action (navigation, tabs, find, zoom, scrolling, color picker, ad blocking, theme, incognito and more) and binds any of them to any keys, as a chord or a sequence. Three key sets to start from: Standard, Vim (`j k h l`, `gg`/`G`, `H`/`L`, `/`, counts) and Emacs (`C-n`/`C-p`, `C-x` prefixes, `M-x`). A command palette (`Mod+Shift+P`) searches the actions by name. Chords with the command key are native menu items rebuilt from the bindings (`set_menu_shortcuts`, `menu:action`), so they work with the page focused; plain keys and sequences work while the shell has the keyboard, which `Mod+;` switches. An off switch leaves only Escape. The old `menu:sheet` event and fixed Navigate/Page menus are gone.

**Verified:** Vitest for chord reading and writing, the matcher (sequences, counts, typing guard, ambiguity timeout), preset conflicts and overrides; clippy and cargo test for the menu list validation and the scroll script. **Not verified:** the app on a Mac, Windows or Linux: that a menu accelerator takes the key before the page and the shell see it twice at most, that `focus_keyboard` gives the shell the key events, the scroll script on real pages (three unrelated sites, per invariant 9), and menu accelerators for punctuation keys on each OS. Action names and the Vim/Emacs labels are English in every language.

### feat(import): import from another browser, with an encrypted password vault and one-tap fill

**Area:** `feat(import)`, `feat(shell)`

**Change:** Settings > *Import from another browser* reads the files an old browser exports: bookmarks (HTML or Chromium JSON), history (JSON or CSV), passwords (CSV from Chrome, Edge, Brave, Firefox, Safari, Bitwarden) and a Chromium `Preferences` (search engine). Rust ranks the sites, matches them to official recipes and shows a checklist: recipes, favorites (within the 4/6 limit, existing ones kept), the 100 most visited into History, the search engine, the passwords. Passwords go into a vault (`passwords.vault`, AES-256-GCM, key only in the OS secure store) opened by the device owner check for 120 seconds; the Passwords page lists logins and shows one password for 15 seconds on request. *Fill login* in the page tools puts a login into a secure page of the same origin (re-checked in the page), fills two fields and submits nothing. No file or login leaves the device. See `docs/wiki/import-and-passwords.md`. 35 new strings in 29 languages (machine-written, unreviewed).

**Follow-up in the same PR:** *Fill login* retries up to four times, 500 ms apart, so late-built fields and two-step logins work, and fills fields in same-origin frames (other origins stay out of reach). The fill script was run in WebKit against a page with a login in a frame: the frame's fields were filled and the page's own text field was not.

**Verified:** Rust tests for each parser (Netscape HTML, Chromium JSON, history JSON/CSV, passwords CSV with quotes and line breaks, per-browser headers), the preview and apply (limits, refusals, nothing ticked changes nothing), the vault (round trip, no plain text in the file, tamper and wrong-key failure, update-not-duplicate, clear) and the fill policy (secure pages only, origin match, JSON-encoded values); the fill script run in WebKit (wrong origin refused, nearest field before the password field filled, hidden form untouched). **Not verified:** any of it in the app on a device: the file picker on iOS and Android, the owner check, filling on real login pages (three unrelated sites, per invariant 9), Linux without a Secret Service. Windows and Linux builds share the code. Other browsers' databases are not read directly and open tabs, extensions and sessions are not imported.

### feat(fab): the tool buttons slide along one vertical line and hide near the button and the screen edges

**Area:** `feat(fab)`

**Change:** Usage, tabs, history and settings, and incognito, video controls, dark mode and the optional tools, now share one vertical line through the floating button, in the same places as before. Dragging along the line (or the wheel) slides all of them, one button at a time. A button hides as it comes near the floating button and shows again on the other side of it, and fades out as it nears the top or bottom of the screen.

**Verified:** Vitest for the line's placement, sliding, hiding near the button and at the screen edges, and clearance from the ring. **Not verified:** a phone or the desktop window by eye.

### fix(fab): the ring holds only favorites; the other buttons keep their columns

**Area:** `fix(fab)`

**Change:** The floating button's turning ring now holds only favorites: quick access first, then the open sites that are not quick access, then every other favorite (a folder is one item). Usage, tabs, history and settings are back in their column and incognito, video controls, dark mode and the optional tools in theirs, straight up and down from the button on opposite sides as before. Each column slides along its line when dragged (or with the wheel) and settles on a whole button; with nothing to slide they sit where they always did.

**Verified:** Vitest for the ring window and the column geometry (placement, clearance from the ring, sliding, fading). **Not verified:** a phone or the desktop window by eye. When the button is near the top or bottom and a column does not fit, its far buttons are slid into view instead of the old fallback layouts.

### feat(fab): a rotary dial with folders of favorites

**Area:** `feat(fab)`

**Change:** Holding the floating button opens a half-circle dial that turns like a rotary phone: drag round the button (or use the wheel) to bring more buttons into view. It lists quick access first, then the sites that are open (favorites and other tabs), then the favorites that are not. A favorite can be filed in a folder (a new Folder field when editing a favorite, in the normal and the incognito list). A folder is one button on the dial, in the Tabs page and in the all-favorites page; tapping it shows every favorite inside it. The library stores the folder as an optional `folder` name on each favorite; files saved before keep working.

**Verified:** Vitest for the dial geometry and the folder grouping; cargo test for saving, trimming and refusing folder names. **Not verified:** a phone or the desktop window by eye (drag-to-turn, the folder popup).

### feat(desktop): Windows and Linux builds, free with every feature unlocked

**Area:** `feat(desktop)`, `feat(release)`

**Change:** Windows and Linux get site views (one desktop module shared with the Mac; the page sits above the shell and is fitted around its controls, hidden while an overlay is open; on Linux the page views are moved into a `GtkOverlay`), real secret stores (`keyring` with Credential Manager and the Secret Service), Windows Hello and PolicyKit owner checks, and the Mac's menu shortcuts. Every feature is unlocked there: the shell starts as Pro and no purchase UI can appear. `yarn build windows|linux`, `yarn release windows|linux` and `yarn release github` build and tag them; a `v*` tag publishes the NSIS installer, AppImage and `.deb` with `latest.json` on GitHub. iOS, Android and macOS are never published as downloads (`AGENTS.md`, Platforms and Pricing); `yarn ota app` refuses them and the macOS job is gone from the release workflow.

**Verified:** `cargo check` for the plugin and the app crate on `x86_64-pc-windows-gnu`, the plugin on Linux in a container, unit tests for the page-fitting helper, Vitest for the storeless-desktop entitlement. **Not verified:** a page opened, a profile kept apart, Windows Hello, PolicyKit, the installers or the self-update on any Windows or Linux machine; network request blocking and notifications are not wired there (`docs/wiki/platform-support.md`).

### feat(shell): find in page, share, desktop site, clear site data, and file upload on Android

**Area:** `feat(shell)`, `feat(siteview)`

**Change:** A Page tools row in the address bar sheet. *Find* searches the page's visible text and steps through matches (`find_in_page.js` through the Rust-only `evaluate`; highlights through the CSS Custom Highlight API, no change to the page's markup). *Share* opens the system share sheet on iOS and Android (Rust-only plugin method `share`); the Mac copies the address. *Desktop site* asks a site for its desktop page, saved per site in `library.json` (`desktopSites`) and applied by the plugin on iOS (`preferredContentMode` and a Mac Safari user agent) and Android (user agent, wide viewport). *Clear data* erases one site's cookies, storage and cache from the page's profile and reloads (Rust-only plugin method `clearSiteData`; Android erases the cookies it can name, see `ui-design.md`). Android now answers `<input type=file>` with the system picker (`onShowFileChooser` through the activity result registry; new `androidx.activity` dependency). 14 new strings in all 29 languages (machine-written, unreviewed).

**Verified:** Rust tests for the find script's query and answer handling, the new library list and the plugin's share and site checks; Vitest for the find store and the desktop-site store action; the find script itself run against a local page in WebKit (word split by markup matches, hidden, script and cross-cell text do not, stepping wraps, clearing removes highlights, selection and style); `ts:check`, lint, `format:check`, `clippy -D warnings`; the iOS plugin builds for the simulator and the Android plugin compiles (`compileDebugKotlin`). **Not verified:** any of it on a device or simulator: the share sheets, desktop pages on real sites (three unrelated sites per invariant 9 not run), clearing data on iOS, macOS and Android, and the Android file picker. Windows and Linux have no site view.

### fix(video): switching the controls off took a refresh to reach an embedded player

**Area:** `fix(video)`

**Change:** A switch changed in the floating menu or Settings re-runs the controls script on the page in front, but not in the frames inside it, which only get the new script when they load again; an embedded player kept showing the panel until a refresh. The page's new script now hands its choices to its frames (which pass them on to theirs), and a frame takes them at once, so the panel goes away and the site's own controls are free.

**Verified:** Vitest for a frame that takes the choices from its page and ignores them from anything else. **Not verified:** a phone, on a page with an embedded player.

### feat(downloads): thumbnails and a larger preview for images in the page media picker

**Area:** `feat(downloads)`

**Change:** Each image row in *This page* shows a thumbnail, and *Preview* enlarges it. Rust fetches the picture (`downloads_thumbnail`: cookie-free, image types only, at most 2 MiB) because the shell's CSP allows no remote images; rows load as they scroll into view. Video and audio rows show their kind, as the shell cannot play remote media.

**Verified:** Rust test against a loopback server (small image, oversized, wrong type, 404, `file:` address); Vitest suite, lint, clippy. **Not verified:** a built app or real sites.

### feat(ai): ask the assistant about a site, and a chats page with Recent, Favorites and History

**Area:** `feat(ai)`, `feat(shell)`

**Change:** The assistant chat now answers questions as well as making changes ("where are my saved posts"). The model's patch has a third kind, `answer` (prompt version 7): text plus up to 5 links, each kept only if its path was an `href` in the redacted snapshot and turned into an `https://` address on the page's own host. `ai_send` returns a `Reply` (`proposal` or `answer`); an answer leaves no job and nothing on the page, and is saved in the chat as an `answered` turn. A new *All chats* button in the chat bar opens a Chats page: **Recent** (latest five across sites), then a dropdown for every favorite and every history address listing that site's chats; tapping one opens the site and the chat. Placeholder text and 9 new strings are translated into every language (unreviewed).

**Verified:** Rust tests for answer parsing, link filtering, repair of an invalid answer and saving an answered turn; Vitest for the flow, chat helpers and store wiring; `ts:check`, `lint`, `format:check`, `clippy -D warnings`. **Not verified:** a real provider answering a question (the model's choice between a change and an answer is prompt-driven), and the new page on a device.

### feat(downloads): a download manager with pause, resume, segments, a page media sniffer, batch addresses, naming masks and rules

**Area:** `feat(downloads)`, `feat(shell)`

**Change:** Files are now fetched by an engine in Rust (`src-tauri/src/downloads/`) and listed on a new Downloads page (floating button fan, and Settings): progress, speed and time left; pause, resume, cancel, retry, open, show in folder; a banner and a count when one ends; image and text previews. Large files use up to 8 connections where the server honours `Range`, and a pause keeps the bytes. *This page* lists the links, images, video and audio of the page in front (read-only script through the Rust-only `evaluate`), filtered by kind and regular expression, to download in one tap. *Add* takes one address per line with batch descriptors (`photo[001-020].jpg`). Naming masks (`{site}/{date} {filename}`) and rules (by site, kind and address) name and route files. Private (incognito) downloads are never saved. Requests carry no cookies, so links that need a signed-in session fail with the server's refusal. Invariant 1 in `AGENTS.md` gains the address of a file the user chose to download; see `docs/wiki/downloads.md` and `security.md#downloads`.

**Verified:** Rust tests against a loopback HTTP server (segmented download byte-for-byte, no-`Range` server, pause and resume, cancel, refusal and retry, server-chosen names, rules, name collisions, incognito), unit tests for masks, batch descriptors, rules, the sniffer parser and hostile names; Vitest for the list, formatting, the filters, the sniffer script against a stand-in document and the fan geometry with the new button. **Not verified:** a built desktop app, iOS, Android, real sites (the sniffer was not run on three unrelated pages, per invariant 9), the default download folder in the iOS and Android sandboxes, and the new strings' translations beyond English (machine-written, unreviewed).

### fix(video): no volume bar where a video's volume cannot be set (iOS)

**Area:** `fix(video)`, `fix(siteview)`

**Change:** On iOS the bar moved the device volume through a hidden `MPVolumeView` and snapped back when that did not take. A page cannot set a video's volume on iOS (it reads as always 1), so the panel now shows only the mute button there. The bar shows only where it can work: Android (device media volume) and desktop (the video's own volume), found by setting a volume on a detached `<video>` and reading it back. The iOS `openmediaVolume` handler and `MPVolumeView` are removed.

**Verified:** Vitest for the bar hidden where the volume is locked and shown otherwise. **Not verified:** a physical iPhone, and the iOS plugin build.

### feat(settings): specific dark mode and video controls are their own pages, as extensive as general

**Area:** `feat(settings)`, `feat(dark-mode)`, `feat(video)`

**Change:** Each favorite now has two rows that open their own pages, **Dark mode** and **Video controls** ("Dark mode: <name>", "Video controls: <name>"), replacing the short inline blocks. Each page has every control its general page has (dark: on/off for the site, method, brightness, contrast, sepia, grayscale, text stroke, scheme colours and presets, schedule, skip dark pages, dark controls, scrollbars, images; video: panel, full videos, panel height, remember, loop off, auto advance). A setting either follows general or overrides it: an overridden control shows a dot and a *Follow general* button, and *Reset all to general* clears the site. General stays the default; the moon button still overrides the site's on/off. The general screens and the specific pages render the same controls. Backend: `SiteDark` and `SiteVideo` entries now carry every setting as an optional field (validated in Rust); the dark engine and the video controls script overlay the site's entry on the general settings. Holding the moon opens the favorite's Dark mode page.

**Verified:** frontend and Rust checks (940 web tests, 541 Rust tests), engine and video-controls tests for each overridable field. New translations are unreviewed (Sinhala, Tamil, Urdu and Bengali least certain).

### feat(recipes): YouTube can skip sponsors (SponsorBlock) and show dislike counts (Return YouTube Dislike)

**Area:** `feat(recipes)`, `feat(engine)`

**Change:** Two new rule types, `sponsorBlock` and `dislikeCount`, and two YouTube 2.5.0 options that use them, `sponsorblock` ("Skip sponsors with SponsorBlock") and `dislike-count` ("Show dislike counts"), both off by default. `sponsorBlock` looks up the segments for the video in `/watch?v=` (sponsor, self-promo, interaction, intro, outro) by the first four hex digits of the id's SHA-256 and skips each once. `dislikeCount` asks `returnyoutubedislikeapi.com` for the video's estimate and writes it inside `dislike-button-view-model`. Only official recipes may carry them (Rust refuses them in any other imported recipe). The requests are cookie-free and referrer-free GETs; invariant 1 in `AGENTS.md`, `security.md#crowd-rules`, `recipe-format.md`, `site-runtime.md` and the roadmap decision log are updated. YouTube already shows a dislike button; what it hides is the count, so that is what comes back.

**Verified:** `src/shared/crowdData.test.ts` runs the real `crowd_data.js` against a fake `fetch` and video (hash-prefix request without cookies or referrer, once-per-segment skipping, ad-length guard, navigation, off switch, malformed answers); Rust tests for validation and compilation. **Not verified:** on the live services, on YouTube's live pages (its CSP, where the count sits next to the button, layout on phone and desktop), on any device, and on three unrelated sites as AGENTS.md invariant 9 asks (the rules take the id from the address, so they act only on pages whose address names one, but that is untested).

### fix(siteview): picture-in-picture never started when leaving the app, and the volume bar could snap back (iOS)

**Area:** `fix(siteview)`

**Cause:** The iOS plugin never set the app's audio session category. A web view's video then reports no picture-in-picture support (`webkitSupportsPresentationMode('picture-in-picture')` is false), so the window asked for when the app resigns active never opened, and media follows the ringer switch. The volume bar sets the device volume through a hidden `MPVolumeView`, whose slider was looked up only among its direct children and only once, so a missing slider meant the device volume never changed and the bar snapped back to the device's real level a second later.

**Change:** The plugin sets the `.playback` category (`.moviePlayback` mode) when it loads; it does not activate the session, so other apps' audio is untouched until media plays. The volume slider is found at any depth and, if the view has not built it yet, the level is applied a moment later.

**Verified:** the iOS plugin builds for the simulator; the simulator reports no picture-in-picture support for web video (`webkitSupportsPresentationMode` is false there before and after), so a window cannot be shown or checked there. Android's volume bar was driven on the emulator: dragging set the media stream (12 to 5) and the bar stayed. **Not verified:** a physical iPhone, which is where both fixes need checking (PiP when leaving the app with a playing video on a listed site; the bar holding after a drag). With the ringer switch on silent, video audio now plays, as in Safari.

### fix(fab): the technology detector and color picker froze iOS and found little; a new draggable color picker

**Area:** `fix(fab)`, `feat(fab)`, `fix(siteview)`

**Cause:** `color_pick_*` and `tech_detect` were synchronous Tauri commands. They run on the main thread, and the iOS plugin answers `evaluate` from the main thread, so the app waited for itself and froze. The technology detector also found almost nothing on real sites: on iOS the evidence script ran in an isolated JavaScript world that cannot see a page's globals, it read only the markup's script tags (bundled and dynamically loaded scripts were missed), and its table had no signature for what modern bundled sites leave behind.

**Change:** The commands are `async`. `evaluate` gains a page-world option (iOS; Android and macOS have one world) used only by the detector, which now also reads the properties libraries leave on elements, the root custom properties, the browser's resource timing and more signatures (Preact, Lit, Solid, Qwik, Meta Comet, Google Maps, Mapbox, Leaflet, Chart.js, D3, Video.js, hls.js, Shaka, Firebase, Socket.IO, Lottie, Swiper, Axios). The color picker is a loupe: a big circle with a thick ring and a dot that you drag, the ring showing the color under the dot, with Cancel and Accept in the bar; Accept shows the color with Copy, Copy RGB and Done. The color is the pixel the web view really draws (a new Rust-only `sample_color` in the plugin: iOS `takeSnapshot`, Android a 1x1 draw), so photos, video frames and gradients read correctly.

**Verified:** iOS 26.5 simulator, driven with idb: before, tapping the detector froze the app; after, it lists React, Next.js, Hotwire Turbo, DoubleClick, AdSense, Bootstrap (bbc.com), React, GA4, reCAPTCHA, Cloudflare (medium.com), Lit, Sentry, reCAPTCHA (reddit.com), Meta Comet (instagram.com), jQuery and jsDelivr (a fixture). The loupe over a cross-origin Reddit photo read `#2F3941`; Accept showed hex, `rgb()`, Copy RGB and Done. Android emulator (System WebView): the detector lists the same for bbc.com and the loupe over the photo read `#A3B5C3`. Rust and web checks pass. **Not verified:** a device; hardware video on Android (may read black); pinch-zoomed pages on iOS (the sampled point is not scaled for zoom); macOS (keeps the page's own guess). New translations are unreviewed (Sinhala, Tamil, Bengali, Urdu, Arabic least certain).

### feat(dark-mode): a dark mode button in the fan, general and specific dark mode, and Appearance for the app only

**Area:** `feat(fab)`, `feat(settings)`, `fix(siteview)`

**Change:** Appearance (Light, Dark, System) now themes OpenMedia's own screens only. On iOS and Android the native plugin no longer applies it to pages (iOS `overrideUserInterfaceStyle` on site views, Android's algorithmic darkening), which fought the dark mode engine; pages see the device's setting, and the dark mode schedule "System" follows it. Dark mode has three layers: general (Settings → Dark mode, the default), specific (an expanded favorite: follow general, always on or off, a method of its own; it overrides general), and a moon button in the floating button's fan, after Incognito and the video controls switch, which turns dark mode on or off for the page in view and overrides both (global when no page is open). Holding the moon opens that site's favorite in Settings, or the general page when the page is not a favorite. The favorite's video controls gain a panel Follow/On/Off choice. Fan layout adds candidates so six favorites plus both optional buttons still fit.

**Verified:** frontend and Rust checks, geometry tests for the extra button, store tests. **Not verified:** on a device by touch except the Android fan and moon tap; small screens; macOS (the window's appearance is still the page's there). Translations of the new strings are unreviewed.

### feat(fab): a color picker and a technology detector on the floating button, off until switched on

**Area:** `feat(fab)`, `feat(settings)`

**Change:** The fan can show an eyedropper and a technology detector after Incognito and the video controls switch. Both are off by default; Settings has a switch for each (`colorPicker`, `techDetector` in `library.json`), and off means the button is not drawn at all. Color picker: tap it, then tap anything on the page; a bar shows the color's `#rrggbb` code with Copy. Technology detector: lists what the page is built with (frameworks, CMS, analytics, services, fonts, hosting), grouped by category, from the page's globals, scripts, styles, generator tag and cookie names matched against Rust's own table; no headers or versions. Neither is offered on desktop, which has no site view to read. Rust runs fixed scripts through the plugin's Rust-only `evaluate` and passes on only validated colors and names from its table.

**Verified:** `fanLayout` tests for every on/off combination, `color_pick` and `tech_detect` Rust tests, the persisted settings, `yarn ts:check`, `yarn lint`, `yarn format:check`, `yarn test`, clippy. **Not verified:** the page scripts and the panels on a device or simulator.

### feat(dark-mode): dark mode for pages, with a dynamic theme engine, a `dark` recipe rule and assistant support

**Area:** `feat(dark-mode)`, `feat(recipes)`, `feat(ai)`, `feat(shell)`

**Change:** Appearance only flipped `prefers-color-scheme`, so a site with no dark stylesheet stayed white. Settings → Dark mode now paints any page dark with a document-start page script modelled on Dark Reader's dynamic theme engine: it rewrites the colours of every readable stylesheet (shadow roots, adopted sheets, `@import`, nested rules, `var()` variants, inline styles) and keeps up with pages that add styles later, analyses images (dark icons inverted, large white diagrams toned down), and leaves pages that are already dark alone. Also Filter, Filter+ and Static methods; brightness, contrast, sepia and grayscale; a dark scheme with presets and custom colours; always / follow the app theme / time-window schedule; themed scrollbars and selection; dark form controls; text stroke; and a per-site choice (follow, on, off, own method) on each favorite. A new declarative `dark` recipe rule (`mode`, `method`, `invert`) carries per-site fixes, is allowed in shared recipes, is validated equally by Rust and the Worker, and the in-app assistant knows it and writes it when a site looks wrong in dark mode. Wiki: [Dark Mode for Pages](docs/wiki/dark-mode.md).

**Verified:** unit tests for the colour maths, stylesheet rewriting, schedule, image classification and teardown; Rust tests for settings, persistence, the recipe rule and the assistant patch; frontend tests and type check. **Not verified:** on-device iOS and Android rendering, real sites with heavy CSS-in-JS, the cost on a long page on a phone. The 16 translations beyond the first 13 languages were machine-written and need a native review (Sinhala especially).

### feat(video): a volume bar in the panel; fix(video): the small player's black corners; fix: float of an embedded player

**Area:** `feat(video)`, `fix(video)`, `fix(siteview)`

**Change:** The panel's sound control was a mute button only. It now has a volume bar beside it that works in feeds (Reels, Shorts) and on watch pages, in frames too: on iOS and Android it sets the device's media volume through a new page-to-app handler, `openmediaVolume` (`get` and `set:<0 to 1>`; iOS cannot set a video's volume from a page and Android sites reset it), and dragging it up unmutes the video; elsewhere (desktop) it sets the video's own volume. Documented in `security.md`. The small player no longer leaves black pointed corners behind its rounded video: the corner window is clipped natively to the box's radius on iOS, and the box and an embedded player's frame are masked so WebKit clips the video layer. The gate on which frame may float, added in #280, is removed: it stopped an embedded player (Miruro) from floating at all.

**Verified:** iOS Simulator: dragging the bar on an Instagram reel and on Miruro's embedded player sent `set:` values to the app, moved the knob, switched the mute icon off and left the reel playing and in place; corners of the corner window and of an embedded player's small player are rounded with no black points. Android emulator: `set:0.8` through the page bridge moved the stream volume from 5 to 12 of 15 and answered `0.8`. Vitest for both volume paths. **Not verified:** a real device (the Simulator's volume cannot be moved, so the bar was checked by what the app received), macOS, the video bar on Android in a feed, and whether the black corners seen before were the ones this fixes on a system picture-in-picture window (those are drawn by the OS).

### fix(siteview): switching to another site or a new tab keeps playing the old page's audio

**Area:** `fix(siteview)`, `fix(shell)`

**Change:** iOS: leaving a page for another floated its playing video into picture-in-picture whatever the site's setting; it now floats only when the site has the picture-in-picture switch on, and is paused otherwise (the page's own small player is unaffected). All platforms: a new tab or an incognito switch only covered the page in front with the shell's blank page, so its video played on underneath; the shell now reports the cover (`set_covered`) and the page is held like one left for another. Android: the pause script reached only the main frame, so players in iframes kept playing on a tab switch or in the background; it now also pauses same-origin iframes and messages every frame (`FRAME_HOLD_SCRIPT`), and the view itself is paused after the frames have had the message.

**Verified:** Android emulator, read from the page through remote debugging: a video in the `tryit` iframe is `paused` with `__openmediaHold` true after switching to another site and after Home, and playing again on return. iOS Simulator: Miruro (iframe player, PiP and keep-playing off) goes silent (audio buffers 6 per 3 s to 0) when a new tab is opened or another site is switched to. macOS: covered through the same `media_steps`, build and clippy only. **Not verified:** a real picture-in-picture window for the "PiP on" path; macOS new tab by hand.

### fix(siteview): media and picture-in-picture left playing after minimizing or closing, on iOS, Android and macOS

**Area:** `fix(siteview)`

**Change:** macOS: a minimized window or hidden app now pauses its pages' media like a page out of sight, and the web view's `setAllMediaPlaybackSuspended` pauses iframes too (before, only the main frame's `video`/`audio` were paused, so an embedded player kept playing on minimize and on a tab switch); a video in a picture-in-picture window is spared. iOS: a picture-in-picture window asked for on leaving the app gets 0.8 s to appear before the page is suspended, and a window kept open in the background is checked every 2 s, so closing it no longer leaves the page's video playing behind it. 

**Verified:** macOS debug build run on this Mac: a bare mp4 and a video in a `tryit` iframe stop (the `HTMLMediaElement playback` power assertion disappears) on minimize and on Cmd+H, a bare mp4 comes back playing, and closing the window quits the app with no audio left; iOS Simulator: media interrupted on minimize, closing a tab stops its audio; Android emulator: audio stops on Home and on recents. `cargo clippy`/`cargo test` for the plugin. **Not verified:** a real picture-in-picture window (the iPhone Simulator does not show one), so the 0.8 s wait and the 2 s check are untested on a device; iframe video does not restart by itself when the window comes back (paused until played).

### fix(video): seek knob, small player and speed fixes from a review of the video controls

**Area:** `fix(video)`

**Change:** `video_controls.js`: the seek knob follows the finger while the bar is dragged (it only moved on release) and a lost pointer capture ends the drag; closing the small player no longer restarts a video the reader paused in it, and pauses instead of playing on when the site removed the video's place; the small player no longer swallows the native background pause (`__openmediaHold`), so a minimized app is not left playing; the seek bar stops 0.25 s short of the end, which would fire `ended` and move a feed on; the speed button moves to the next speed up when the video runs at one the list lacks (1.1× no longer goes to 0.5×); a frame can lift itself into the small player only when it is the page's player frame.

**Verified:** Vitest (6 new cases in `videoControls.test.ts`), iOS Simulator (drag moved the knob to the finger, mini player up and expanded on an Instagram reel). **Not verified:** the hold-with-mini case and the frame gating on a device; the remaining review findings (orientation change, accessibility labels and touch targets, live streams, `remember` gating the speed) are not changed.

### fix(shell): the keyboard stays up after an address is submitted; iOS no longer reports media loads as errors

**Area:** `fix(shell)`, `fix(siteview)`

**Change:** The command bar is hidden, not unmounted, so its field kept focus and the keyboard (iOS: its toolbar) stayed over the page after Go; the field is now blurred when the bar closes. iOS no longer shows WebKit's "Plug-in handled load" (204) and "Frame load interrupted" (102) as an error toast: the page is fine in both cases.

**Verified:** iOS Simulator (iPhone 17 Pro Max) and Android emulator (API 36): keyboard gone after submitting an address; Android audio player goes `started` then `stopped` when the app is minimized and `started` again on return, iOS WebKit media sessions go `Interrupted` on minimize (Movy iframe player, Instagram, bare mp4). **Not verified:** real devices, picture-in-picture windows.

### fix(siteview): minimizing during a video no longer leaves it playing

**Area:** `fix(siteview)`

**Change:** iOS: the page's own small player no longer counts as a picture-in-picture window when the app is left, pages kept alive for the small player are suspended too, a page that does not answer within 0.6 s is suspended, and floats are checked on return. Android: with the app in the background each page's view (and the sign-in window) is paused natively, which also stops media in iframes and players that restart after the script pause.

**Not verified:** on a device or simulator.

### chore(recipes): the library is cut from 143 to 20 recipes

**Area:** `chore(recipes)`

**Change:** Removed 123 low-use official recipes, their fixtures, bundled icons and `categories.json` / `discover.json` entries. Kept: YouTube, Instagram, TikTok, Miruro, Movy, Reddit, X, YouTube Music, Spotify, Apple Music, LinkedIn, Twitch, Facebook, Threads, Snapchat, Netflix, Discord, Telegram, WhatsApp and the messages hub. The thin recipes among them (Miruro, Movy, YouTube Music, Apple Music, Spotify, Netflix) gain more options. Pinterest, Messenger and the other removed sites can come back from git history; saved choices for a removed recipe are simply no longer offered.

### feat(recipes): YouTube's Hide Shorts option also drops Shorts from the feeds as they load

**Area:** `feat(recipes)`

**Change:** The first official recipe to use `prune`. YouTube 2.4.0 adds `shorts-prune-search` (`/youtubei/v1/search`) and `shorts-prune-browse` (`/youtubei/v1/browse`) to the `shorts` option: they delete each `shortsLockupViewModel` from the continuation responses of the page's own requests, so those Shorts are never handed to the page. The path limit of a `prune` removal goes from 10 steps and 120 characters to 16 and 200, because YouTube nests these items 11 and 12 levels deep (Rust `prune.rs`, `recipe-format.md`; the Worker mirror is a separate pull request). A reference pruner in the Rust tests runs each official prune rule over reduced response fixtures in `recipes/fixtures-json/<site>/` (`{ url, body }`, anything marked `dataKeep` must survive); no rule may be idle.

**Limits:** only continuation responses (scrolling, "load more") are pruned. The first page of Home, search and channels is embedded in the HTML as `ytInitialData`, which `prune` does not touch, so the existing CSS `hide` rules still do that part. The deleted item leaves an empty entry in the shelf; the shelf's own `hide` rules cover it.

**Verified:** Rust fixture test and limit tests. Ran the real `prune_runtime.js` in Chromium (iPhone user agent on `m.youtube.com`, desktop user agent on `www.youtube.com`, logged out, 2026-11-17) with these two rules against live continuation responses: Shorts elements after scrolling dropped from 40 to 16 on phone search, 10 to 6 on phone Home and 128 to 38 on desktop search, video results unchanged (158 before and after), no page errors. **Not verified:** a device, a logged-in account, channel pages, the Shorts shelf in watch-page suggestions (no such response was captured), and YouTube's own history wrapping with the redirect rule.

### feat(usage): downtime schedules, a pause screen and a settings lock

**Area:** `feat(usage)`, `feat(settings)`

**Change:** Three local-only additions to Usage, all stored in `usage.json` with serde defaults so old files load. (1) **Schedules:** per site, windows on chosen weekdays during which the site is closed with the same native blur shield as an exhausted daily limit; windows can cross midnight; the shell passes its local date and reads its own local weekday and minute, so Rust has no time zone and DST needs no code (`schedule.rs`, `schedule.ts`, `ScheduleEditor.tsx`). (2) **Pause screen:** an optional per-site delay (5, 10, 15 or 30 s) shown over the page when a session is opened or returned to after a minute away, with a breathing circle, Continue (after the delay) and Close; it never shows for the session already in front, never blocks loading natively, and is switchable per site and for all sites (`PauseCover.tsx`). (3) **Settings lock:** opt-in; while on, limits, schedules, pause screens and recipe options marked protected can be made stricter but not relaxed. "Ask to unlock" (biometric, as incognito) stores the request time in Rust and starts 24 hours of cooling-off; afterwards one relaxing change is allowed and lifts the lock; cancelling is allowed (`usage_lock.rs`, enforced in `Usage` and in `set_site_option`/`ai_accept`, not only in the shell). New commands (shell-only, Pro): `set_usage_schedule`, `set_usage_pause`, `set_usage_pause_enabled`, `get_usage_lock`, `enable_usage_lock`, `request_usage_unlock`, `cancel_usage_unlock`, `lift_usage_lock`, `protect_usage_option`, `unprotect_usage_option`. 41 new strings in all 29 locales. The lock is a commitment device: reinstalling the app or clearing its data removes it. The recipe format is unchanged, so the Worker's `validate.ts` needs no mirror.

**Verified:** Rust unit tests for midnight-crossing windows and schedule containment, the lock state machine (24 h boundary, no restart on re-ask, cancel, one relaxation then lift, clock moved back), command-level enforcement through `Usage` (limits, parts, schedules, pauses, protected options, rollback on a failed save, old-file loading); Vitest for the schedule math, lock mirrors, pause gating and the lock error message; `yarn ts:check`, `yarn lint`, `yarn format:check`, `yarn test`, `yarn check:rust`. **Not verified:** on a device or simulator (no iOS, Android or macOS run): the shield closing at a schedule boundary, the pause cover over a loading page (media may play behind it), the biometric prompt for the unlock request, and the settings screens' layout. Not run on three unrelated sites (invariant 9): the features are site-agnostic by construction and touch no page script.

### feat(recipes): `prune` rule removes items from a page's own JSON responses

**Area:** `feat(recipes)`, `feat(engine)`

**Change:** A new declarative rule type, `prune` (`{ urls: ["/api/feed"], remove: [{ path: "data.items[*]", when?: { key, equals } }] }`), removes items from the JSON that the page's own same-origin `fetch` and `XMLHttpRequest` calls receive before the page reads them, so a feed's reels, suggestions or sponsored items never load, autoplay or count (CSS `hide` leaves them in the page). `src-tauri/src/prune_runtime.js` is embedded in the page script only when a rule applies; Rust (`recipes/prune.rs`) validates the closed grammar (path patterns without a host, dot keys, `[*]`, `[n]`, one scalar `key == value` condition; 8 rules per recipe, 8 urls and 8 removals each) and hands the runtime compiled regexes and steps. It handles only fully buffered JSON up to 2 MiB from the page's own origin and returns the original response on any parse, shape or other failure; it starts, changes and reads no request and sends nothing. Wrapping happens once per page; switching the option off or swapping recipes replaces the rules, so pruning stops on the next response, and five unexpected failures switch it off. Allowed in shared and bundled recipes (a rule, not a script capability: scripts still may not wrap `fetch`); the review screen lists it as "Removes" in all 29 locales. Docs: `recipe-format.md`, `site-runtime.md`, `security.md`, `script-policy.md`, `ad-blocking.md`. The Worker validator (`openmedia-worker/src/validate.ts`) must mirror the schema before a recipe with a `prune` rule can be shared.

**Verified:** Vitest (`src/shared/pruneRuntime.test.ts`: matching, non-matching, non-JSON, malformed, cross-origin and redirected responses, option off and back on, no double wrapping, size cap by length and by stream, `when`, `[*]`, nested paths and indexes, XHR text and `json`, circuit breaker), Rust unit tests for the grammar, caps and page-script delivery. **Not verified:** on a device or against any live site: the runtime is tested only against stub `fetch`/XHR. No official recipe uses `prune` yet, because no endpoint or response shape was grounded in a committed fixture or the repo's research notes (Instagram's native-app paths in Feurstagram are not the web endpoints). The translations of the new review label are machine-made; the Worker mirror is not written.
### feat(recipes): `redirect` rule type, used by YouTube Shorts and Instagram Reels

**Area:** `feat(recipes)`, `feat(engine)`

**Change:** A recipe may now route-guard a path: `{ type: "redirect", when: { path: "/shorts/**" }, to: "/" }`. Rust validates the glob (`*`, `**`, a trailing `/**` also covers the bare prefix, a leading `!` negates) and a same-site `to` that the glob does not itself select (`recipes/route.rs`), and compiles it into the document-start page script (`route_redirect.js`). The script checks on load and after `pushState`, `replaceState`, `popstate` and `hashchange`, calls `location.replace` in the top frame only, never leaves the page's origin, and allows 3 redirects per second per rule (counted in `sessionStorage`) before suspending the rule for the session. It follows the rule's `option`, `choice` and `on`, so switching the option off removes it. It is declarative, so imported and bundled recipes may carry one; the assistant still cannot write one. The official YouTube (`shorts`, 2.3.0) and Instagram (`reels`, 2.1.0) recipes use it and their option text no longer says the address can still be opened. Facebook has a `reels` option but its Reels pages were not captured, and TikTok has no such option, so neither got a redirect. The recipe review screen lists a redirect as "Redirects `/path` → `/`". New text goes through the catalog in all locales. The fixture test lets a fixture page declare its address (`<meta name="openmedia-fixture-url">`) and requires every official redirect rule to fire on one. **The Worker's `validate.ts` (`openmedia-worker/src`) must accept the new rule type and mirror the checks in `route.rs` before a recipe with a redirect can be shared; it was not changed here.**

**Verified:** Rust tests (`route.rs` globs and targets, compile and option/choice/`on` gating, imported recipes may carry one, fixture addresses) and `src/shared/routeRedirect.test.ts` (load, no match, single-page navigation by all four events, negation, loop guard also across reloads, cross-origin refusal, top frame only). **Not verified:** on a device or on the live sites; that YouTube and Instagram's own navigation code and the real `history` wrappers of those sites interact well with the wrapped `pushState`; the Worker.

### feat(favorites): a landing page per favorite

**Area:** `feat(library)`, `feat(settings)`

**Change:** A favorite can open somewhere other than its address. The editor has a "Landing page" field (an address or `/path`) with "Use the address" to clear it; it is empty by default, which is the old behavior. Rust (`library.rs`) accepts only a web address on the favorite's own registrable domain and refuses anything else with a fixed message; a hand-edited file with a foreign landing page loses it on load. It is stored as the optional `landing` of the favorite in `library.json`, so the format version stays 4 and older files load unchanged. A new session of a favorite starts at its landing page from the fan, Tabs and the favorites list, and the app's first launch with no last page opens the first favorite's landing page; a live session is switched to as before. Incognito favorites use the same editor and rules. The favorite's address still identifies it (recipe, hub, icon, live session). Toggling a recipe's star or reordering keeps the landing pages of the other favorites.

**Verified:** Rust tests in `library.rs` (kept across a reload, same-site only, incognito, older file unchanged, foreign value dropped, start page) and `favorites.test.ts` (`resolveLanding`, `favoriteStartUrl`, landing kept when the list is rewritten). **Not verified:** on a device.

### fix(incognito): switching mode shows a blank page

**Area:** `fix(incognito)`

**Change:** Turning incognito on or off left the page that was showing on screen, so a page from one mode stayed visible in the other. Both switches now put up the blank page (`blankTab`, the same cover a new tab uses); the open sessions stay open underneath and are reachable from Tabs and the fan. Covered by a store test; not checked on a device.

### fix(video): the tap panel is put back when a page swaps its body, and shown over a site's full screen

**Area:** `fix(video)`

**Change:** The panel was made once and kept. A site that replaced its `<body>` (single-page navigation) took the panel with it, and every later tap showed a panel that was not in the page, so the site's own controls were all the reader saw. A page's own full screen also covered it. `mount()` in `video_controls.js` now runs each time the panel is used: it puts the panel back on the body, or inside the full-screen element when the site made one (not a `<video>` or `<iframe>`, which cannot hold it).

**Verified:** `videoControls.test.ts` still passes. **Not verified:** on a device.

### feat(fab): incognito moves across the button; a video controls switch beside it; video controls get a page

**Area:** `feat(fab)`, `feat(settings)`

**Change:** In the fan, Incognito now sits on the opposite side of the button from the page buttons (Settings, History, Tabs, Usage), and a new video controls switch sits next to it. Tapping the switch turns the tap panel on or off everywhere (`videoControls.panel`), which gives a site's own player back where the panel does not suit it; holding it opens the new Video controls page (`VideoControlsScreen`, sheet `video-controls`). Settings no longer lists the video choices inline: a single row opens that page. Near the top or bottom of the screen, where the far side has no room, the buttons fall back to one column (`fanLayout` tries the split first at each arc position). New string `fab.videoControls` in all 27 locales. `yarn ts:check`, `yarn lint` and `yarn test` pass; the fan was not looked at on a device.

### fix(siteview): video controls work with epilepsy protection on

**Area:** `fix(siteview)`

**Change:** Epilepsy protection switched the feed player off completely, so it stopped reporting the video in view and the tap panel (pause, seek, speed) had nothing to control. The player now keeps tracking the video in view and only stops starting and retrying playback.

**Verified:** `feedPlayer.test.ts` (new calm-mode case) and `videoControls.test.ts`. **Not verified:** on a device.

### fix(ui): pickers and sheets opened on a scrolled Settings page cover the screen again

**Area:** `fix(ui)`

**Change:** The page-rise animation (`.screen`) used `animation-fill-mode: both`, which left a transform on every full-screen page after the animation ended. A transformed page is the containing block of `position: fixed` children, so the reading-font picker (and any other sheet drawn inside a page) was laid out against the page's scrolling content instead of the screen: on a scrolled Settings page it sat partway up with the page undimmed below it. The animation now fills `backwards` only. Reproduced in Chromium with a fixed child of a scrolled, `both`-filled page (child top -1000 px at scroll 1000) and not with `backwards` (top 0); not checked on a device.

### refactor(video): the player detectors live in their own file; two stale wiki paragraphs removed

**Area:** `refactor(video)`, `docs(wiki)`

**Change:** The detectors for players built with a common library (video.js, hls.js, dash.js, Shaka, Plyr, JW Player, Vidstack, YouTube) moved from `video_controls.js` to `video_detectors.js`, spliced in at the `/*@DETECTORS@*/` marker when the page script is built (`VideoControls::page_script`, and the same replace in `videoControls.test.ts`). The injected script is unchanged. A Rust test fails if the marker is left in. The wiki no longer says the small player opens no system picture-in-picture window and then that it does (`enterMiniPictureInPicture` was removed in #240), and lists JW Player and Vidstack among the detectors.

### fix(fab): nothing of the held floating button is cut off on Android

**Area:** `fix(fab)`

**Change:** The blur-free rim of #259 was drawn outside the button's box and was still cut off flat along the left and bottom for the first moments of a hold (the ring at its start or a quarter filled). While held and with the fan open, on Android, everything is now inside the box: no outer shadow, and the rim is the border (`border-color`). Checked on the emulator: the first frames of a hold and the open state show a whole circle. Not on a real phone.

### fix(fab): no ghost ring while the floating button is held on Android; it rests far enough from the edge to grow

**Area:** `fix(fab)`

**Change:** Two things, replacing the inward shift of #257:
- While the button was held, Android left a frame of its growing ring behind it for as long as the finger stayed down: a second, half-filled ring and a grey square. Switching rules off on the running emulator showed it comes from the button's grow transition (a layer of its own did not help, and neither did keeping its position fixed); with no transition while held the ghost is gone, so on Android the button takes its held size at once (the ring filling is the animation). Checked on the emulator: held 0.4 s, 2.5 s and 4 s, and after release.
- While held and with the fan open, the button's soft shadow was drawn cut off flat along the bottom and the left (clearest when the ring was just starting). In those states on Android it now has a rim with no blur instead (dark 1 px, light 2 px), which cannot be cut off and keeps it visible on a white page. Checked on the emulator: the first frames of a hold and the open state.
- The button rests `FAB_REST_MARGIN` (16 px) from the screen edge instead of 10, which is what its 30 % growth, ring included, needs to stay on screen. Moving it in while it grew (#257) is gone. The back button keeps `EDGE_MARGIN`. The margin was checked by emulating the position on the emulator; not rebuilt, not on a real phone.

### fix(fab): the enlarged floating button stays inside the screen

**Area:** `fix(fab)`

**Change:** The button grows by 30 % while it is held and while the fan is open, but it rests only 10 px from the screen edge, so its growth, ring and all, went past the edge and was cut off (right, top and bottom). While enlarged it is now drawn moved in far enough to stay 4 px inside every edge (`enlargedCenter` in `geometry.ts`); the fan's layout is unchanged. Checked live on the Android emulator by shifting the held button 10 px inward: the whole ring shows. Not tried on a real phone; iOS gets the same placement.

### fix(fab): the hold ring around the floating button is no longer cut off on Android

**Area:** `fix(fab)`

**Change:** While the floating button is held, the ring that fills around it was clipped flat at the top, bottom and sides on Android: its stroke ends exactly on the edge of the SVG it is drawn in, and the SVG clips what is outside. The ring's SVG now has `overflow: visible`. Checked live in a running emulator, held for a moment: the ring is a whole circle. Not on a real phone.

### fix(stats): the closed-part cover returns after a minute

**Area:** `fix(stats)`

**Change:** "Browse other parts" now sets the cover aside for one minute. If the page is still in the closed part when the minute ends, the cover comes back; moving to another part cancels it.

**Verified:** `yarn ts:check`, ESLint, Prettier and the frontend tests. **Not verified:** on a device.

### fix(stats): a closed part no longer freezes the page

**Area:** `fix(stats)`

**Change:** A part over its own limit was frozen natively like a whole site, so a page opened on it (home, for example) never loaded and there was no way to reach another part. Now only a site limit freezes the page. A part limit covers the part with a "Browse other parts" button that sets the cover aside until the page moves to another part; entering the part again brings it back. Time in a closed part is still not counted.

**Verified:** `yarn ts:check`, ESLint, Prettier and 588 frontend tests. **Not verified:** on a device.

### fix(stats): a usage limit closes only what hit it

**Area:** `fix(stats)`

**Change:** A part of a site over its own daily limit (a first path segment such as `/reels`) now closes that page, natively as well as on screen, instead of only stopping the clock. The cover is drawn inside the page's own rectangle rather than over the whole screen, so the hub bar, the floating button and its fan, and every other site stay usable; other parts of the same site open normally from them. A site limit still closes every part.

**Verified:** `yarn ts:check`, ESLint, Prettier and the stats tests, including a new `pageLock` test. **Not verified:** on a device.

### fix(fab): no square shadow around the floating button and its fan on Android

**Area:** `fix(fab)`

**Change:** With the fan open on Android, each button had a lighter rectangle around it where the dark scrim did not show: the wide soft shadow (`0 6px 20px`) was drawn as a rectangle. Found on the emulator by switching rules off live through the WebView's remote debugging: layer settings made no difference, removing the shadow did, and a `drop-shadow` filter was worse (a white outline). On Android the button and the fan items now use a tight shadow (`0 2px 4px`), which stays visible on a white page. Checked live in a running emulator, idle and open; not on a real phone. iOS keeps the soft shadow.

### fix(fab): the open fan on Android is drawn whole, not as stale copies

**Area:** `fix(fab)`

**Change:** On the Android emulator, long-pressing the floating button left the open fan half repainted: its buttons repeated at other heights, grey tiles where their shadows had been, the dark scrim cut off part way, and the favorite button missing. The page's DOM was correct (six items, one each); the shell's transparent view just did not redraw. The scrim, the fan items, the glass buttons and the badges now get layers of their own (`will-change`, `.fan-scrim`). Checked by injecting the same rules into the shell of a running emulator through the WebView's remote debugging: two long presses drew the fan whole, with the favorite button. A small light square stays behind the incognito badge. Not rebuilt or tried on a real phone; iOS is not affected.

### feat(video): official recipes may use videoMenu; JW Player and Vidstack quality lists from any site

**Area:** `feat(video)`, `feat(recipes)`

**Change:** Asked to give the built-in recipes' sites the player options, I looked at each player on the Android emulator through the WebView's remote debugging. What came out:
- **Miruro** (its player is `strm.cx`, built with Vidstack) and **Internet Archive** (JW Player) are not recipe cases: their players are libraries, so detectors cover them and every other site that uses them. Added JW Player (quality levels from `getQualityLevels`) and Vidstack (`media-player.qualities`, with Auto) to the detectors in `video_controls.js`. Checked on a Vidstack page with an HLS stream on the emulator: the list (Auto, 1080p to 184p) appeared and picking 480p set the player to 480p. Miruro's stream and Archive's have one level each, so neither shows a list today; JW Player is checked only against its live API shape and fake objects.
- **Researched every video site with a recipe** (web research by three agents plus the emulator) and wrote what each player is built with, with its evidence and what is missing, in `docs/wiki/video-players.md`. Most rows rest on research or memory, not first-hand checks: the services behind logins, DRM or an app wall cannot be opened here.
- **Players kept in a closure are found:** hls.js and Shaka classes are wrapped as the page defines them (the script runs first), and every player made is remembered by the video it is attached to (`Symbol.for('openmedia.players')`), so the quality list no longer needs the player to be a global. Checked on the emulator with an hls.js page whose player is in a closure: the list appeared. Rumble (a global `Hls` class) is the case it is meant for; its page did not run the controls in my emulator session, so Rumble itself is not checked.
- **`videoMenu` rules are allowed in official recipes** (`Source::Official`, and installed copies of `market.official.*`), still refused in community, imported and shared recipes (AGENTS.md invariant 7 says so now). No official recipe uses one yet: Dailymotion's player menu did not open from synthetic or touch input in its frame, Vimeo's controls are hashed CSS modules shown on hover, Rumble's and Bilibili's players did not load without their app. Writing selectors I cannot run would break the rule that recipe rules are tested.

### feat(ai): tools for the assistant and the video controls to offer a site's own player options (quality, captions, audio)

**Area:** `feat(ai)`, `feat(video)`, `feat(recipes)`

**Change:** Site knowledge belongs in recipes, so what only a site's own player knows is not hard-coded. Four pieces:
- **Detectors (no recipe, no AI):** the panel finds the quality levels of players built with video.js, hls.js, dash.js, Shaka, Plyr and YouTube's player object from the video element itself, on any site (`libraryGroups` in `video_controls.js`). Checked on an hls.js page on the Android emulator: the list (Auto, 144p to 1080p) appears and picking 480p moved `hls.currentLevel` to that level. Not run against the other libraries (fake objects in unit tests).
- **`videoMenu` rule (no code):** `{type:"videoMenu", kind, title, open:[{css}], items:{css}, selected:{attr|class}, close?}`. The app clicks the site's own menu open (`open`, in order), reads the entries `items` matches, and picks one by clicking (`video_menu.js`, embedded in the page script only when a recipe has one). Validated in Rust like selectors; refused in imported recipes, since it clicks the site's controls (invariant 7); the assistant counts its first `open` selector like a style rule's, so a menu with no way in is repaired. Checked on a test page on the iPhone 17 Pro Max simulator and the Android emulator: the group appears in the panel, picking 720p drove the page's own menu.
- **Script hook:** `document[Symbol.for("openmedia.videoOptions")]` for what a rule cannot do; prompt version 6 teaches the assistant to prefer a menu rule and to write the script otherwise.
- **Inspection tools for the assistant** (`ai/inspect.rs`): before it answers, on a page with video or a big frame, it may run up to 3 rounds of read-only tools, `list_media`, `inspect(selector)` and `player_api` (names, never values), and what it found goes into the request as a fenced block of untrusted data, redacted like the snapshot. The preview shows the system message that says so, but not the findings, which exist only at send time. Any failure there is ignored. The probe scripts were run in headless Chrome against a test DOM (videos, a shadow root, an iframe, a `window.hls`): shapes as intended. Not run: a real model with real tool calls.
- Found on the way: the panel treated a click a script made (the menu rule's own) as the reader's tap, so it never stayed up; presses with `isTrusted === false` are now ignored by the controls.
- Limit: the assistant sees only the redacted snapshot and what the tools return; a player that builds its menu only when opened may need the user to open it first.

### fix(video): the video controls and the drag work on any page with a big video, in a frame or a web component too

**Area:** `fix(video)`

**Change:** The controls ran only for pages that said they were watch pages (`og:type` `video.*`, or a path like `/watch`) and only in the top frame, on videos found by `querySelectorAll('video')`. Reported on Miruro: no panel and no drag. Its player is a `<strmcx-embed>` web component whose shadow root holds an iframe, which holds the `<video>`. Now:
- A non-feed page with a visible video over 15 % of the screen, or such a frame, counts as a watch page (`watchPage()`).
- Videos inside shadow roots are found (`allVideos()`; `attachShadow` is wrapped once per page to note the roots, open or closed).
- The controls also run inside a frame that is over 15 % of the screen (`framed`): the panel works on the video there, and a drag down or the float button messages the page (`postMessage`, `om` messages), which moves the frame itself to the corner with `position: fixed` (moving it in the document would load it again), shows the close/expand/pause buttons over it, and tells the app (only the top page talks to the app). The page also holds the app's pull to refresh while such a frame is at its top. Touch positions in a frame use screen coordinates, because the frame moves under the finger.
- A slow drag down on YouTube left the video at double speed: YouTube's press and hold for 2x starts with the touch, the drag keeps the rest of the touch from the site, so the hold fired and was never ended. The video's speed is now kept while a drag lasts and for 0.8 s after (`holdRate`). Checked on the iOS simulator with a 1.8 s drag: the speed after expanding is 1x. Not compared against the build before the fix.
- The panel shows a captions button (`cc`) and, when a video has several audio tracks, an audio button, for whatever the browser itself knows of the video: `video.textTracks` (subtitles, captions) and `video.audioTracks` (Safari). Each press goes to the next track and then off; the name of the track shows beside the buttons; with none, no button. Quality cannot be offered the same way: there is no browser API for the levels of a stream a site plays through its own code, and a site that draws its own captions (YouTube) or picks its own quality keeps them to itself. Checked on plyr.io on the iOS simulator and the Android emulator (captions on); YouTube shows no captions button, as it has no text tracks.
- The panel has a full screen button in its top right corner and the small-player button in its top left (`toggleFullscreen`): iOS's own player for a video (`webkitEnterFullscreen`), else the browser's full screen, with the whole picture shown (a site's own styles cropped it); pressing it again leaves it. Android had no full screen at all (the web view ignored every request, the site's own buttons included): `SiteViewPlugin.kt` now shows the page's full screen view over the window (`onShowCustomView`), hides the system bars and draws a close button, since the video has no controls there. Checked on the Android emulator: enter, whole picture, close.
- A frame or video that is off the screen counted as a positive area (two negative sides multiplied), so a hidden 0x0 frame at -1000,-1000 beat the real player in `playerFrame()` and `focus()`; found on the Android emulator. Fixed.
- Checked on the iPhone 17 Pro Max simulator: Miruro (iframe in a shadow root: drag to the small player, corner window, video keeps playing), a bare `.mp4` page, archive.org (panel works in the frame; after the drag the small player vanishes again, the site seems to replace its frame when the window shrinks), YouTube (drag, full screen button), Wikipedia (no video: untouched). Android emulator: Miruro (drag moves the frame to the corner), YouTube (drag), Wikipedia (untouched).
- Not covered: a player with no `<video>` (canvas, plugin), and a frame whose player the site sizes small until played.

### feat(video): drag the player down to shrink it into the small player, as in the YouTube app

**Area:** `feat(video)`

**Change:** On a watch page (not a feed), dragging the video down from the top of the page shrinks it as the finger goes into the small player in the corner (`dragStart`/`dragMove`/`dragEnd` in `video_controls.js`). Let go past 20 % of half the screen, or flick down, and it stays (the app then moves the page to the corner, as with the float button); short of that it goes back. Sideways drags (seek) and up (scroll) stay with the site. Feeds (Shorts, Reels) are unchanged: the swipe still goes to the next video. Needs the video controls on. A watch page at its top now counts as scrolled to the app's pull to refresh (`document[Symbol.for('openmedia.holdRefresh')]`, read by the touch scripts in the Android and iOS plugins), because on Android the refresh layer took the drag before the page saw it, so a pull down at the top of a watch page no longer refreshes it. Checked on the iPhone 17 Pro Max simulator and an Android emulator (drag, small player in the corner, page behind); not on a real device.

### fix(video): a press on the small player's or panel's button no longer clicks the page under it (Android, desktop)

**Area:** `fix(video)`

**Change:** On Android, pressing the small player's expand or close button (or the panel's float button) acted on the page beneath: the button took the release and went away, and the click a touch ends with, a moment later at the same spot, landed on whatever was there now. With the expand button over a related video's thumbnail, the page navigated to that video. The click that follows a press on one of these buttons is now swallowed (500 ms). Found by a full test on the Android emulator and the native Mac build; checked on the emulator: the expand button now puts the video back on the same page. iOS is not affected (the corner window is its own view).

### fix(video): the small player keeps playing when a feed pauses its video (Reels)

**Area:** `fix(video)`

**Change:** On Instagram Reels the small player paused by itself, and pressing play paused it again at once: the page's feed logic still treated the lifted video as a feed item, and the site pauses what it thinks is out of view. While the small player is up, the feed player leaves the videos alone, a pause the site makes through the video's own `pause()` is refused, and one that gets past that (called on the prototype) is undone up to four times in three seconds. Only the player's own button pauses it; closed, the page's own pause works again. Checked on the simulator with YouTube Shorts (pause stays, play resumes); Instagram could not be tested, since its sign-in is not on the simulator. Unit tests cover both pause paths and the feed player standing down.

### fix(adblock): the lists no longer hide every SVG on every page

**Area:** `fix(adblock)`

**Change:** With the wider lists (#241), every page lost its icons and logos: YouTube's header and like buttons, the video controls' own icons, anything drawn as an `svg`. uBlock's unbreak list has `redtube.com#@#svg`, an exception for a hide that no list has; the converter turned it into "hide `svg` everywhere except redtube.com" and every group carried it. Found by turning ad blocking off (icons came back), then scanning the generated rule files. A hide that applies everywhere but a few domains is now kept only when the lists have the generic rule behind it, and the converter revision changed so installs rebuild their cached rule lists. Two tests: a lone exception hides nothing, and no bundled group hides `svg`.

### feat(adblock): more filter lists, exceptions that apply, link cleaning, weekly list refresh

**Area:** `feat(adblock)`

**Change:** Bundled lists grew from three sources (four on iOS) to fourteen in six WebKit rule lists: uBlock (filters, privacy, badware, resource abuse), Brave first-party, regional and CNAME lists, AdGuard Mobile and Peter Lowe's list join EasyList, EasyPrivacy and Brave. The uBlock Unbreak and Quick fixes exceptions are copied into every list, because WebKit applies an exception only inside its own list; before, exceptions never reached another list's blocks. Following a link now removes tracking parameters (`fbclid`, `gclid`, per-site ones) and replaces redirect-tracker addresses with their destination (Brave's query-filter, clean-urls and debounce data, `openmedia-link-cleaner.js`). `scripts/update-blocklists.sh` validates every download and `.github/workflows/blocklists.yml` refreshes the lists weekly as a pull request and compiles them with WebKit (`scripts/check-blocklists-webkit.sh`). Brave resource bundle updated from 17 to 24 resources. Verified: Rust conversion and rule-behavior tests, 16 link-cleaner vitest cases, all six groups compiled by macOS WebKit. Not verified: simulator, device or Android behavior, live-site breakage; there is no per-site allowlist yet. The `src-tauri/target` build cache of the main checkout was reused because the disk was full.

### fix(video): the corner player no longer tears or goes black over a page that plays a video (iOS)

**Area:** `fix(video)`

**Change:** Over a page that plays a video of its own (YouTube's home page autoplays previews), the corner window drew torn or black: a page moved to the corner was hidden and shown again on the way, and the page in front drew its video layers over it. It is now placed in the corner at once, never hidden first, and sits above the page in front. A muted video in the front page (a feed's preview) no longer ends the player; a video playing with sound still does. Checked on the simulator over YouTube's home page. Removing the regenerable `src-tauri/target` caches for the device and Android targets was needed to build (disk full).

### feat(video): an expand button on the corner player; clear corners; no minimize window (iOS)

**Area:** `feat(video)`

**Change:** The corner player has an expand button (top left): it puts the page back in front as it was, with the video back in its place, and closes the page that took its place. The corner window's corners showed white (an opaque web view behind the page's rounded box); the view is now non-opaque. The system picture-in-picture window the small player opened when the app was minimized is removed again (`enterMiniPictureInPicture`): it could only be tested on a device, which is not reachable from here. Checked on the simulator with YouTube: float, expand, and the original watch page came back playing.

### fix(video): the small player survives any navigation, including YouTube's own (iOS)

**Area:** `fix(video)`

**Change:** Navigating inside a YouTube page (its logo, Home, another video) disposes YouTube's player and removes its video element, wherever the small player had put it, so the player was left up empty: a black box with a pause icon. Logged on the simulator; handing the navigation to the app did not help, because YouTube disposed the player anyway. Now the float button moves the whole page to the corner as it is, untouched, and opens the page before it (else the site's start page) in a fresh view: nothing in the kept page navigates, and the reader can go anywhere. A small player whose video is taken out of its box closes instead of staying black. The player no longer ends when the page in front plays a video of its own: the two share the system's one audio, so the one started last pauses the other, and the corner's play button starts it again. Checked on the simulator with YouTube: float, YouTube's own navigation in the fresh view, open a video there, and the corner player kept its place and played again on its play button. Not verified on a device; the fresh view has no back history.

### feat(video): the small player becomes a system window when the app is minimized (iOS)

**Area:** `feat(video)`

**Change:** The small player is part of the app, so minimizing the app took it away. Leaving the app now opens the system's picture-in-picture window for the small player's video, whether the player is over its own page or in the corner over another (`enterMiniPictureInPicture`), and coming back puts the video back in the small player. Not verifiable in the iOS Simulator, which reports no picture-in-picture support (nothing outside the app can be drawn there); a device is needed.

### fix(video): the small player in the corner no longer shows black, and follows an address to another site (iOS)

**Area:** `fix(video)`

**Change:** The page moved to the corner was clipped to rounded corners with a native layer mask (`cornerRadius` and `clipsToBounds` on its `WKWebView`); WebKit draws an accelerated video (YouTube's) black under such a mask while the sound plays on. The rounding is now done inside the page. Opening an address on another site (a new session, not Back or a link) also left the player behind; that path now puts the old page in the corner too. Found by logging the corner page's video (decoding, visible, 211 x 119) and by testing with and without the mask on the simulator.

### fix(video): the small player no longer hangs a page that restyles its video (YouTube)

**Area:** `fix(video)`

**Change:** The small player re-applied its styles to the lifted video on every change of the video's style. YouTube's player restyles its video on every change too, so the two fed each other without end: the page's content process sat at 96% CPU and the page, and with it the app, stopped responding after a tap on another video. The re-apply now waits 250 ms, runs only when the box's styles are gone, and gives up after 40 times. Found by sampling the spinning process on the simulator.

### feat(video): the float button opens a small player in the bottom right corner

**Area:** `feat(video)`

**Change:** The float button in the video controls no longer asks the system for a picture-in-picture window (which on a device froze the page and on the simulator showed nothing). It lifts the video out of the page into a small player in the bottom right corner, above everything, with its own close and play/pause buttons and a drag anywhere else on it; the page's own player is left empty. Close, the end of the video, or a site loading another video into the same player puts the video back where it was. It works on every platform. On iOS, tapping a link, Back or the address bar while it is up keeps the page alive as a small window of its own in the corner, so the video plays on over the next page until it is closed (`placeCorner`, `miniWindow`); a minimized app keeps the page out of suspension while the player is up. The failure line and the app-side float request are gone with the system window.

### fix(siteview): a cold start whose last page cannot load no longer sticks on the logo (iOS)

**Area:** `fix(siteview)`

**Change:** The launch logo came down only when a page painted. When the page restored at launch failed before it committed (offline, server down), nothing painted, so the logo stayed under the error with no spinner and no way forward. A failed load now takes the logo down, so the app shows its dark backdrop, the controls and the error.

### fix(siteview): a floating video keeps playing when the app is minimized, and the panel says why a video would not float (iOS)

**Area:** `fix(siteview)`

**Change:** Leaving the app now opens a floating window for the playing video on any site, not only those in the picture-in-picture list; the page stays alive (not suspended) while its window is open, and the flag resets when the app returns. When the float button cannot float a video, the panel shows a line (supported, mode, error) for nine seconds instead of closing silently. Not verified on hardware: the simulator has no picture-in-picture window.

### feat(siteview): a float button in the video controls, and a floating video that survives Back (iOS)

**Area:** `feat(siteview)`

**Change:** The video controls panel has a new button beside mute (a picture-in-picture icon). It takes the video out of the page into a floating player that plays until the reader closes it; pressed again, it puts the video back. The page tries first; if the engine refuses without a gesture it recognises, it asks the app, which runs the request from outside the page, where WebKit counts it as one. The button is shown only where the engine can float a video (iOS Safari's engine), so it is not there on Android or desktop.

A floating video now survives leaving its page. Before, Back and an address typed in the command bar loaded the next page in the same web view, which destroys the page and the window with it (only a favorite's Home kept it, by switching to another view). Now, when the page in front has a video floating (opened from the button, or a video with sound playing), the app puts a fresh view in the session for the next page and keeps the old page alive, hidden, for the window. The hidden page cannot navigate and sends the app nothing. It is dropped when its window is closed, or when the page in front plays a video of its own. One cost: the fresh view has no history, so the Back arrow is dim until the reader navigates again.

**Verified:** Vitest (`videoControls.test.ts`: the button, the page's own try, the app's fallback, no button where the engine cannot float), ESLint, `tsc`, `swiftc -parse`; on the iOS 26.5 simulator, with the float answer forced on because the simulator reports no picture-in-picture support (`webkitSupportsPresentationMode` is false): an address change swapped in a fresh view and the old page kept running (its log kept ticking), Back showed the earlier page, and opening a page that plays its own video ended the float. The button shows beside mute and the panel steps aside when it is pressed; the page reports the app's handler is present. **Not verified:** the floating window itself and any of this with real picture-in-picture, on a device; Android.

**PR:** n/a

### fix(siteview): no mute icon pops on a tap in Reels

**Area:** `fix(siteview)`

**Problem:** Since the press was given back to the site (so swiping works), Instagram's Reels showed their sound badge (a dark circle with a speaker) on every tap.

**Change:** After a press on the video, whatever small, visible thing sits near the video's centre (at most 35% of the video, 16 px or more) gets `opacity: 0` and `visibility: hidden` for 1.5 s, then its own values back. It is found by scanning the page, not by where it is hit or what it is made of: the badge takes no pointer and sits inside the site's big tap-catching button. The scan runs every 60 ms for that time and stops, giving everything back, the moment the press moves (a swipe) or the browser cancels it, so a swipe is never slowed or left with things hidden. The cancel this script sends the site after a tap is ignored.

**Verified:** Vitest (`videoControls.test.ts`), ESLint, `tsc`; on the iOS 26.5 simulator on Instagram Reels: 0.12 s and 0.3 s after a tap the badge is not shown (it was before this change), and three taps each followed by a swipe still landed on a new Reel. **Not verified:** other sites' tap icons; Android; a device; the cost of the scan on a very large page.

**PR:** n/a

### fix(siteview): swiping and dragging a Short or Reel works again

**Area:** `fix(siteview)`

**Problem:** After the tap-controls change, sliding to the next video or dragging one often did nothing in Shorts and Reels, and a Reel sometimes stopped with the next one showing a little at the bottom. A press on the video was hidden from the site until the touch was known to be a tap, so a page that drags with pointer events never saw the drag begin (and a replay of the press, tried as a fix, gave it a wrong start time, so its snap overshot). Separately, the touch of a swipe made within 0.7 s of a tap was swallowed with the tap's.

**Change:** The press is always the site's again. A tap is still found from the pointer and the touch and kept from the site (pointer release, touch end and click, once each); the sound is still put back if the press changed it. What a tap leaves waiting (its touch end and click) is dropped when the next press begins, so a swipe after a tap is never swallowed, and a site button tapped soon after a tap gets its click. A Reel's mute icon may flash on a tap again: that is the price of letting the site have the press.

**Verified:** Vitest (`videoControls.test.ts`), ESLint, `tsc`; on the iOS 26.5 simulator on Instagram Reels, six swipes (plain and right after a tap) each landed on a new, fully snapped Reel. **Not verified:** YouTube Shorts after this change (the run did not finish), Android, a device.

**PR:** n/a

### fix(siteview): a tap never mutes or unmutes a Reel, and Instagram's "Continue watching in the app" wall is hidden

**Area:** `fix(siteview)`

**Problem:** On Instagram Reels a tap showed the panel and also unmuted, and the tap that closed the panel muted the Reel again: Instagram toggles the sound on the press, before the app knows the touch is a tap. Separately, "Continue watching in the app" (with Sign up for Instagram and Open app) sometimes covered a Reel and nothing hid it: it is not a dialog, so the existing app-prompts rule missed it.

**Change:** The press on the video is no longer shown to the site (a press on one of the site's own buttons still is), so a player that toggles the sound on it, with an icon that pops in, never does; a touch that is a swipe reaches the page through its own touch events. As a safeguard the sound is also noted on the press and put back if it changed, so only the panel's mute button changes it. The Instagram recipe (2.0.2) gets `reel-app-wall` under the on-by-default app-prompts option: it hides the `div[role=group]` that holds the backdrop and the card, found by its `a[href*="/accounts/signup"]`. Found by driving headless Chrome with an iPhone user agent over CDP, logged out, on `/reels/` after scrolling to the next reel (it appears on some loads only); a fixture (`logged-out-reel-wall.html`) covers the rule.

**Verified:** Vitest (`videoControls.test.ts`), `cargo test --lib` (the fixture test), ESLint, `tsc`; on the iOS 26.5 simulator on a Reel: the sound state is the same after a tap, a second tap and a third, no mute icon shows 0.25 s after a tap, and a swipe still moves to the next Reel. **Not verified:** that the wall is hidden on a device (the simulator's Instagram is logged in; it showed in headless Chrome only).

**PR:** n/a

### fix(siteview): the panel no longer opens a site's menu, takes Instagram's tap catcher, and a leaving page's video floats (iOS)

**Area:** `fix(siteview)`

**Problem:** On Shorts a tap that showed the panel also opened YouTube's long-press menu (Description, Save to playlist, Captions, Playback speed) under it. The page saw the touch begin and never saw it end, so its hold timer ran out. (The same thing made a watch page show its hold-for-2× badge.) Taps on the panel's empty parts fell through to the site's buttons beneath it. On Instagram Reels a tap only muted, because the player puts one transparent `role=button` over the whole video and that was taken for one of the site's buttons.

**Change:** A tap the panel keeps is now followed by a `touchcancel` to the site, so no hold timer fires. The panel's card catches touches, and touches on it are kept from the site's handlers. A button that covers at least half the video is the site's tap catcher, not a button. A tap is also found from the pointer, which is cancelled for the site like the touch, because Instagram mutes when the pointer is released, before the touch ends. On iOS, leaving a page that is playing a video with sound (Back, an address, a favorite, Home) floats the video in a picture-in-picture window instead of suspending the page; the page stays alive, hidden, until the window is closed or the page in front plays a video of its own. This applies to every site, not only those with the picture-in-picture switch on (that switch still decides leaving the app).

**Verified:** Vitest (`videoControls.test.ts`), ESLint, `tsc`, `swiftc -parse`; on the iOS 26.5 simulator on YouTube Shorts: a tap shows the panel and no menu opens, and a tap on the panel over the Comments button does nothing; switching favorites and opening addresses still works with the float attempt in the path. **Not verified:** that Instagram no longer mutes on a tap (unit-tested only); the floating window itself (the simulator reports no picture-in-picture support, so the attempt always answers no there), Instagram Reels (no account), Android (no mini player is built there).

**PR:** n/a

### feat(siteview): tap a video for OpenMedia's own controls, with a height per favorite

**Area:** `feat(siteview)`

**Change:** In full-screen feeds (Shorts, Reels, TikTok) the controls are hidden until the video is tapped. A tap now shows OpenMedia's panel in place of the site's own tap: pause and play, back and forward 6 seconds, mute, speed, the time left and a seek bar. It goes away after a few seconds, but stays on a paused video. A tap on a button of the site's own is left to the site. A watch page keeps the site's own player, which has much more (captions, quality, hold for 2×); a switch, "Also on full videos", in Settings and per favorite, off by default, puts the panel there too. The remembered speed and sound are now applied only where the panel is in charge; before, a saved 2× was put on every video, which made YouTube show its own "2×" badge on a watch page. There is no volume bar: sites reset a volume a page sets, so it only snapped between muted and full; mute is a button. A tap is found from the touch, because the watch page's player cancels the click. The panel is on by default; Settings > Video controls can turn it off and sets how high it sits (16 px by default). Each favorite's edit form has the same two choices for that site alone: turn the panel off to get the site's own controls back, or give it its own height. The old always-visible seek bar and speed button switches are gone (their choices are not kept; the panel has both). The page script gets the per-site choices by registrable domain, so no site is named in the engine. A double tap to like no longer reaches a site while the panel is on there; turn the panel off for that favorite to get it back.

**Verified:** Vitest (`videoControls.test.ts`, `feedPlayer.test.ts`, the i18n catalog), `cargo test --lib`, clippy, ESLint, `tsc`; on the iOS 26.5 simulator (Shorts and a watch page) and an Android API 36 emulator (Shorts, before the watch-page and touch-tap changes): the panel shows on a tap and the site's own tap is kept from the site, pause, play, skip, mute and speed work, it hides after a few seconds and on a second tap, a per-site height moves it, a per-site off gives the site's own controls back, and the Settings and favorite forms save to `library.json`. **Not verified:** a physical device; Instagram, Reels and TikTok (no account); the translations are machine-made.

**PR:** n/a

### fix(siteview): the seek bar sits clear of the bottom edge

**Area:** `fix(siteview)`

**Problem:** The seek bar and its time-left and speed row were fixed at `bottom: 0` of the page, so on iOS they sat under the home indicator and on Android against the gesture bar.

**Change:** The controls are now 16 px above the bottom edge plus the page's bottom safe area (`env(safe-area-inset-bottom)`).

**Verified:** Vitest (`videoControls.test.ts`), the iOS 26.5 simulator (iPhone 17 Pro Max) and an Android API 36 emulator on YouTube Shorts: the bar sits above the home indicator and the gesture bar. **Not verified:** a physical device; a three-button Android navigation bar.

**PR:** n/a

### fix(ui): the loading spinner always spins

**Area:** `fix(ui)`

**Change:** `Spinner` used `motion-safe:animate-spin`, so with the system's reduced-motion setting on, the ring opened on a site stayed still and looked stuck. It now spins always.

**Verified:** Not run. Not checked on a device.
### fix(siteview): Instagram's home feed no longer lags, and Reels and Shorts start without a tap

**Area:** `fix(siteview)`

**Problem:** The home feed stuttered on pages with video. Every page ran two whole-document mutation observers (the feed player's, which searched each added node for videos, and the iOS picture-in-picture guard's), and Instagram changes the DOM constantly while scrolling. Shorts stopped on a still frame after a swipe until a tap: reproduced on the iOS 26.5 simulator, where YouTube now parks the paused video at `left: -9999px` as well as above the screen, and the player, which only undid the vertical park, found no video in view and never played. Reels sometimes stayed still until the reader swiped on and back: a site pause right after a tap on its tab bar was taken for the reader's and kept the video paused. A play refused even when muted (low power mode) was never sent to native play.

**Change:** The player places a parked video by its wrapper whichever way it was parked. The feed player ignores mutations outside a feed (videos still reach it through their own events). The picture-in-picture guard listens for `play` and `loadstart` instead of observing the document. A pause counts as the reader's only once the video has played for 600 ms. A refused muted play also asks native code to play. Pull to refresh is not swapped in or out while the page is still moving or pulled past its top.

**Verified:** Vitest (`feedPlayer.test.ts`: four new tests that fail on the old script; full suite), ESLint, `swiftc -parse`, and on the iOS 26.5 simulator on YouTube Shorts: before, the first swipe left a frozen frame until a tap; after, swipes through Shorts keep playing without a tap. **Not verified:** a device; Instagram (needs a logged-in account); whether the native refresh-control guard removes the snapping.

**PR:** n/a

### feat(ui): frosted, translucent title card on full-screen pages

**Area:** `feat(ui)`

**Change:** `Screen` (settings, favorites, tabs, history, library, stats, paywall and the other full-screen pages) now pins its title card to the top as translucent glass (`bg-ink/60`, `backdrop-blur-xl`, saturated) and the page scrolls underneath it. The page itself is the scroller and the header is `sticky`, so the body starts below the card and no height is measured; `scroll-padding-top` keeps `scrollIntoView` targets clear of the card.

**Verified:** `tsc`, ESLint, Prettier, Vitest. **Not verified:** how it looks on a device (iOS, Android, desktop), including Android's `backdrop-filter` and the light theme.

### chore(recipes): trim the official library from 320 to 142 recipes

**Area:** `chore(recipes)`

**Change:** Dropped the long tail: niche archives, regional news, obscure radio/music directories, free-TV aggregators, dev/productivity and tech-brand sites. Kept what people open daily: video and anime streaming, music, radio, podcasts, social, shopping/e-commerce, search, AI, major news, maps/travel. Removed the recipe, fixtures, bundled icon, category and discover entries for each; the Popular shelf now leads with media and shopping.

**Verified:** see PR. **Not verified:** on device.

**PR:** n/a

### fix(android): align 64-bit native libraries for 16 KB memory pages

**Area:** `fix(android)`

**Change:** Google Play rejected version code 1009: "Your app does not support 16 KB memory page sizes". NDK r27 links with a 4 KB maximum page size, so `libopenmedia_lib.so` had 4 KB-aligned LOAD segments. `src-tauri/build.rs` now passes `-Wl,-z,max-page-size=16384` when linking the cdylib for `aarch64` and `x86_64` Android (32-bit ABIs are exempt).

**Verified:** Built the arm64 release APK; `llvm-readelf` shows LOAD alignment `0x4000` (was `0x1000`), and `zipalign -c -P 16` passes. **Not verified:** x86_64 build, Play Console re-upload, on a 16 KB device.

**PR:** n/a

### feat(siteview): picture-in-picture for a favorite's videos, off by default (iOS)

**Area:** `feat(siteview)`

**Change:** A favorite's editor has a new switch, "Picture-in-picture video" (off by default, iOS only, not offered for incognito). When on, the site's video can float in a PiP window from its player, and a playing video with sound floats on its own when you leave the app and returns when you come back, as in YouTube. When off, every `video` on the site gets `disablepictureinpicture`. The list is saved in `library.json` (`pictureInPictureSites`, registrable domains) and passed through a Rust-only plugin method, `set_picture_in_picture`. The iOS app gains the `audio` background mode, which PiP requires. Android and macOS accept the list and do nothing. New strings `favorites.pictureInPicture` and `favorites.pictureInPictureNote` in every locale.

**Verified:** Vitest (`app`, `i18n`), `tsc`, ESLint, Prettier, `cargo test` (`library`), `cargo clippy --workspace -D warnings`, and the Swift plugin compiled for `aarch64-apple-ios-sim` at iOS 17 (`IPHONEOS_DEPLOYMENT_TARGET=17.0`). **Not verified:** on a device or simulator: that WebKit starts PiP when the app resigns active, that the video keeps playing while floating, and App Review's answer on the audio background mode.

**PR:** n/a

### feat(tabs): reset a tab to its start page

**Area:** `feat(tabs)`

**Change:** Each open tab on the Tabs page has a reset button beside close. It reopens the tab on the address it was opened with and drops its Back history, including pages restored from before a restart. The only open tab can now be closed too, leaving the empty page. New string `tabs.resetOne` in every locale.

**Verified:** `tsc`, Vitest (`app`, `i18n`, `tabs`). **Not verified:** on a device.

**PR:** n/a

### fix(adblock): YouTube video ads no longer leave a black screen, and Shorts ads are removed

**Area:** `fix(adblock)`

**Problem:** On YouTube the ad's video request was blocked but the ad stayed scheduled, so long videos showed a black screen. Shorts and feeds still carried ads. The uBlock Origin scriptlets in Brave's lists that remove ads from the player data never ran: the bundled resource set does not contain them, and Android had no YouTube rules.

**Change:** New scriptlet `openmedia-youtube-ads` (`blocklists/openmedia-youtube-ads.js`, enabled by `blocklists/openmedia-specific.txt`) strips ad lists and ad items from player, feed, search and Shorts responses on every platform, and a watchdog skips or reloads an ad that is already in the stream. Scriptlets now also match `www.`/`m.` forms of the starting host. YouTube recipe 2.2.0 hides ad slots in phone feeds and between Shorts.

**Verified:** `cargo test` (`ad_block`, `recipes`), Vitest (`youtubeAds.test.ts`). **Not verified:** on a device against live YouTube ads.

**PR:** n/a

### feat(favorites): the rest of the favorites get pages of their own

**Area:** `feat(favorites)`

**Change:** There is no telling how many favorites someone has, so the lists no longer grow in place. The Tabs page shows quick access and, past the first six, a *More favorites · N* button to a Favorites page that lists every favorite of the set in use (the incognito one while incognito); without Pro the entries past the fourth are locked and open the paywall. In Settings the *More favorites* disclosure became a button to a page with the same editing (reorder, edit, remove), and the incognito favorites section has the same page, which is loaded on open and forgotten on close or when the app goes to the background like the incognito recipes page. The Tabs page now follows the incognito set while incognito. No new strings. Replaces the previous Tabs-page section from #207.

**Verified:** `tsc`, ESLint, Prettier, Vitest (459, the sheet-parent test now covers both pages). **Not verified:** layout, and the incognito unlock/forget flow, on a device or simulator.

**PR:** n/a

### fix(siteview): short-video feeds play on their own

**Area:** `fix(siteview)`

**Problem:** In Shorts and Reels some videos sat on a still frame until tapped, and some never played. On iOS the site views required a tap for any playback with sound, so a Short or Reel that starts unmuted was refused. Nothing retried the refused play, and a video the app paused when the page was hidden could resume out of view.

**Change:** iOS site views no longer require a tap for playback. A new page script (`src-tauri/src/feed_player.js`, run on every platform after the accessibility script) finds the video that fills the screen in `/shorts`, `/reel(s)` and TikTok feeds once scrolling settles, plays it (muted if the engine still refuses sound), stops videos that scrolled out of view, retries on `canplay` and when the page returns, and leaves a video the reader paused alone until it leaves the screen. The background pause/resume scripts (Android, macOS) set a hold flag so the feed player does not fight them, resume only elements still on the page, and wake the player on resume. Epilepsy protection (calm mode) still stops autoplay and switches the feed player off.

**Not verified:** on a device. The player was run against a stub DOM only; autoplay on iOS, Android and the live sites still needs a manual check.

### feat(release): versioned release title and notes generated from commits

**Area:** `feat(release)`

**Change:** `yarn ota app` creates the `v<version>` release titled `OpenMedia <version>: <newest feature>`, with notes grouped into New / Fixed / Other with PR links and a compare link (`scripts/lib/release-notes.mjs`); the updater's `latest.json` uses the same notes. The rolling `ota` release is retitled and re-noted with the version and changes on every web publish. The app and manifest jobs fetch full git history so the notes can read tags and commits.

**Verified:** `vitest` on `scripts/lib`. **Not verified:** a real `yarn ota app` run.

**PR:** n/a

### fix(sessions): a subdomain favorite no longer opens the main site's session

**Area:** `fix(sessions)`

**Problem:** With YouTube as a quick action and open, tapping YouTube Music switched to the YouTube session, because both share the registrable domain `youtube.com`.

**Change:** A favorite now reuses a live session only when it was opened on, or shows, the same host, ignoring a leading `www.`, `m.` or `mobile.`. Other subdomains such as `music.` get their own session.

**Verified:** Vitest (new case in `sessions.test.ts`), `tsc`. **Not verified:** on a device.

**PR:** n/a

### feat(store): panoramic App Store and Google Play artwork

**Area:** `feat(store)`

**Problem:** The listing images were eight separate cards (a flat colour per slide, a boxed phone), so the gallery looked like a stack of unrelated posters.

**Change:** `scripts/render-store-assets.mjs` now draws each set (iPhone 6.1/6.3/6.9, iPad 13, Android phone and tablet, Mac) as one panorama and slices it into the 8 images: a continuous backdrop, a ribbon and ripples that cross every seam, a particle field that thins from left to right, glass-rimmed devices, a pill eyebrow, and one fan-menu zoom card that reaches from slide 2 into slide 3. Android sets are frameless, as Google advises. The Google Play feature graphic uses the same scene with frameless screenshot cards instead of phones. The Mac sizes other than 2880 × 1800 are downscales of it. Sizes, file names and copy are unchanged. `--panorama` writes the full strip for review.

**Verified:** every output has the store size and no alpha channel; checked by eye on each strip. **Not verified:** how the first three slides look in App Store Connect's preview or on a device.

**PR:** n/a

### feat(history): clear all and delete single entries on the History page

**Area:** `feat(history)`

**Change:** The History page has a Clear button (with a Cancel / Clear confirmation) and a remove button on each row. Single removal is a new `remove_history` command (`Library::remove_history`) that returns the remaining history and prunes unused icons. No new strings: it reuses `common.clear`, `common.cancel` and `common.remove`.

**Verified:** `tsc`, ESLint, Prettier, `cargo test --lib library` (65/65, new test for removing one entry). **Not verified:** the layout on a device or simulator.

**PR:** n/a

### fix(fab): the arrow on the collapsed button's tab is visible on light pages

**Area:** `fix(fab)`

**Problem:** The tab left at the screen edge when the floating button is hidden is clear glass with a white arrow, so on a white page (Google) the arrow could not be seen.

**Change:** `.fab-peek` has a dark tint behind the glass rim, so the white arrow reads on any page.

**Verified:** Prettier. **Not verified:** on a device or simulator.

**PR:** n/a

### fix(incognito): no second biometric check while incognito is on

**Area:** `fix(incognito)`

**Change:** Entering incognito already passes Face ID, Touch ID or the passcode, so while it is on the incognito recipes row, the incognito favorites section and *Add to incognito* in the recipe library open without another check, and their fingerprint icon is hidden. Outside incognito they still ask. `unlockIncognito` returns true when incognito is active (after the Pro check).

**Verified:** `yarn ts:check`, Vitest `src/app` (48). **Not verified:** on a device or simulator.

**PR:** n/a

### feat(onboarding): search and filters in the quick-access step

**Area:** `feat(onboarding)`

**Change:** The guide's "What do you need in quick access?" step now has the library's search box and Filters dialog (Discover, Type, Category, with live counts), so a list of 100+ official recipes can be narrowed. `onboarding_options` also returns `popularRank` and `isNew`. The library's filter logic is generic over any item with name, summary and tags, and `FilterDialog` takes an optional list of sections.

**Verified:** TypeScript, ESLint, library and onboarding unit tests, Rust recipe tests. **Not verified:** the step on a device or simulator.

**PR:** n/a

### feat(library): add Popular and New discovery shelves

**Area:** `feat(library)`

**Change:** The recipe library now surfaces *Popular* and *New* shelves for unadded recipes, with *See all* actions, a Discover filter section with live counts, popularity-ranked results, and a *New* badge. The editorial lists are bundled in `recipes/discover.json`; they are maintainer selections, not usage data. No telemetry or trending claims.

**Verified:** Library, i18n and shared-icon tests, TypeScript, ESLint, Rust recipe tests (114). **Not verified:** visual behavior on device or simulator.

**PR:** n/a

### feat(library): filter popup, status filter, faster list and 307 bundled icons

**Area:** `feat(library)`

**Change:** The recipe library's *Filters* button now sits beside the search box (it was the last chip in a scrolling row, off screen on a phone) and opens a popup with sections for source, platform, type, **status** (not added, added, update available) and category, each chip with a live count. The chips that are on show under the search as removable chips with the result count. The list is built for 300+ recipes: it is indexed once (tags, status, search text), the counts are one pass per kind instead of one filter pass per chip, the search is deferred while typing, rows are memoized, drawn thirty at a time as you scroll and skip layout when off screen, and tile images load lazily. Bundled site icons are now emitted as files instead of inlined, which takes 313 KB of base64 out of the entry chunk (1.65 MB to 1.34 MB). `yarn icons:fetch` reads each site's own files in parallel (homepage links, the bare and `www.` forms, the web app manifest, the Windows tile, `/favicon.*`), lets `google.com` and `duckduckgo.com` use their own files, remembers sites that offer nothing for 30 days, and **no longer fails the build when a site has no icon** (`--strict` restores that). It was exiting 1 with 46 misses, which broke `yarn build:web`. `--site <slug> --file <path> --source <url>` adds an icon a browser took from a page that turns scripts away. 307 of 319 recipes now ship an icon (273 before). The 60 recipe files from #180 are formatted so `yarn format:check` passes for them.

**Verified:** Library, i18n and icon unit tests (new tests for status, facet counts and the index), TypeScript, ESLint, `vite build`. **Not verified:** the popup and list on a device or simulator (no Tauri IPC in a browser preview). 12 sites still have no icon (`7plus`, `british-pathe`, `crackle`, `crunchyroll`, `epic-games`, `fandango-at-home`, `hulu`, `liveatc`, `pocket-casts`, `shudder`, `temu`, `xumo-play`): they block scripts and browsers from here, or redirect to another brand; they show the monogram or the icon the site serves when opened. The new locale labels are English in every language. `blocklists/brave-resources.json` also fails `format:check` and is not touched here.

**PR:** n/a

### feat(tabs): a New tab button on the Tabs page

**Area:** `feat(tabs)`

**Change:** The Tabs page has a New tab button above the open sites. It shows an empty page and opens the command bar on it; the open sites stay alive and listed. Opening an address, a search, a favorite, a history entry or an open site replaces the empty page. While it shows, the app treats the screen as having no page (Back, usage tracking and the assistant ignore the hidden site). One new string, `tabs.newTab`, in all 29 locales; the 28 non-English versions are mine and need a native-speaker review. Google was already the default search engine (Rust `SearchEngine::default` and `DEFAULT_SEARCH_ENGINE`); a library that saved another engine keeps it.

**Verified:** `tsc`, ESLint, Prettier, new store tests for the New tab flow. **Not verified:** the layout and the empty page covering a live site on a device or simulator.

### feat(recipes): 300 official recipes and category filters in the library

**Area:** `feat(recipes)`

**Change:** `recipes/official/` gains 300 recipes: a curated set of 150 popular general sites and 150 media, streaming, radio, podcast and video-archive sites inspired by FMHY (free services; piracy-focused sites left out), including `market.official.youtube-music`. Each hides cookie-consent dialogs, Google ad slots and app-install banners, one switch per group; YouTube Music hides its `ytmusic-*` promos and Premium upsell. Most fixtures are synthetic and prove only selector behavior on hand-written DOM. A subset now has dated live-check notes; some fixtures are sanitized site excerpts, while others minimally reproduce a live-observed selector and are not page captures. `recipes/categories.json` gives each bundled recipe one to three subject categories, shown as tags, and the library's new *Filters* dialog filters by source, platform, type and category with live counts. Site icons were bundled when the site exposed a fetchable image; the rest use the existing on-demand favicon path.

**Verified:** Rust recipe tests; TypeScript, lint, library, i18n and icon tests (existing PR evidence). A logged-out desktop Chromium sweep attempted 201 generic-recipe homepages: 44 rendered empty, region/error or anti-bot states; generic selectors matched on 29, but many hits were hidden helper elements. Only a small subset has manually confirmed visible matches and selector-specific fixture coverage. **Not verified:** complete live selector coverage, signed-in or mobile behavior, or the dialog on a device; 46 sites exposed no fetchable image icon; new locale labels use English text.
### feat(recipes): choice options and richer official recipes

**Area:** `feat(recipes)`

**Change:** A recipe option can now be a list of 2 to 4 states instead of an on/off switch (`choices` on the option, `choice` on its rules; the first choice leaves the page alone), so a thing can be shown, blurred, dimmed or hidden. Settings shows a row of states for such an option, the recipe review lists them, saved boolean choices keep loading, and a saved value an option no longer accepts falls back to its default. The assistant can set a choice option through `existingOption` with `choice`. The Worker validator accepts the same fields. The 18 official recipes were researched again (logged-out headless Chrome plus community filter lists) and gained many options, most of them blur/dim/hide choices for pictures, avatars, counters and suggestions; thin recipes (Discord, Messenger, Kuaishou, WhatsApp, Threads, Telegram) grew the most. Schema stays 1. Format: `docs/wiki/recipe-format.md#choice-options-more-than-on-or-off`.

**Verified:** Rust recipe, sites, library, AI and fixture tests; TypeScript check, ESLint and Vitest; Worker `tsc` and Vitest. **Not verified:** on a device, and logged-in selectors (marked `SOURCE`/`INFERRED` in `docs/wiki/site-playbooks.md`).

**PR:** n/a

### fix(back): Back survives a restart

**Area:** `fix(back)`

**Change:** After a restart the page had no history of its own, so the back button was greyed out. The shell now tracks the pages behind the current one (up to 20) and saves them with the last URL as `lastBack` in `library.json` (older files load empty; cleared with history; not saved while incognito). Once a page has no history of its own, Back opens the previous saved page in a new session. Forward history from before the restart is not kept.

**Verified:** `tsc`, ESLint, Prettier, `vitest` (434/434, new `trail.test.ts`), `cargo test library` (61/61). **Not verified:** the restart behaviour on a device or emulator.

### feat(accessibility): epilepsy protection and dyslexia aids

**Area:** `feat(accessibility)`

**Change:** Settings has an Accessibility section. Epilepsy protection stops animations and transitions, pauses video that starts without a tap, and freezes animated GIFs, in the app and on every page. The dyslexia aids are a reading font (OpenDyslexic or Atkinson Hyperlegible, bundled, SIL OFL), wider text spacing (WCAG 1.4.12 values) and a page tint. The choices are saved as `accessibility` in `library.json` and reach pages as a script appended to the recipe script; the floating back button and bottom margin moved into the same section. New `docs/wiki/accessibility.md`.

**Verified:** Rust unit tests for the script config and persistence, the i18n catalog test, TypeScript check, ESLint, and a stub-DOM run of the page script (autoplay guard, GIF still, teardown). **Not verified:** on a device or a real page; it cannot detect flashing inside a video the reader starts.

**PR:** n/a

### feat(share): remember the GitHub sign-in and show the account

**Area:** `feat(share)`

**Change:** After the first GitHub sign-in the Worker hands the app a random remember token (stored hashed, 90 days). The app keeps it with the login in the OS secure store, so the next share opens no browser. The share screen shows "Signed in to GitHub as @login" with a *Sign out* link that forgets the account here and at the Worker. Needs Worker migration `0008_remembered_sign_in.sql`.

**Verified:** Rust share tests, TypeScript check, ESLint, i18n catalog test. **Not verified:** on-device flow against a deployed Worker.

**PR:** n/a

### fix(recipes): clarify YouTube video ad limits

**Area:** `fix(recipes)`

**Change:** The YouTube ad-slot option now explains that it hides separate companion/promoted placements, not ads playing inside videos.

**Verified:** `cargo test --manifest-path src-tauri/Cargo.toml recipes::tests::` (29 passed); YouTube recipe JSON parses.

**PR:** n/a
### feat(ui): clarify recipe sharing and Pro value

**Area:** `feat(ui)`

**Change:** Share form guidance is grouped into a quiet, readable panel. The paywall now describes AI assistant, incognito, usage limits and expanded favorites before listing plans.

**Verified:** TypeScript check, changed-file ESLint and Prettier. **Not verified:** visual review inside Tauri; the browser preview cannot supply Tauri IPC.

**PR:** n/a

### fix(tabs): avoid showing the boot page twice

**Area:** `fix(tabs)`

**Cause:** React Strict Mode can run the startup effect twice. Both state requests return the same native boot-session ID, but startup appended it twice, so Tabs showed duplicate entries and could label both as showing.

**Change:** Startup now adopts a boot session only if that ID is not already in the live session list.

**Verified:** Concurrent startup regression test.

**PR:** n/a

### feat(ui): redesign usage and tighten app screens

**Area:** `feat(ui)`

**Change:** Usage now leads with a readable total and site-share bar, groups the ranked site list, and gives limit states semantic colors. Shared screen spacing, settings section labels, library filters, recipes guidance, and Pro plan cards receive visual polish.

**Verified:** `yarn ts:check`, focused lint/format checks, and browser review at phone width in dark and light themes. **Not verified:** native device rendering.

**PR:** n/a

## 2026-12-26

### chore(release): version 1.0.19

**Area:** `chore(release)`

**Change:** The app version is `1.0.19` (build 1054) in `package.json` and `src-tauri/tauri.conf.json`.

## 2026-12-22

### chore(release): version 1.0.18

**Area:** `chore(release)`

**Change:** The app version is `1.0.18` (build 1053) in `package.json` and `src-tauri/tauri.conf.json`.

## 2026-12-21

### chore(release): version 1.0.17

**Area:** `chore(release)`

**Change:** The app version is `1.0.17` (build 1049) in `package.json` and `src-tauri/tauri.conf.json`.

### chore(release): version 1.0.16

**Area:** `chore(release)`

**Change:** The app version is `1.0.16` (build 1048) in `package.json` and `src-tauri/tauri.conf.json`.

## 2026-12-20

### chore(release): version 1.0.15

**Area:** `chore(release)`

**Change:** The app version is `1.0.15` (build 1047) in `package.json` and `src-tauri/tauri.conf.json`.

## 2026-12-08

### chore(release): version 1.0.14

**Area:** `chore(release)`

**Change:** The app version is `1.0.14` (build 1046) in `package.json` and `src-tauri/tauri.conf.json`.

## 2026-12-04

### chore(release): version 1.0.13

**Area:** `chore(release)`

**Change:** The app version is `1.0.13` (build 1043) in `package.json` and `src-tauri/tauri.conf.json`.

## 2026-12-02

### chore(release): version 1.0.12

**Area:** `chore(release)`

**Change:** The app version is `1.0.12` (build 1042) in `package.json` and `src-tauri/tauri.conf.json`. Windows: no gray circle when the floating button is tapped again at once, a clean hold animation, and a plainer branded installer (#428, #431, #432). Security: `cross-spawn` and `cookie` updated (#430).

### chore(release): version 1.0.11

**Area:** `chore(release)`

**Change:** The app version is `1.0.11` (build 1041) in `package.json` and `src-tauri/tauri.conf.json`. Windows: the floating button no longer vanishes or leaves a white square while dragged, no gray circle shows as the fan or command bar opens or closes, and the hold animation has no stray ring, dash, hard shadow or dark focus ring. Linux: the button is drawn (#417, #418, #421, #422, #425-#428).

### chore(release): version 1.0.10

**Area:** `chore(release)`

**Change:** The app version is `1.0.10` (build 1040) in `package.json` and `src-tauri/tauri.conf.json`. Windows and Linux: the floating button no longer vanishes or leaves a white square while it is held or dragged on Windows, and it is drawn on Linux (#417, #418).

### chore(release): version 1.0.9

**Area:** `chore(release)`

**Change:** The app version is `1.0.9` (build 1032) in `package.json` and `src-tauri/tauri.conf.json`.

## 2026-11-30

### chore(release): version 1.0.7

**Area:** `chore(release)`

**Change:** The app version is `1.0.7` (build 1028) in `package.json` and `src-tauri/tauri.conf.json`.

## 2026-11-24

### chore(release): version 1.0.6

**Area:** `chore(release)`

**Change:** The app version is `1.0.6` (build 1027) in `package.json` and `src-tauri/tauri.conf.json`.

## 2026-11-20

### chore(release): version 1.0.5

**Area:** `chore(release)`

**Change:** The app version is `1.0.5` (build 1026) in `package.json` and `src-tauri/tauri.conf.json`.

## 2026-11-15

### chore(release): version 1.0.4

**Area:** `chore(release)`

**Change:** The app version is `1.0.4` (build 1009) in `package.json` and `src-tauri/tauri.conf.json`.

## 2026-11-14

### feat(siteview): video controls for Shorts, Reels and other feeds

**Area:** `feat(siteview)`

**Change:** Settings > Video controls adds a seek bar with the time left, a speed button, the last speed and sound remembered, no looping, and moving on when a video ends (scrolls; never clicks the site's own buttons). All are off until chosen. They run on the feeds the feed player knows, and the assistant can add another site's feed with one script rule naming its paths (`Symbol.for('openmedia.feedPaths')`); the prompt version is 4. The idea comes from browser extensions such as Better YouTube Shorts and Instagram Reels Controls; no code was copied from them.

**Verified:** Rust tests (`video_controls`, `library`, `ai::prompt`), Vitest (`videoControls.test.ts`, the i18n catalog), and on the iOS simulator on YouTube Shorts: the seek bar, the time left, the speed button, tap-to-seek, and looping off. **Not verified:** on a device; Instagram and Facebook feeds; moving on at the end does nothing on m.youtube.com Shorts, which swipes with touch handlers instead of scrolling (a scroll cannot move it, and the app never clicks or fakes touches); the translations are machine drafts.

**PR:** n/a

### fix(siteview): a Short opened from the home feed no longer waits for a tap

**Area:** `fix(siteview)`

**Problem:** On the iOS simulator a Short opened from the YouTube home feed stayed on a black or still frame until tapped. YouTube parks a video that is not playing about three screens above the top (`getBoundingClientRect().top` of -2682 on a 894 px screen), so the feed player saw no video in view and never called `play()`.

**Change:** The feed player measures a video that is off screen by its own wrapper when that wrapper is no taller than 1.5 screens (a taller one is a list, and is ignored). Opening a Short from the home feed now starts playing by itself on the simulator.

**Verified:** Vitest (`feedPlayer.test.ts`), and on the iOS simulator by opening a Short from the home feed (before: frozen, after: moving). **Not verified:** on a device, Instagram and Facebook.

**PR:** n/a

### fix(siteview): Shorts and Reels no longer stall on a still frame

**Area:** `fix(siteview)`

**Problem:** After the first feed player, Shorts still needed a tap and many Reels never played. The player took a site's own pause during a swipe for the reader's and then never retried; a feed that reuses one `<video>` spent its 8 attempts in a few swipes and kept the stale state; wide clips covered under half the viewport and were skipped; and Instagram `/<user>/reel/` pages and Facebook `/watch` were not feeds to it. On iOS the media suspend count could drift (blocking a page already suspended left it silent after unblock), and the page never learned of a suspend or resume.

**Change:** A pause counts as the reader's only after a tap, click or key, never a swipe. A new source resets the attempts and the pause. After 8 attempts one more is tried every 5 s, a video that plays without moving is kicked, and a wide clip on screen counts as in view. On a refusal iOS plays the video natively through `evaluateJavaScript`, which carries a gesture (new native-only `openmediaPlay` handler); other platforms mute. `FEED_PATH` also covers `/<user>/reel(s)`, Instagram `/p/` and `/tv/`, and Facebook `/watch`. iOS suspends and resumes media through one idempotent helper that also sets `__openmediaHold` and fires `openmedia-resume`.

**Verified:** Vitest (`feedPlayer.test.ts`, against a fake DOM), `swiftc -parse`. **Not verified:** on a device. Whether the iOS native play fallback unlocks sound, and how Instagram and Facebook behave on an iPhone, need a TestFlight check.

**PR:** n/a

### chore(release): version 1.0.3

**Area:** `chore(release)`

**Change:** The app version is `1.0.3` (build 1005) in `package.json` and `src-tauri/tauri.conf.json`.

## 2026-11-13

### fix(ui): teach the floating button hide gesture

**Area:** `fix(ui)`

**Change:** First-run onboarding now explains how to tuck the floating button away at an edge and restore it from the tab.

**PR:** n/a

### fix(adblock): add Brave filter-list scriptlets to native site views

**Area:** `fix(adblock)`

**Problem:** Native request and CSS filters cannot run filter-list scriptlets, so some ad-blocking rules had no effect in the embedded site views.

**Change:** Bundle Brave filter resources and rules, plus Brave's iOS-specific list. A cached Brave engine now matches scriptlets to the session's starting URL; iOS and Android inject them at document start when supported, guarded to the main frame and starting origin. The existing global switch controls registration. Brave's narrow YouTube fallback rules are included on iOS; video ads are not guaranteed to be blocked.

**Verified:** Rust adblock tests (11 passed), Android `BlockingRulesTest`, updater syntax/data validation, and an iOS Simulator debug build. **Not verified:** real-site or physical-device ad removal.

**PR:** #177

### fix(ui): remove repeated usage editor hints

**Area:** `fix(ui)`

**Change:** Unconfigured section editors no longer repeat their usage total or slider save hint when the parent row already shows the section's time.

**PR:** n/a

### fix(siteview): a sign-in redirect the page makes from script stays in the app

**Area:** `fix(siteview)`

**Cause:** a sign-in button that runs script after the tap (fetch, then `location = provider URL`) is an automatic cross-domain navigation, not a link click or `window.open`. On iOS and Android it was cancelled and sent to `SFSafariViewController` / a Custom Tab, which share no cookies with the profile, so the login finished there and the page stayed signed out.

**Change:** that navigation now opens in an in-app window in the session's own data store (`openRedirectWindow` on both). When the provider sends the user back to the session's domain, the page's own view loads that address and the window closes; a return that arrives as a form post (Apple) finishes in the window and the page's view then loads where it ended up. The window stays over the page until the page has loaded the returned address, so there is no blank page in between, and a navigation the app cancelled itself (`NSURLErrorCancelled`, -999) is no longer shown as an error. Back closes the window. The system browser is only the fallback if the window cannot be built.

**Verified:** iOS simulator (iPhone 17 Pro Max, iOS 26.5): a local fixture whose button redirects to another host from script opened no system browser, the provider and the callback both loaded, and the session's view ended on the callback with Back enabled; YouTube's Sign in showed Google's page inside the app. The Android plugin compiles. **Not verified:** Android at runtime, the form-post return, a completed login with a real provider. macOS never pinned the domain, so its redirects already stayed in the view.

**PR:** n/a

### feat(recipes): import and export of recipes as text are removed

**Area:** `feat(recipes)`

**Change:** Recipes no longer move as pasted text. The *Import and export* page, the three commands behind it and the Pro gate on export are gone; the recipe library and *Share a recipe* are the only ways recipes reach the app.

### feat(share): sharing a recipe has its own page, and the Recipes guide links sit in the description

**Area:** `feat(share)`

**Change:** *Share a recipe* is a separate row and page in Settings instead of a section under Import and export, which is now only import and export. The row appears only when the build has a share address. The "Create a recipe" and "Customize a site" guide links are inline at the end of the Recipes description.

### fix(shell): the site no longer flashes when a page opens from Settings on a cold launch

**Area:** `fix(shell)`

**Cause:** Settings, the page it opens (Recipes, Library, Share, incognito recipes) and Stats shared one `Suspense` boundary. The Library, Share and incognito pages were never preloaded, so the first open on a launch suspended the whole boundary: React hid the mounted Settings too, and the transparent shell showed the site until the chunk arrived.

**Change:** each lazy screen has its own boundary, so a loading page leaves Settings in place, and every lazy screen is preloaded once the first site has painted.

**Verified:** `yarn ts:check`, ESLint, Prettier. **Not verified:** on a device or simulator (the flash needs a cold launch with the chunk not yet cached).

### feat(fab): push the floating button off the edge to hide it

**Area:** `feat(fab)`

**Change:** Dragging the floating button into a screen edge (finger within 14 px of it) and lifting hides it: it slides off and a small arrow tab stays on the edge at the same height. Tapping the tab brings the button back. The button dims while the finger is in the hide zone. The hidden state is saved in `om.fab` (older saves load as visible), and the floating back button stops avoiding the hidden button's spot. New string `fab.show` is machine-drafted in non-English locales.

**Verified:** `ts:check`, ESLint, Prettier, Vitest (new: `pushedOffEdge`, `peekCenterY`, `loadPosition`). **Not verified:** the drag, slide animation and tab on a device or simulator; the floating back button cannot be hidden this way (it can be switched off in Settings).

### feat(library): "Add to incognito" on a recipe in the library

**Area:** `feat(library)`

**Change:** A recipe's page in the recipe library has an *Add to incognito* button. It asks for Face ID, Touch ID or the passcode (a crown and the paywall without Pro), then stars the recipe's site in the incognito favorites and, if the recipe was not added yet, installs it with its normal switches off so the incognito recipes start from its defaults. Cancelling the check changes nothing. Incognito does not have to be on.

**Verified:** `yarn ts:check`, ESLint, Prettier, 428 frontend tests. **Not verified:** the Face ID prompt and the flow on a device or simulator.

### fix(incognito): the first incognito session starts with Google and no recipe sites

**Area:** `fix(incognito)`

**Change:** Until the incognito favorites are first saved, the set is the default one: Google only, like a fresh normal set. Before, the quick-access menu was empty. An incognito set the user has emptied stays empty (`incognitoFavorites` in `library.json` is now `null` until first read or saved).

**Verified:** Rust library tests. **Not verified:** on a device.

### feat(recipes): the marketplace is gone; recipes ship in the app and are shared through GitHub

**Area:** `feat(recipes)`, `feat(ai)`, `feat(share)`

**Change:** The recipe marketplace (signed Cloudflare catalog, ratings, comments, reports, install counts, install review) is removed. Every recipe the project ships is inside the app: the official ones in `recipes/official/` and community ones in the new `recipes/community/`. *Add* in the recipe library copies one into the user's recipes (no network); earlier installs keep their `market.` ids. To share a recipe, a person continues with GitHub in the browser and the Worker opens a pull request for the OpenMedia team; the app tells them "Your recipe will be available in the next update after review and approval." Sharing needs no Pro and sends no purchase identifier. The `script` rule is new: scripts in bundled or imported recipes must pass the default-deny policy in `docs/wiki/script-policy.md` (Rust, Worker and CI); the assistant may write any script for the user's own recipe, shown with its code and the powers it uses, and it never runs before the user accepts. `meta.summary` is new.

**Not verified:** on a device or simulator; the GitHub login and pull request against real GitHub; the scanner on iOS and Android targets.

## 2026-11-12

### feat(onboarding): a new library starts with Google only, and Google is the default search engine

**Area:** `feat(onboarding)`

**Change:** A person who picks nothing in the guide no longer gets Instagram, Facebook, Twitter, Reddit and YouTube as favorites. A new library holds one favorite, Google, which is also the page the app opens first, and the default search engine is Google instead of DuckDuckGo. Libraries that already exist keep their favorites and their search engine (a saved library always records its engine). The version 2 upgrade still recognises the four original favorites.

### fix(media): the app no longer hangs on the splash on iOS

**Area:** `fix(media)`

**Cause:** the background-playback list was sent to the site views from the Tauri setup closure. On iOS the plugin answers on the main thread, which is the thread running that closure, so the call waited for itself and the shell never loaded.

**Change:** the list is sent from a background task instead.

**Verified:** the app starts on the iOS simulator again. Android was not affected.

### fix(app): the splash logo no longer jumps when it takes over from the launch screen

**Area:** `fix(app)`

**Change:** On iOS the splash's logo painted about 48 pt above the launch screen's logo and dropped back a moment later. The shell's web view lays out its first frame 96 px shorter than the screen (the safe areas are taken off) and grows to full height about 40 ms after, and the splash centred its logo in that short viewport. The splash is now sized and centred with the large viewport (`100lvh`, which is the screen's height from the first frame), so the logo stays where the launch screen put it.

**Verified:** on the iPhone 17 Pro Max simulator (iOS 26.5), a debug build logged the shell's viewport at the splash's first frame (`innerHeight` 860, then 956; `100lvh` 956 throughout), and a cold-launch video tracked the logo from the launch screen to the splash: before, it was drawn higher for the first frames and then moved; after, its position is the same on every frame. **Not verified:** a physical device, Android and a release build.
### feat(settings): the per-site bottom margin moves from the recipe card to the expanded favorite

**Area:** `feat(settings)`

**Change:** A site's own bottom margin is now set in Settings > Favorites, in the expanded favorite whose site has a recipe, and the Recipes card no longer shows it. Saved margins keep working: they are still stored per recipe id. The slider saves on release, not with Save. Incognito favorites and favorites with no recipe have no margin control. The shared margin stays in Accessibility. Only the English settings note was reworded; the other languages still say "a recipe".

**Issue:** #150
### feat(media): a site's audio and video pause when it is hidden or the app is left, unless the favorite keeps them playing

**Area:** `feat(media)`

**Problem:** Reels and other media kept playing after the user switched to another site or left the app, and nothing could stop it short of closing the page.

**Change:** A hidden page, or any page while the app is in the background, now has its media paused and resumed on return. A favorite's editor has a new switch, "Keep playing in the background" (off by default), for sites that should keep playing, such as music. It is one switch for audio and video: the platforms do not let the app tell them apart reliably. The list is saved in `library.json` (`backgroundMediaSites`, registrable domains) and passed to the site views through a Rust-only plugin method, `set_background_media`, so no page can reach it. Not offered for incognito favorites. iOS suspends playback natively; Android and macOS pause the main frame's `video` and `audio` elements with a script and resume only those.

**Verified:** `cargo test --workspace` (366 + 31 passed), the Android plugin compiles (`compileDebugKotlin`), the Swift plugin type-checks, `yarn ts:check`, `yarn lint`, `yarn test`. **Not verified:** any run on a device, simulator or emulator; media in iframes; Mac window close.

**Issue:** #151
### feat(tabs): a Tabs screen with open sites, quick access, history and per-site performance

**Area:** `feat(tabs)`

**Change:** The fan has a Tabs button directly above History (Usage and Incognito move up one place). It opens a page listing every open site, the quick-access favorites and the newest history. Open sites can be switched to without a reload, closed one by one, or closed all at once except the visible one; closing never removes a favorite or a history entry, and the last open site stays. Each open site shows time to first paint, last load time, foreground time today and time since last use. The measurements live in memory (`Session.paintMs`, `loadMs`) and today's time comes from `usage.json`; nothing new is stored or sent. Per-site memory use is not shown because the web views do not expose it.

**Issue:** #149
### fix(ios): a swipe down inside a video feed no longer pulls to refresh

**Area:** `fix(ios)`

**Problem:** In feeds that scroll inside a container (Reels, Shorts, TikTok) the page itself stays at its top, so swiping down to the previous video could start pull to refresh and reload the page mid-feed.

**Change:** The same document-start touch script as on Android reports whether each touch began inside a container scrolled away from its top; the refresh control is detached from the scroll view for that touch and restored for any other. Pull to refresh on the first item and on ordinary pages is unchanged.

**Not verified:** on a device or simulator. Autoplay policy, engine cost and session reloads in #152 are still to be reproduced and measured.

**Issue:** #152 (partial)

### fix(android): a swipe down inside a video feed no longer pulls to refresh

**Area:** `fix(android)`

**Problem:** In feeds that scroll inside a container (Reels, Shorts, TikTok) the page itself stays at its top, so swiping down to the previous video could start pull to refresh and reload the page mid-feed.

**Change:** A script injected at document start tells the app whether each touch began inside a container scrolled away from its top, and the refresh layer ignores the gesture then. Pull to refresh on the first item and on ordinary pages is unchanged.

**Not verified:** on a device or emulator. This addresses one suspect of #152 only: iOS autoplay policy (audio needs a tap), engine cost on a reel feed and session reloads are still to be reproduced and measured.

**Issue:** #152 (partial)
### fix(android): readable floating panels and status bar icons

**Area:** `fix(android)`

**Problem:** Two things were wrong on Android. The command bar, assistant dock, back button and error banner are translucent "glass", but Chromium's `backdrop-filter` cannot blur the native page view under the shell, so the page showed through them, sharp (the page's title ghosted across the command bar). And the status bar icons followed the device's theme, not the app's: with the app on Dark and the device on Light, the clock and battery were dark on the shell's dark strip.

**Change:** `<html data-platform="android">` makes `--glass` 98% opaque (`src/index.css`, `src/main.tsx`). The Android plugin sets the status bar icon colour from the resolved app theme in `setColorScheme` and again in `onConfigurationChanged` when the scheme is "system"; the theme check that three functions repeated is one `isDark()`. The wiki records the emulator drawing fault below.

**Verified:** debug build on the Android Emulator (API 37) with HWUI on Vulkan: command bar in Dark and Light, status bar icons with the app on Dark and on System while the device flips between day and night. `yarn ts:check`, ESLint, Prettier and the frontend tests pass. **Not verified:** a physical device. **Not fixed:** with the default OpenGL pipeline the Android Emulator draws stale rectangles over the fan (see Platform Support, "Android emulator drawing"); and about one cold start in six on the emulator ends with "get_state not allowed. Plugin not found" in the error banner, because the log shows the shell's first `event.listen` arriving with the URL `about:blank`; the code path is not touched here.

### feat(app): a splash screen that waits for the first site

**Area:** `feat(app)`

**Change:** The startup splash is rebuilt. The logo stays exactly where the native launch screen puts it (centred, 52% of the width, at most 240 px, so the handover from the launch screen changes nothing), with a soft halo behind it, the host of the site being opened and a hairline accent track that follows the launch: the web view booting, the shell up, the first site drawn. The splash no longer leaves when the first page merely starts loading: it stays until the site the app opened at launch has painted, because a page that commits early still shows an empty view until it draws. It lifts when there is no site to wait for, when the start page could not be opened, or after 12 s.

**Verified:** `yarn ts:check`, ESLint, Prettier, frontend tests, and the built first paint measured in a browser (logo centred at 52% of the width, status line and track in place, dark and light). **Not verified:** on-device iOS/Android cold start.

### fix(ui): one loading spinner

**Area:** `fix(ui)`

**Change:** The marketplace, the page-opening loader and the assistant's running step now share one `Spinner` (`src/shared/Spinner.tsx`), the page-opening ring. All three stop spinning under reduced motion; the marketplace one did not before.

**Verified:** `ts:check`, `lint` and `test` pass. Not checked on a device.

### fix(siteview): a sign-in window stays in the app, so the token reaches the page

**Area:** `fix(siteview)`

**Change:** A window a page opens with `window.open` (Google or Apple sign-in) now opens inside the app instead of the system browser. The window runs in the session's own profile, so the cookies the sign-in sets are the page's cookies, and it keeps the opener's link, so the token reaches the page that asked for it. On iOS it is a `WKWebView` built from the configuration WebKit hands over, which carries the opener's data store and `window.opener`; on Android it is a `WebView` in the same profile, and because Android's WebView gives a window no opener, the plugin gives it one that carries the message to the opening page over a write-only bridge. The window closes when the page closes it, when Back is pressed, when its session closes and when another session is shown. Automatic cross-domain navigation still opens in the system browser, unchanged.

**Why:** a sign-in that ran in the system browser shared no cookies with the app, so the page stayed logged out and the browser showed a blank page once the login finished. The in-app sign-in window had been built for iOS and was lost when the live-sessions merge landed on 2026-11-07.

**Verified:** the iOS app was built and run on the iPhone 17 Pro Max simulator (iOS 26.5) against a local fixture: the window opened inside the app (its request carried the app's user agent), it read the cookie the page had set (the profile's store is shared), its message reached the page through `window.opener`, and the window closed when the page closed it. The same check passes on macOS, where the popup window already existed, and on Android (a debug build on an emulator): the window opened inside the app, read the page's cookie, carried its message to the page over the bridge, and closed when the page closed it. The Android plugin's unit tests pass, including new ones for the message the window carries. **Not verified:** on a physical Android device, and a real Google or Apple sign-in.

**PR:** n/a

### chore(release): version 1.0.2

**Area:** `chore(release)`

**Change:** The app version is `1.0.2` (build 1004) in `package.json` and `src-tauri/tauri.conf.json`.

### fix(siteview): Android reports single-page-app route changes to the shell

**Area:** `fix(siteview)`

**Change:** The Android site view forwards `doUpdateVisitedHistory` to the shell's URL state, so a route change a site makes with `pushState` updates the address (hub bar, unread and limits follow the current page). The section-limit feature this PR first carried was dropped in favor of the per-part limits already on `main` (#143).

**Verified:** Not built or run on Android; whether a WebView reports every `pushState` is unverified.

### feat(usage): a daily limit for the parts of a site

**Area:** `feat(usage)`

**Change:** A site can now carry a daily limit for one of its parts — Reels inside Instagram, Shorts inside YouTube — next to the limit for the site itself. The Limits tab lists the parts of a site under its row with the time spent on each today and the same slider editor; the "Limits today" card counts site and part limits together, and the Activity tab's section breakdown links to a part's limit. A part that is over its limit stops the clock: its time is no longer counted and the app says so over the page, while the rest of the site keeps counting and stays open. Part limits live in `usage.json` next to the site limits, per host and per first path segment; `get_usage_limits`, `set_usage_limit` and `set_usage_section_limit` replace `get_usage_policies` and `set_usage_policy`.

**Verified:** `yarn ts:check`, ESLint, Prettier, 402 frontend tests, `cargo test --workspace` (364 tests) and clippy. **Not verified:** on a device.

### fix(hubs): a hub's quick-access favorite opens the hub

**Area:** `fix(hubs)`

**Change:** A favorite that stands for a hub (its homepage, the first page) now opens as a hub session, so the quick action for Messages Hub shows the whole bar (WhatsApp, Facebook, Instagram, LinkedIn) instead of a lone WhatsApp page. A single-site recipe with the same homepage still wins. The hub favorite's session is also kept from the idle sweep and badged and notified for unread messages like any other quick-access page.

**Verified:** `yarn ts:check`, ESLint and frontend tests. **Not verified:** on a device.

### fix(hubs): a hub page belongs to the hub it was opened from

**Area:** `fix(hubs)`

**Change:** A hub session now remembers its hub (`hubId`). The hub bar shows only on a hub session, and its pages and tabs come from that hub, not from matching the address against every installed hub. A single-site page (the Instagram favorite) no longer gets the Messages Hub bar or its navigation just because the hub has a tab on the same site, and two hubs sharing a site stay apart.

**Verified:** `yarn ts:check`, ESLint and 389 frontend tests. **Not verified:** on a device.

### fix(hubs): show the hub bar only on a hub page's own area

**Area:** `fix(hubs)`

**Change:** The Messages Hub bar appeared on every page of Instagram, Facebook, LinkedIn and WhatsApp, so a quick action such as Instagram opened the hub. A hub tab that points into one area of its site (`/direct/inbox/`) now claims only that area; the rest of the site is a plain page. Hub pages also open as sessions of their own, so the Instagram quick action is never answered with the hub's open inbox, and a hub tab never lands on the feed.

**Verified:** `hubs.test.ts`, TypeScript, ESLint. **Not verified:** on a device.

### fix(settings): list hub pages on the incognito recipes page

**Area:** `fix(settings)`

**Change:** A hub card (Messages Hub) on the Incognito recipes page now lists its pages like the normal Recipes page; before, it showed the "Hub" badge and an empty body. The Marketplace "Experimental" tag is unchanged.

**Verified:** `yarn ts:check`, `yarn lint`, Prettier. **Not verified:** on a device or simulator.

## 2026-11-11

### fix(settings): ask for the check on the incognito recipes row

**Area:** `fix(settings)`

**Change:** The "Incognito recipes" row in Settings now carries the biometric icon and asks for Face ID, Touch ID or the passcode itself, then opens the page, which lists the recipes as plain cards like the normal Recipes page. The page no longer holds a second collapsible gate inside it, and it closes itself when the app goes to the background.

**Verified:** `yarn ts:check`, ESLint, Prettier and 385 frontend tests. **Visual check:** on iPhone 17 Pro Max the page lists the recipes as plain cards, with the Pro check bypassed locally because a simulator build cannot unlock Pro. **Not verified:** the Face ID prompt on a device.

### fix(hubs): center hub tabs and route combined-page requests

**Area:** `fix(hubs)`

**Change:** Hub tabs center when they fit and stay horizontally scrollable when they do not. Chat routes combined-page requests through the existing hub builder.

**Verified:** 17 focused routing tests, `yarn ts:check`, and Prettier. **Visual check:** iPhone 17 Pro Max shows all four hub buttons centered.

### feat(settings): open incognito recipes on a dedicated page

**Area:** `feat(settings)`

**Change:** Incognito recipes now open on a biometric-gated page. Normal and incognito favorites offer "Custom favorite" plus "Add from recipes"; recipe stars update the matching favorite set.

**Verified:** 41 focused navigation and localization tests; TypeScript and changed-file formatting; browser-preview navigation and control labels. **Not verified:** native biometric unlock on a device.

### fix(settings): distinguish recipe guide links (#137)

**Area:** `fix(settings)`

**Change:** Give the recipe and site-customization guides distinct, localized labels.

**Verified:** i18n catalog tests (34) and TypeScript check.

### fix(siteview): keep clicked links in the embedded browser

**Area:** `fix(siteview)`

**Change:** User-activated HTTP(S) links in a site stay in its embedded view, including search results. Redirects follow that navigation, then the session adopts the destination domain; back/forward remains in the embedded history. Automatic cross-domain navigation still opens in the system browser. Links in the app shell continue to open in the system browser.

**Verified:** Android plugin unit tests and the iOS standalone domain-scope check. **Not verified:** a device; a full Android app build (blocked by an unrelated generated TypeScript icon import).

### fix(command-bar): route hub requests through Chat (#128)

**Area:** `fix(command-bar)`

**Change:** Keep “Experimental” on the Marketplace hub tag only, restore “Hub” elsewhere, and remove the separate Hub command mode. Chat routes hub, site-combination, and multi-site messaging-recipe requests through the existing validated hub builder.

**Verified:** 71 focused route, localization, and marketplace tests; TypeScript and changed-file Prettier checks. Browser DOM smoke confirmed the command bar exposes Auto, Link, Search, and Chat only.

### fix(marketplace): label hubs experimental

**Area:** `fix(marketplace)`

**Change:** The Marketplace hub tag and recipe badge now read “Experimental” in every supported language. Hub listings use tab labels instead of the generic “Quieter” fallback.

**Verified:** The official Messages Hub is live in signed catalog sequence 86 with the `hub` tag and tab-derived summary. Locale tests and the official-recipe validator passed.

### feat(recipes): official Messages Hub

**Area:** `feat(recipes)`

**Change:** new official hub `market.official.messages-hub` with one tab each for the WhatsApp, Facebook, Instagram and LinkedIn inboxes, matching only their message pages. No rules. The fixture-driven official-recipe tests skip rule-less hubs, and the homepage-ownership test resolves a page to its site's own recipe rather than to a hub that also covers it.

**Verified:** 358 Rust library tests; the Worker's official-mode `parseRecipe` accepts the file. **Not verified:** the four inbox addresses in a logged-in browser or on a device; Facebook may redirect its inbox on mobile web.

### feat(ai): build and publish multi-site hubs

**Area:** `feat(ai)`

**Change:** Users can ask the BYOK assistant to build a tabbed launcher from signed marketplace recipes, review each site, and accept or reject it. Accepted hubs launch independent site sessions and can be submitted through the existing marketplace flow; no inbox scraping, account merging or auto-publication. The recipe schema, Worker index tag, marketplace discovery UI and landing page recognize hubs.

**Verified:** Rust formatting, clippy and 349 library tests; frontend `ts:check`, formatting, ESLint (excluding the unrelated existing `scripts/render-store-assets.mjs` warning) and 381 tests across 39 files; marketplace hub-filter tests (21 passed); Worker hub tests (37 passed); landing marketplace tests (35 passed). **Not verified:** final shell UI on a device or live Worker deployment.

### fix(macos): site views refuse permission prompts and bound what they report

**Area:** `fix(macos)`

**Problem:** with no permission handler wry grants camera/microphone requests, and a page could report a multi-megabyte title or address to the shell every 400 ms.

**Change:** the site-view builder denies every permission request; titles are cut at 256 characters and addresses over 4 KiB are not reported.

**Verified:** `clippy -D warnings`, `fmt`. **Not verified:** on a Mac (a normal site still loads and downloads). **Not fixed:** downloads still need no user gesture, and page-opened popups are not tracked per session.
### fix(ai): a job stays on the page it was prepared on, and Cancel stops it

**Area:** `fix(ai)`

**Problem:** `LivePage` evaluated against whichever site view was active, so approving a request on site A and switching to site B previewed A's selectors on B and, when they matched nothing, read B's page and sent it to the provider; Cancel only removed the job, so a send in flight still touched the page and could make two more paid repair calls.

**Change:** `prepare` names the job inside the page (a random token in the page's symbol registry); before every preview and repair read, `send` checks the token and stops with "The page changed since this request was prepared". `send` also stops after the model answers when the job was cancelled. Not fixed: the recipe scope still comes from the snapshot's host (a hostile page can misreport it on Android/macOS).

**Verified:** `cargo test` (new tests: moved page, cancel during the model call), `clippy -D warnings`. **Not verified:** on a device.
### fix(android): ad blocking follows WebKit's rules, and BlockingRules has tests

**Area:** `fix(android)`

**Problem:** wildcard-host rules (`||facebook.com*/impression.php`) were filed under a host that never matched, so they never fired; `if-domain`/`unless-domain` were compared with the request host although WebKit reads them against the document being browsed (every `$domain=` rule behaved backwards); the two bundled lists were merged, so an EasyList exception could cancel an EasyPrivacy block; `BlockingRules` had no tests because it used `android.net.Uri`.

**Change:** a host-anchored rule is filed by host only when the host is fully captured, otherwise it is evaluated for every request; domain conditions use the top document's host (a main-frame load is its own document); each list keeps its own blocks and exceptions; URL parsing is plain string work. New `BlockingRulesTest` covers case, wildcard hosts, domain conditions and per-list exceptions.

**Verified:** `./gradlew :tauri-plugin-siteview:testDebugUnitTest` (all Android unit tests pass). **Not verified:** on a device.
### fix(shell): open the shell's own links in the system browser

**Area:** `fix(shell)`

**Problem:** "Read the guide" and the paywall's Privacy and Terms links opened the website in a new page session, using the app's site view, which is for the sites the user customizes.

**Change:** a Rust-only `open_external` command (https only, via `tauri-plugin-opener`, no capability granted to any webview) opens them in the system browser. No other shell link opens an outside address.

**Verified:** `tsc`, `cargo check`. **Not verified:** at runtime on a device.

### fix(release): unique temp files, keep an unreadable marketplace state, keep secrets off the command line, restrict OTA signing

**Area:** `fix(release)`

**Problem:** `write_atomically` used one temp name per destination, so concurrent writers could persist the wrong content; an unreadable `catalog-state.json` was silently replaced, losing edit tokens that cannot be issued again; `yarn ota keygen --github` printed the OTA private key and the updater password in the echoed command line; the OTA workflow exposed a `contents: write` token to `yarn install` and `yarn test`, and a manual run from any branch could sign and publish.

**Change:** each write gets its own exclusively created, fsynced temp file; an unparsable state file is renamed to `catalog-state.json.corrupt` before defaults are used; secrets go to `gh secret set` on stdin and the password by environment; `GH_TOKEN` is scoped to the steps that publish, and the signing jobs run only from `main` or a `v*` tag.

**Verified:** `cargo test`, `clippy -D warnings` (new tests: concurrent writers, corrupt state). **Not verified:** the workflow (Actions is currently blocked by billing), `yarn ota keygen`.
### fix(android): arm ad blocking on open, pin POST navigations, safer favicons and memory handling

**Area:** `fix(android)`

**Problem:** the Android plugin ignored the rule lists sent with `open`, so nothing was blocked until the user toggled the setting; `shouldOverrideUrlLoading` is not called for POST navigations, so a page could post a form to another domain inside the logged-in view; a small favicon could decode to gigabytes and kill the app; every backgrounding (`TRIM_MEMORY_UI_HIDDEN`) closed all hidden sessions; blocking rules matched case-sensitively while WebKit's `url-filter` does not; `sessions` was read from the WebView request thread while the UI thread changed it; the biometric prompt threw on Android 9/10.

**Change:** `open` loads the rule lists (once per list set); `shouldInterceptRequest` refuses out-of-scope main-frame POSTs after the first load settles; favicon size is read before decoding and `fetch` catches `Throwable`; only real pressure levels report a memory warning; rules compile `CASE_INSENSITIVE`; `sessions` is a synchronized map; the pre-Android-11 prompt gets a negative button.

**Verified:** `./gradlew :tauri-plugin-siteview:compileDebugKotlin` builds. **Not verified:** on a device or emulator; unit tests could not resolve `org.json` offline. **Not fixed here:** wildcard-host rules in the host index, `if-domain` semantics, per-list exceptions, `WebChromeClient` gaps (upload, dialogs, `window.open`), bridge size cap.
### fix(ai): keep keys, previews and incognito state where they belong

**Area:** `fix(ai)`

**Problem:** `ai_save_provider` could repoint a provider at a new host while keeping its stored key, so any script in the shell could send the key elsewhere; `ai_send` used the currently active provider rather than the one the preview named; unsent drafts in `contenteditable` boxes were included in snapshots; the open assistant turn survived leaving incognito; the command-bar star wrote to the normal favorites while incognito; the shell webview was allowed to emit events, so it could forge `billing:snapshot` and become Pro.

**Change:** changing a provider's base URL or kind deletes its key; `ai_send` resolves the provider from the prepared job and refuses if it changed; `snapshot.js` skips editable content; mode switches cancel the assistant; the star uses the active favorites set; the main capability lists the `core:*` defaults it needs and only `core:event:allow-listen`/`allow-unlisten`.

**Verified:** `cargo test`, `clippy -D warnings`, `ts:check`, Vitest (new incognito/assistant test). **Not verified:** on a device; the snapshot change has no DOM test. **Not fixed here:** pinning an in-flight AI job to the session it started in (A1-01), deriving the recipe scope from native navigation (A1-03), cancelling an in-flight `ai_send` (A1-06).
### fix(recipes): bound match patterns, refuse suffix-wide and page-wide recipes, stop writing nulls

**Area:** `fix(recipes)`

**Problem:** a path glob with many `*` becomes a backtracking `.*` regex in the injected page script (7 stars froze a page for 8 s); the device accepted `https://*.com/*` and selectors such as `body:not(.x)` that hide the whole page; the app serialized unset `meta` fields as `null`, which the marketplace Worker refused, so uploads always failed.

**Change:** `Matcher::parse` allows at most 4 `*` in a path and lower-cases the host; a pattern that is a public suffix, or a wildcard over one or over a bare TLD, is refused. `targets_page_root` (shared with the AI patch validator) recognises `html > body`, `body:not()`, `:is(body)`, `html *` and similar; hide rules on the page root, and css rules that hide it, are refused. The `:has(` cap ignores case. `Recipe.meta` and its fields are skipped when unset. ESLint ignores nested `.worktrees`, and the unused `shadow` in `render-store-assets.mjs` is gone.

**Verified:** `cargo test` (321 pass, new tests for each rule), `clippy -D warnings`. **Not verified:** on a device.
### fix(shell): the start page loads under the saved theme

**Area:** `fix(shell)`

**Problem:** in dark mode, Instagram's login page sometimes showed a white bar behind its footer text. The page opened at launch (`boot.rs`) before the shell had told the native view the theme, so it first read `prefers-color-scheme` from the system and was flipped to the saved theme mid-load, leaving parts of the page in the old scheme.

**Change:** `open_session` now sets the saved theme on the site view (`set_color_scheme`) before every `open`, so no page loads under a scheme it will later lose. `Library::theme` reads it.

**Verified:** not built or run: the disk was full (`No space left on device` building the Swift plugins), and the cause is inferred from the startup order, not reproduced. `cargo fmt --check` is clean.

### perf(android): read exception rules only after a block matched

**Area:** `perf(android)`

**Change:** `BlockingRules` keeps blocking rules and exceptions in separate buckets. A request is checked against the blocking rules first, stopping at the first match, and against the exceptions only when one matched. The verdict is the same as before (blocked and not excepted); unblocked requests no longer touch the exceptions and blocked ones stop scanning early.

**Verified:** `./gradlew :tauri-plugin-siteview:compileDebugKotlin` builds. **Not verified:** the speed gain (not timed), blocking on a device or emulator; `BlockingRules` has no unit test because it uses `android.net.Uri`.

### feat(settings): favorites star and recipe button, Accessibility group, guide links; fix(back): the edge swipe follows the finger

**Problem:** removing a favorite meant going to Recipes; an expanded favorite had no way to its recipe; the back button and bottom margin sat among the browsing options; the edge-swipe back closed a page instantly; the website's guides were not reachable from the app.

**Change:** every favorite row in Settings has the filled star Recipes uses, and a tap removes it. An expanded favorite whose site has a recipe shows "Open recipe", which opens Recipes with that card expanded (`openRecipe`, `recipeFocus`, `recipeForFavorite`). Browsing gains an Accessibility group holding the floating back button and the global bottom margin. The shell's edge swipe (`useEdgeSwipeBack`) now drags the page with the finger; past 40% of the width, or on a flick, it slides off and closes, otherwise it springs back (`commitsBack`). Guide links (`GuideLink`, opens `https://openmedia.surf/guides/<slug>/` in the page view) sit in AI, Recipes and the Marketplace.

**Verified:** `ts:check`, Vitest (new: `recipeForFavorite`, drag and commit rules). **Not verified:** the drag animation, star and Accessibility layout on a device or simulator; the guide pages must be live on the website (they are on the landing `guides` branch). New strings (`settings.accessibility`, `favorites.openRecipe`, `guides.read`) are machine-drafted in non-English locales.

### chore(store): Mac App Store screenshots

**Area:** `chore(store)`

**Change:** Added the Mac slot (`assets/store/macos/`, 8 slides at each of 1280 × 800, 1440 × 900, 2560 × 1600 and 2880 × 1800) rendered by `scripts/render-store-assets.mjs` from window captures of the macOS app in `assets/store/captures/macbook-pro/`. Captures use a fresh profile and synthetic usage data. The 1920 × 1080 app preview video is not included.

### fix(release): ship waits for CI to register, documents the maintainers-only release flow

**Area:** `fix(release)`

**Change:** `yarn release ship` polls until GitHub has registered the PR's checks before watching them (it failed on "no checks reported"). The release guide says releasing is a maintainer task needing store credentials, and `AGENTS.md` now states that the repository is public and what must never be committed or written in a PR or doc.

### chore(release): one release CLI with signing discovery

**Area:** `chore(release)`

**Problem:** Releasing meant exporting identity names, profile paths and a team ID by hand, importing `.p12` files in the right keychain, bumping versions in two files and merging a PR, then running three builds; a missing piece surfaced only partway through a build.

**Change:** `yarn release` is now a CLI: `doctor` (checks with a fix per problem), `setup` (imports certificates, installs the iOS profile), `build` (the default), `bump` and `ship` (version PR, merge, build). Certificates and profiles are discovered from the login keychain and the signing folder (`scripts/lib/signing.mjs`); the version files are edited by `scripts/lib/version.mjs`. The build number 1003 used for the 1.0.1 packages is recorded. Docs: `store-builds.md#releasing-yarn-release`, `AGENTS.md#releasing`.

### chore(release): version 1.0.1

**Area:** `chore(release)`

**Change:** The app version is `1.0.1` in `package.json` and `src-tauri/tauri.conf.json`.

## 2026-11-10

### fix(onboarding): re-read recipes and favorites even when the install step reports an error

**Area:** `fix(onboarding)`

**Problem:** Recipes picked in the guide could be installed and favorited while Settings > Recipes did not list them, because the lists were only re-read when the whole apply call succeeded.

**Change:** The guide re-reads recipes and favorites after the apply call whether it succeeds or fails.

### fix(marketplace): add button on top, loading spinners, matching bottom buttons

**Area:** `fix(marketplace)`

**Change:** Add/Update and Remove now sit at the top of a recipe page, equal width and height. The list and the recipe preview show a spinner while loading. The buttons at the bottom of the list and recipe pages (share, blocked commenters, report reasons, post) share one full-width size.

### feat(incognito): star a recipe to add it to the incognito favorites

**Area:** `feat(incognito)`

**Change:** Each card in Settings > Incognito recipes now has the same star as Recipes. It adds the site to, or removes it from, the incognito favorites (and so its quick-access menu), instead of only typing one in by hand.

### fix(app): keep the splash logo still

**Problem:** When the splash's animation started, the logo jumped up and down before settling, which looked buggy.

**Change:** The logo no longer floats; it stays exactly where the launch screen draws it. The glow and the expanding rings behind it still animate.

### feat(ota): over-the-air updates, from the CLI or GitHub Actions

**Area:** `feat(ota)`

Signed web-layer bundles reach every platform without a store release: the app downloads one for its own version from a GitHub release, verifies its Ed25519 signature, and serves it from the next launch, falling back to the embedded shell if it fails to load twice. Direct-distribution desktop builds can also replace themselves through `tauri-plugin-updater` (Cargo feature `self-update`; store builds never include it). Settings gets an Updates section.

`yarn ota keygen|web|app|manifest|all` builds, signs and publishes from your machine; `.github/workflows/ota.yml` runs the same commands (web on pushes to `main`, desktop on `v*` tags). The release assets must be public for the app to download them. See [Updates](docs/wiki/updates.md).

**Verified:** `cargo test --lib ota` (19), `cargo clippy --workspace --all-targets -- -D warnings` with and without `--features self-update`, Vitest, and a macOS debug build that activated and confirmed a hand-placed bundle. Not verified: a real publish, a signed desktop installer, and any mobile device.

### fix(shell): keep floating back and main buttons apart

**Problem:** Dragging both controls to the same edge and height let them overlap.

**Change:** The back button moves to the nearest safe vertical position when it would collide with the main floating button, and follows the main button's saved position as it moves.

**Verified:** `yarn ts:check`, `yarn vitest run src/features/fab/geometry.test.ts` (63 tests), `yarn eslint` on changed TypeScript files, and Prettier on changed files.

### fix(ai): accept safe CSS restyles and classify malformed answers

**Problem:** The assistant only generated hide rules, so style requests such as grayscale were rejected; exhausted schema retries surfaced as an unexplained raw error.

**Change:** AI rules can now use the recipe validator's existing safe CSS allowlist for restyling, through preview and save. The prompt describes the hide/restyle contract; “not in the expected form” maps to the localized invalid-answer message.

**Verified:** `cargo test --lib ai::` (79 passed), `cargo fmt --all`, focused Vitest (3 passed), ESLint and Prettier on edited files.

**PR:** #96

### chore(ci): keep CI lint-only and move other web checks to pre-commit

**Problem:** Formatting and tests ran on every CI build, although CI only needs to enforce linting.

**Change:** CI now runs `yarn lint` only. Husky runs `yarn format:check` and `yarn test` before each commit.

**Verified:** `yarn lint`, `yarn format:check`, and `yarn test` (351 Vitest tests); the pre-commit hook runs formatting and tests.

**PR:** #95

### fix(marketplace): render recipe notes as Markdown, in a faded preview

**Problem:** Official recipes ship their verification log as `notes`, one unbroken paragraph that the recipe review printed whole, pushing "Works on" and the switches below the fold.

**Change:** Notes are Markdown (headings, lists, paragraphs, bold, inline code; no links, images or HTML) rendered as React elements by `Markdown.tsx` and `parseMarkdown.ts`. The review shows a faded preview and expands on tap. `notes` may now contain line feeds in the Rust validator (`share.rs`); other text fields and control characters are unchanged. The Discord recipe's notes are rewritten as Markdown. The Worker needs the same line-feed allowance (`openmedia-worker`, `fix/notes-markdown-newlines`) before a recipe with line feeds can be published, and app versions without this change refuse such a recipe.

**Verified:** `tsc`, ESLint, Prettier, Vitest on the parser, `cargo test --lib recipes`. **Not verified:** on-device rendering.

### feat(ai): the assistant is a chat, with its steps, its history and its own clear button

**Problem:** A request showed one line ("Asking <provider>…") and then nothing: the user could not see what the assistant was doing, and the conversation ended with the bar. Reopening the assistant started over, so a follow-up ("and the end screen too") had no context.

**Change:** The assistant is a chat (`src/features/ai/ChatPane.tsx`). Every request reports its steps while it runs — reading the page (with the token estimate after redaction), asking the provider, checking the answer against the safety rules, previewing the rules on the page, counting what matched, asking again when a rule matched nothing — counted in Rust (`src-tauri/src/ai/activity.rs`) and sent over the `ai_send` channel; only counts and fixed kinds travel, so nothing from the page or the model is shown as a step. Turns are saved per site (registrable domain) and per recipe in `chats.json` (`src-tauri/src/ai/chats.rs`, shell-only commands `chat_list`, `chat_save`, `chat_delete`, `chat_clear`), so reopening the assistant on a site continues that site's chat and the next request tells the model what the earlier turns did. The header has *Chat history* and *New chat*; Settings > Data has "AI chats" with a *Clear chats* button. Incognito chats live in the shell only: Rust writes nothing while incognito is on.

**Verified:** `yarn ts:check`, `yarn lint`, `yarn format:check`, `yarn test` (345 Vitest tests), `cargo fmt --check`, `cargo clippy --workspace -D warnings` and `cargo test --workspace` (291 app + 29 siteview Rust tests). **Not verified:** the chat on a device; a live provider call with the new channel.

**PR:** n/a

### chore(paywall): drop the simulator-only Pro override

**Problem:** `EXPO_PUBLIC_FORCE_ENABLE_PRO_ON_SIMULATOR` duplicated `OPENMEDIA_DEV_ENTITLEMENT=pro`, and its `EXPO_PUBLIC_` prefix is an Expo convention this Tauri app does not follow.

**Change:** Removed the variable (`build.rs`, `.env.example`, paywall wiki), the runtime override in `entitlement.rs`, and the native `isSimulator` probe in the billing plugin (Rust desktop/macOS/mobile, Swift, Kotlin). `OPENMEDIA_DEV_ENTITLEMENT=pro|free` is now the only debug override. The 2026-11-08 entry below is left as history.

**Verified:** `cargo fmt --check`, `cargo test --lib entitlement` (15/15) on the host. **Not verified:** iOS and Android builds of the billing plugin.

**PR:** n/a

### docs(marketplace): tags, official recipes, ratings, Pro comments, Pro upload and export, abuse rules

**Problem:** The marketplace had no way to tell our recipes from users', shipped its best recipes inside the app, and had no ratings, comments or limits for contributors; the wiki did not describe any of this.

**Change:** The wiki now carries the contract as built (Design where noted, not deployed): platform `tags` inside every recipe and an origin tag (`official`/`community`) added only by the Worker; no bundled recipes and no recipe forks (origins are `user`, `ai`, `imported`; the assistant writes a separate `custom.<domain>` recipe beside an installed one); official recipes in `recipes/official/`, published as `market.official.<site>` by an operator SQL script through the Worker's official mode, and onboarding that replaces the favorites with the user's installed quick-access picks (4 free, 6 Pro); 1 to 5 star ratings and Pro-only comments with the abuse rules and the Worker's real limits (IPv6 /64 limiter keys, 60 RevenueCat lookups per minute, 24-hour identity age, caps checked atomically); Pro-verified uploads and comments (the Worker checks RevenueCat; export and onboarding slots are client-side only); the privacy change (RevenueCat app user id on Pro actions, stored only as a SHA-256 hash and a bearer secret for those actions, plus a random device token and Turnstile on the landing page); new threat-model rows; and the store-policy status for user comments (filtering, reporting and blocking only partly addressed, no human moderation, still an open risk). `AGENTS.md` invariant 1, the paywall, security, architecture, UI, AI, recipe-format and roadmap pages are updated to match; the roadmap decision log has the 2026-11-10 row.

**Verified (all local):** `yarn verify` in the app (type check, lint, format, 323 Vitest tests incl. every locale’s keys, `cargo fmt --check`, `clippy -D warnings`, 284 app and 29 siteview Rust tests); the macOS Swift billing package builds; Worker 335 tests, type check and format check; landing 29 tests, format check and build, plus a headless-browser run with stubbed fetch and a stubbed Turnstile; an end-to-end run of the real Worker under `wrangler dev --local` (migrations 0001-0004, the official-recipes SQL, the cron publisher) read by the real Rust client, which accepted the signed index with 18 official entries, installed one recipe, and refused a catalog signed by another key. **Not verified:** the iOS and Android native `appUserId` code; anything on a device; RevenueCat, Turnstile, Cloudflare, D1 and R2 behaviour; deployment; the new screens rendered in the real app.

**PR:** #88 (app), openmedia-worker #4, openmedia-landing #8

### refactor(marketplace): publish automatically, drop the curator and the manual approval step

**What:** A submitted recipe is now checked by the Worker itself, held for 14 days in a public Upcoming feed and published automatically afterwards. There is no approval queue and no person in the loop, and the catalog signing key is a Cloudflare Worker secret.

**Change:** `src-tauri/tools/curator/` is deleted; the Cargo workspace loses its `tools/*` member and `Cargo.lock` loses the curator crate and `clap`. The app is unchanged where it matters: it still verifies the Ed25519 signature, the SHA-256 pin and the recipe schema, and the shell still shows the rule-by-rule review before an install, so nothing is applied without the user seeing every rule. The marketplace copy in all 29 languages now says the check is automatic and the recipe is published 14 days after it is sent, instead of claiming a person checks it. The wiki's marketplace, security and roadmap pages, `AGENTS.md` and `.env.example` describe the automatic flow, the Worker-held key and the limits: no policy can prove a recipe is benign and a selector can hide important page content, and the stores' user-generated-content rules (Apple 1.2, Play UGC) expect filtering and user blocking that this design does not provide.

**Verified:** by inspection only — no build, test or lint was run for this change; the reviewer should run `yarn verify`. **Not verified:** the new copy on a device; the Worker's 14-day hold, scheduled promotion and Upcoming feed; any deploy.

**PR:** n/a

### feat(favorites): a notify switch for each quick-access favorite

**Problem:** every quick-access favorite raised a local notification when its unread count rose, and the only way to stop one site was to turn the app's notifications off in iOS Settings.

**Change:** `Favorite` and `FavoriteInput` gain `notify` (Rust `library.rs`, `serde` default on, so existing `library.json` files and older callers keep notifying). The favorite's editor in Settings shows a "Notify me of new activity" switch for quick-access favorites. The watcher in `WebLayer` still tracks the count and the fan badge still shows, but raises no notification when the switch is off. The choice survives reordering, editing, and starring or unstarring other sites (`asInput`, `toggleSiteFavorite`, `with_site_favorite`). New string in all 29 languages; the non-English text is machine-drafted.

**Verified:** `tsc`, ESLint, Prettier, 301 Vitest tests (new: the choice survives toggling another site), Rust fmt, clippy and tests (new: persists across reload and defaults on for old data; kept when a recipe's site is starred). **Not verified:** the switch rendering in Settings on a device or simulator, and a suppressed notification end to end (no notification was seen to fire or not fire).

### feat(recipes): import, export and a curated recipe marketplace

**What:** Recipes can be copied to another device as text, and an opt-in Marketplace lists recipes other people made and a person checked. Both end in the same review: every rule is shown before anything is added.

**Change:** `recipes/share.rs` (import/export, forces `origin: imported`, `imported.` ids, rejects spoofing text and uncovered homepages), `catalog/` (Ed25519-signed index verified against keys compiled into the app, SHA-256-pinned downloads, replay and expiry checks, revocation list, state in `catalog-state.json`), shell screens under `features/marketplace/`. The server is a separate Cloudflare Worker repo; the signing key never lives on Cloudflare. This amends the "no backend" invariant (`AGENTS.md`, `security.md`): the marketplace is the one optional server, untrusted by the app.

**Verified:** `cargo test --lib` (all recipe, catalog and share tests), clippy and rustfmt. **Not verified:** any run against a deployed Worker, on a device, or in the simulator; the marketplace stays hidden until a build sets `OPENMEDIA_MARKET_URL` and `OPENMEDIA_CATALOG_KEYS`.

**PR:** n/a

### fix(siteview): sign-in popups close when the sign-in finishes on macOS

**What:** The in-app sign-in popup stayed open after the sign-in was done, because the page's `window.close()` did nothing.

**Change:** The script that turns `window.close()` into a navigation the popup closes on was given to the popup as its own initialization script, but a popup shares its opener's user content controller and wry skips a popup's own scripts, so it never ran. It is now injected with every site view's scripts, which the popup inherits. The address it navigates to is refused in site views too, so a page that is not a popup stays where it is.

**Verified:** debug build against a local fixture (a page that opens a cross-host popup, which posts to `window.opener` and calls `window.close()`): the popup window closed about 1.4 s after it appeared and the opener received the message; on the previous code the popup stayed open after the page had finished. Unit test for the refused address. **Not verified:** a real Google or Apple sign-in on the Mac; popups that lose `window.opener` to a Cross-Origin-Opener-Policy.

**PR:** n/a

### fix(recipes): the recipes work on the Mac, with more toggles

**Problem:** the bundled recipes were written against an iPhone user agent. The Mac app sends Safari's desktop user agent, and sites answer that with another DOM (`ytd-*` instead of `ytm-*` on YouTube, a sidebar and chat column on Twitch, a different TikTok layout), so on the Mac most rules matched nothing: with every option on, the old YouTube recipe hid 0 of its 17 rules on the home page.

**Change:** every recipe that differs now carries desktop rules beside the mobile ones under the same option. Checked in the running Mac app with every option on (each rule's match count against its computed `display`): YouTube, Reddit, Twitch and TikTok hide everything they match; Pinterest, LinkedIn, Snapchat, Instagram and Threads were checked logged out; Facebook and X could not be reached past the login page, so their desktop rules come from the markup those sites serve and are marked as such in each recipe's notes. New toggles: YouTube (Premium prompts, More from YouTube, end-screen cards, live chat, merch, Create and voice search, notification bell), Reddit (Games, Recent, custom feeds, Resources, right sidebar, chat, image posts, crossposts), Twitch (Prime and Bits, featured carousel, left sidebar, stream information), TikTok (LIVE and Explore, sidebar footer, For You feed, captions), X (right column, trends, Who to follow, counts, messages drawer, Jobs and Lists, verified badges), Facebook (sponsored posts, right and left column, Watch and Marketplace tabs), Instagram (Highlights, verified badges, footer), LinkedIn (feed sidebars, messaging pop-up, promoted posts, Premium prompts, Google One Tap), Pinterest and Snapchat (Google One Tap, parents banner). The YouTube and Twitch home pages are `www.`; an iPhone is sent to `m.` from there. The fixture test now lists every rule that matches nothing instead of stopping at the first.

**Mobile:** the same recipes were run in the iOS Simulator (iPhone user agent, WKWebView) with the new build: the mobile rules still match and hide (Reddit, YouTube `m.`, Twitch `m.`, Facebook `m.`, Threads, Snapchat, Pinterest), and the new Google One Tap rule hides the prompt on Pinterest. Added for phones: YouTube's Subscriptions and You tabs, Reddit's Join buttons.

**Verified:** `cargo test` (workspace), clippy, `yarn check:web`, and the Mac app run end to end (options saved, rules hidden) for YouTube, Reddit, Twitch and TikTok. **Not verified:** a signed-in Facebook, X, Instagram feed or LinkedIn feed; a real device.

### feat(siteview): a switch in Settings applies to the open page at once

**Problem:** changing a site option rebuilt the page's web view on the Mac and reloaded it on the phone, so the page lost its scroll position and history for a change of one stylesheet.

**Change:** `set_document_start_script` now swaps the document-start script for the pages each view loads next and runs the new script on the page showing now, after removing the old `style[data-openmedia]` (iOS and Android evaluate it in the page; macOS swaps its own `WKUserScript` among the ones Tauri adds, and rebuilds the view only if it cannot find it). The Settings text no longer says the page reloads.

**Verified:** macOS in the running app and the iOS Simulator (a variable set on the page survived the toggle, the rules showed or hid at once, and a reload afterwards used the new script); the Kotlin compiles (`compileDebugKotlin`). **Not verified:** Android at runtime; frames inside the page keep the old script until they load again.

### fix(settings): mark the Incognito sections as Pro when they are

**Problem:** without Pro, "Incognito favorites" and "Incognito recipes" in Settings looked like the Pro versions (fingerprint icon, "Locked. Tap to unlock with Face ID…"), and a tap opened the paywall with no warning.

**Change:** without Pro both sections show the crown, no chevron and "Pro feature" (`paywall.locked`, already translated) instead of the Face ID hint (`needsPro` on `LockedSection`). With Pro nothing changes. No new strings.

**Verified:** `ts:check`, ESLint, Prettier, 300 frontend tests. **Not verified:** rendering on a device or simulator.

### fix(siteview): sign-in popups open inside the app on macOS

**What:** A page's `window.open` to another domain (Google sign-in) or a `target=_blank` link out of the session's domain opened the Mac's default browser, so the sign-in could never report back to the page.

**Change:** Those requests now open a popup window inside the app (`open_popup` in `macos/mod.rs`), built on the opener's web view configuration: same data store and `window.opener`, Safari user agent, http/https only. `window.close()` in the popup closes the window (WebKit does not report it, so a script turns it into a refused navigation the popup closes on). Links within the session's domain still load in the page. If the popup cannot be built, the link falls back to the browser.

**Verified:** compiles, clippy clean, plugin unit tests pass. **Not verified:** a real Google sign-in on the Mac; popup behavior at runtime.

## 2026-11-09

### chore(release): version 1.0.0 and Mac App Store packaging

**Change:** the app version is `1.0.0` (the App Store Connect version records are 1.0). `scripts/package-mac-app-store.sh` signs the release `.app` with the new sandbox entitlements (`src-tauri/macos/OpenMedia.entitlements`) and a Mac App Store profile and builds the installer `.pkg` Transporter takes (see the store-builds wiki). The Mac icon (`icons/icon.icns`) is now a macOS-style rounded tile with a shadow, made from the iOS icon; it was the bare mark on a transparent background.

**Release command:** `yarn release` builds the iOS `.ipa`, Mac `.pkg` and Android `.aab` into `release/<version>-<build>/` and bumps the build number itself (iOS and macOS `bundleVersion`, Android `versionCode`, from `tauri.conf.json` and the latest App Store Connect build). The build number is now 1001: Google Play had already used 1000. The Mac package carries the icon as an asset catalog (`Assets.car` plus `AppIcon.icns`, `CFBundleIconName`), as Xcode ships it.

**Verified:** a signed iOS `.ipa` and Mac `.pkg` (built by `yarn release`) passed `altool --validate-app`; a signed release AAB built (with #79). **Not verified:** the sandboxed Mac app beyond launching to onboarding, and any upload or review.

### feat(shell): Face ID icon on devices that have Face ID

**Problem:** the biometric gates (the locked incognito sections, the Incognito button) always showed a fingerprint, but most iPhones use Face ID.

**Change:** new Rust-only plugin method `biometryKind` (Swift: `LAContext.biometryType == .faceID`; Kotlin and the Mac report a fingerprint, since Android does not say face or finger) behind a new app command `biometry_kind` that returns `face` or `fingerprint`, raises no prompt and is free for every user. `BiometricIcon` (`features/incognito/`) draws Face ID's face glyph for `face` and the fingerprint otherwise, and shows the fingerprint until Rust answers. See [UI Design](docs/wiki/ui-design.md) and [Security](docs/wiki/security.md).

**Verified:** `tsc`, ESLint, Prettier, frontend tests, `cargo fmt`, `clippy -D warnings` on the Mac, and `cargo check --target aarch64-apple-ios-sim` with `IPHONEOS_DEPLOYMENT_TARGET=17.0` (compiles the Swift); the Face ID glyph rendered in a standalone SVG. **Not verified:** on an iPhone with Face ID and one with Touch ID (the SE), the Kotlin method (no Android build), Windows and Linux.

### fix(shell): no text-selection magnifier when holding the floating button

**Problem:** on iPhone, holding the floating button showed the text-selection magnifier. The shell sets `user-select: none` on the root only, and WebKit on iOS does not reliably inherit it, so the hold started a text selection.

**Change:** `user-select: none` and `-webkit-touch-callout: none` are set on every element (`*`) in `index.css`; inputs and the payload preview keep `select-text`. The floating button also cancels the context menu.

**Verified:** `tsc`, ESLint, Prettier, frontend tests. **Not verified:** on an iPhone. I could not reproduce the magnifier here, so this follows WebKit's known behavior; if it still appears, the cause is in the native shell view's text-interaction gesture, and the fix moves to `SiteViewPlugin.swift`.

### fix(shell): a crown for Pro, a fingerprint for biometric checks

**Problem:** the same padlock marked what the paywall unlocks (Usage, Incognito, Chat, the extra favorites slots, the AI card) and what asks for Face ID, Touch ID or the passcode (the locked incognito sections in Settings), so the two could not be told apart.

**Change:** `LockIcon` is gone. `ProIcon` (a crown) marks every paywall gate; `BiometricIcon` (a fingerprint) marks the locked incognito sections. The Incognito fan button shows the crown without Pro, and a fingerprint badge once Pro is active, because entering then asks for the check. See [UI Design](docs/wiki/ui-design.md).

**Verified:** `tsc`, ESLint, Prettier, frontend tests; both icons rendered in a standalone SVG and read as a crown and a fingerprint. **Not verified:** how they read at 12 px in the fan and in Settings on a device.

### feat(shell): floating back button always visible and closes sheets; history records sites opened from a search

**Problem:** the optional floating back button disappeared when Settings or any sheet was open, and only went back in the page. Sites opened from search results were never in History, because only typed addresses were recorded.

**Change:** the button is shown whenever it is enabled, above every sheet (`z-[80]`). A tap does what system Back does: it dismisses the newest thing on screen (Settings, paywall, the fan, a list, a guide step) through the back stack, and with nothing on screen goes back in the page. It is dimmed instead of hidden when a tap would do nothing. History now also records a site when a session moves from a search engine's page to a site (`leftSearchForSite`, `recordVisit`); the search itself is still never recorded, and neither is browsing inside the site afterwards. Incognito still records nothing.

**Strings:** `settings.backButtonNote` is reworded in all 29 locales (it said the button shows only when the page can go back); the 28 non-English versions are mine and need a native-speaker review.

**Verified:** `tsc`, ESLint, Prettier, frontend tests (new: `searchVisit.test.ts`). **Not verified:** the button over each sheet on a device, and the history recording against real search-result redirects (Google and DuckDuckGo link through their own redirect pages); no test drives `WebLayer`.

### feat(siteview): site views on macOS, with Mac trackpad gestures and shortcuts

**Problem:** the macOS app opened with "site views are not implemented on desktop yet" and showed no page.

**Change:** `tauri-plugin-siteview` has a macOS implementation (`src/macos/`): one Tauri child webview per session with a data store per profile, the recipe script as its document-start script, the iOS ad-blocking rule lists, state events (`siteview:state`) read from the `WKWebView`, back/forward/reload/navigate, `evaluate` for the assistant, downloads (saved to Downloads and revealed in Finder), favicon fetching, the owner check (`LAContext`, so incognito works) and local notifications (`UNUserNotificationCenter`).

**Mac input:** a two-finger swipe goes back and forward in a page and pinch or two-finger double-tap zooms (`WKWebView` gestures); a two-finger swipe closes Settings, History and Usage; a Navigate menu (Cmd `[`, `]`, R, L, Y, `,`) and a Page menu (Cmd `=`, `-`, 0) carry the shortcuts, because the page view takes key presses before the shell does; Escape closes sheets. Keyboard focus moves to the shell while an overlay is open.

**Layout:** the model is mobile's. Pages sit under a transparent shell; the floating button, fan and sheets draw over the full-window page, with no bar beside it. Natively (`shell.rs`) the shell's `WKWebView` stops painting a background (the private `drawsBackground` key; an App Store review risk, noted in the wiki), is kept above the pages, and answers `hitTest:` only inside the interactive regions it reports, so every other click reaches the page. The window opens at 1100 x 760 with a 560 x 480 minimum.

**Purchases:** the paywall is live on the Mac. `tauri-plugin-billing` has a macOS side (RevenueCat over StoreKit 2, a Swift package linked by `build.rs`), and `Entitlement::from_build` no longer forces Pro on macOS (`OPENMEDIA_RC_KEY_MACOS`, defaulting to the iOS key; Windows and Linux still force Pro).

**Also:** `site.rs` (Public Suffix List matcher) moved into the plugin, which needs it for `scope`. The capability names the `main` webview instead of the window, so site views are in no capability. The macOS bundle requires 14.0, the first version with per-profile data stores.

**Not on macOS:** domain pinning (Tauri's navigation callback has no frame information, and pinning would break OAuth redirects), a page-to-Core bridge, `siteview:closed` and `siteview:memory`, JavaScript `alert`/`confirm`/`prompt`. Windows and Linux still return `DesktopUnsupported`.

**Verified:** debug builds run on one Mac (macOS 26, Apple Silicon) with a fixture server: load, state events, back/forward and reload through the menu, zoom, address and settings shortcuts, Escape, session switch, overlay hiding, light/dark, script swap, ad-block rule, download, favicons, user agent, refusal of page-side IPC calls, and the gesture flags read back (see [platform support](docs/wiki/platform-support.md#the-macos-site-view)); `cargo fmt --check`, `clippy -D warnings`, `cargo test`, `ts:check`, `lint`, `format:check` and `test`. **Not verified:** any purchase, restore or offering (no RevenueCat key or signed build here; the app only showed Pro locked with a placeholder key), real clicks on the page under the shell, a finger on the trackpad (swipe, pinch), notifications (the system refused the ad-hoc signed debug bundle), the Touch ID prompt, macOS 14/15, Intel, a release or signed build, two profiles with separate cookies, Google sign-in, `target=_blank`, and the iOS and Android builds: `cargo check --target aarch64-apple-ios-sim` stops in the Swift package build here (no Swift file was touched; whether it fails on `main` too was not checked), so the edit to `mobile.rs` (event names moved to `events.rs`) was not compiled.
### fix(settings): call the shared bottom margin "Global bottom margin"

**Change:** the Browsing slider's title (`settings.bottomMargin`) now reads "Global bottom margin" in every language, to set it apart from the per-site margin on each recipe card.

**Verified:** catalog tests, `tsc`, ESLint, Prettier. **Not verified:** native-speaker review of the 28 non-English strings; rendering.

### feat(paywall): free users get four quick-access slots; slots 5 and 6 and More favorites need Pro

**Problem:** every user had six quick-access slots and an unlimited favorites list.

**Change:** without Pro the fan opens only the first four favorites and always shows two more slots grayed out with a lock (the fifth and sixth favorite, or empty), which open the paywall. In Settings, those two slots are grayed rows, "More favorites" is a locked row and "Add favorite" opens the paywall once four exist (`FavoritesEditor`, `quickSlots`, `usableQuickAccess`). Unread badges, notifications and session retention follow the four usable slots. The gate is in Rust: `set_favorites` and `set_site_favorite` return `pro-required` when a save would grow the list past four (`favorites_need_pro`); a longer list can still be edited, reordered and shortened. New string `favorites.moreLocked` in all 29 locales (the existing "More favorites" without its count).

**Verified:** `tsc`, ESLint, 289 frontend tests (new: `quickSlots`, `usableQuickAccess`), Rust library tests (new: growth gate), clippy. **Not verified:** the fan and Settings rendering on a device; the Rust commands against a real free entitlement; native-speaker review of the new string. Note: the five default favorites exceed the free limit, so on a fresh install YouTube, the fifth, is a grayed slot.

### feat(settings): Recipes page, search engine setting; fix(shell): paywall and picker dismissal

**Problem:** closing the paywall opened from Settings also closed Settings; the language list had no close button and could not be dragged down; the Pro hint in the AI section was a plain outlined pill; the command bar always searched DuckDuckGo.

**Change:** Recipes moved from a collapsed Settings section to its own page, opened from a row in Settings (`RecipesSection` is now `RecipesScreen`). Pages opened from Settings (Recipes, paywall) return to Settings on close; Settings stays mounted underneath (`sheetParent`, `selectSettingsOpen`). The list sheet (`Picker`) has a close button and drags down to dismiss. The AI section shows a Pro card (lock, title, subtitle, chevron) instead of "This needs OpenMedia Pro. Tap to see the plans." (`paywall.lockedHint` removed). In the command bar, Chat is grayed out with a lock for free users and opens the paywall. New Settings > Browsing > Search engine (DuckDuckGo, Google, Bing, Brave Search, Ecosia, Startpage, Yahoo), stored as `searchEngine` in `library.json`; one new string `settings.searchEngine` in all 29 locales.

**Verified:** `tsc`, ESLint, 285 frontend tests (new: sheet return, per-engine search URLs), the Rust library tests (new: search engine default and persistence). **Not verified:** rendering, the drag-to-dismiss gesture and the Chat lock in the running app; native-speaker review of "Search engine" in the 28 non-English languages.

### fix(shell): label the paywall retry button "Retry"; keep ESLint out of `.worktrees/`

**Problem:** when offerings failed to load, the paywall showed "Something went wrong. Try again." twice: as the error line and as the retry button's own label. `yarn lint` also parsed every file under `.worktrees/` and failed with an ambiguous `tsconfigRootDir` once a second worktree existed.

**Change:** the retry button uses `common.retry` (already translated in every locale). `eslint.config.js` ignores `.worktrees`.

**Verified:** `ts:check`, `lint`, `format:check` and `test` from a worktree. **Not verified:** the paywall on a device after the change; found on the iOS simulator and Android emulator, where the store has no products.

### fix(deps): build with sha2 0.11 and merge the Dependabot updates

**Change:** merged the open Dependabot PRs (Rust `sha2` 0.10 to 0.11, Android Gradle, Kotlin, AndroidX, RevenueCat 9 to 11, `org.json`, coroutines). `sha2` 0.11 digests no longer implement `LowerHex`, so `ad_block.rs` builds the 16-character source id from the first 8 digest bytes by hand; the ids are unchanged.

**Verified:** `cargo fmt --check`, `clippy -D warnings`, `cargo test --workspace` (Rust only). **Not verified:** the Android and iOS builds with AGP 9, Kotlin 2.4 and RevenueCat 11; CI does not build them, so run `yarn build android` before a release.

### chore(ci): reduce CI to lint, format check and tests

**Change:** `ci.yml` is one Ubuntu job running `yarn lint`, `yarn format:check` and `yarn test`. The macOS Rust and Swift job, `cargo deny`, the Android build and tests, `ts:check` and `vite build` are removed from CI. Sync Wiki and Dependabot are unchanged. Docs that said CI runs everything now point to `yarn verify` as the local full check.

**Not run in CI any more:** type errors, Rust fmt/clippy/tests, Swift and Android plugin tests, dependency advisories and licenses. Run `yarn verify` before pushing.

### fix(paywall): keep the command bar, links and search free; paywall only the assistant

**Problem:** the floating button opened the paywall for free users, so typing a link or a search was blocked along with the AI.

**Change:** the command bar opens for everyone and has an Auto / Link / Search / Chat selector. Link opens addresses, Search opens a DuckDuckGo query (kept out of history), Chat is the assistant and shows the paywall to free users. Auto opens addresses, sends text that starts with a change verb to the assistant (paywalled when free) and searches everything else. The lock badge on the main button is gone; Usage and Incognito stay Pro. New strings are in all 28 locales. Rust gating is unchanged.

**Limits:** Auto's request detection is an English verb list; other languages use Chat. Search is hardcoded to DuckDuckGo. Not run on a device or simulator; `ts:check`, `eslint`, `yarn test` (280/280) pass.

### fix(siteview): decide which site a host belongs to with the Public Suffix List

**Cause:** "Which site is this host?" was answered by a hand-written rule (last two labels, three after a country code and a 12-word list) copied seven times: `library.rs`, `ai/patch.rs` (with a different list), `site.ts`, `fetch-site-icons.mjs`, and the Kotlin and Swift `DomainScope`. The copies disagreed, and all of them treated `alice.github.io` and `bob.github.io` as one site and `foo.com.br` as `com.br`. That reached session pinning (a session on one could navigate to the other), favorites, usage limits and recipe names.

**Change:** One data file, `shared/public-suffix/resources/public_suffix_rules.txt` (the Public Suffix List, ICANN and private sections, 8,971 rules), maintained by `yarn suffix:update` with the official test vectors beside it. Four thin matchers read it: `src-tauri/src/site.rs`, `src/shared/site.ts` (via `shared/public-suffix/match.mjs`, which the icon script also uses), `PublicSuffix.kt` (packaged as a Java resource) and `PublicSuffix.swift` (compiled in as generated `PublicSuffixRules.swift`, because a static Swift package cannot reliably ship a resource). Every matcher passes the same `vectors.json` (the official ones) and `app-vectors.json`. `yarn suffix:check` fails when the generated Swift file is stale. On startup `Usage::retire_public_suffix_sites` drops usage rows stored under a public suffix (`github.io`, `com.br`) and moves a limit set under one to each favorite beneath it; other data keeps its keys, since every site the old rule got right is unchanged.

**Verified:** the 77 official and 23 app vectors on all four matchers (Rust 200 tests, vitest 273, Kotlin 11, Swift script), including the migration (limit moved, rows dropped, a second run writes nothing). **Not verified:** pinning on a device or simulator (only the matcher and the unit-tested verdict rules ran), the first-launch migration on a real `usage.json`, and the startup cost of parsing the 140 KB rule list on a low-end phone.

### chore: standards audit of the build, CI, dependencies and store metadata

**Cause:** Release checks lived in a seven-command list nobody ran as one; `yarn build` only knew iOS; CI never built Android, ran the Swift domain-scope checks or audited dependencies; the plugins were three loose Cargo manifests (an untracked `Cargo.lock` appeared in the billing plugin); the `.env` reader in `build.rs` was hand-rolled and kept `# comments` in values; the production CSP allowed the dev HMR socket; the iOS app had no privacy manifest and no export-compliance key (App Store Connect asks on every upload); the Android domain-scope rules, the twin of the Swift ones, had no tests.

**Change:** `yarn verify` (and `check:web`, `check:rust`, `test:swift`, `test:android`) replace the manual list; `yarn build ios|android|macos [--production]` and `dev:ios|dev:android|dev:desktop` wrap the Tauri CLI. `src-tauri` is one Cargo workspace (app + both plugins, one lockfile, `rust-version` 1.90). `build.rs` uses `dotenvy`. `deny.toml` + a `cargo deny` job enforce licenses, advisories and sources. CI gets least-privilege permissions, concurrency, timeouts, an Android build with the new JUnit domain-scope tests, and the Swift checks. Dependabot also covers Gradle and Swift. `keyring` is no longer compiled for Android. The dev-only `ws:` source moved to `devCsp`; `tauri.conf.json` gains bundle metadata (category, publisher, license, macOS 13 minimum). iOS: `PrivacyInfo.xcprivacy` (file timestamps and UserDefaults, the required-reason APIs the binary links), `ITSAppUsesNonExemptEncryption=false`, `LSApplicationCategoryType`. Android: dropped the deprecated `databaseEnabled` WebView setting.

**Also:** AGENTS.md's "no `unwrap()`/`expect()` outside tests" rule is now a clippy `deny` (`[workspace.lints]`, tests exempt via `clippy.toml`); the only exception is the unrecoverable startup `expect` in `run()`. `@vitejs/plugin-react` 6.2.1 to 6.3.0.

**Verified:** `yarn verify` (269 web tests, 195 Rust tests plus 12 plugin tests, clippy `-D warnings`), `cargo deny check`, 7 Kotlin tests (`yarn test:android`), macOS `.app` release build (11 MiB, launches, Info.plist carries the new metadata), iOS development-signed IPA (7.7 MB, contains `PrivacyInfo.xcprivacy`), Android debug APK and R8-minified release APK (15 MB, debug-signed and launched on an API 36 emulator: the shell renders, no crash). **Not verified:** the new CI jobs on GitHub runners, signed store builds, App Store Connect acceptance of the privacy manifest and the export-compliance answer (confirm it applies before upload), plugin behavior on the emulator or a device beyond startup, desktop site views (still `DesktopUnsupported`).

### fix(settings): draw choice lists in the app instead of the system's dialog

**Cause:** The language, AI provider and model pickers were native `<select>` elements. Android's WebView opens those in its own light dialog (white, with radio buttons), which ignores the app's theme and looked out of place on the dark Settings screen.

**Change:** A new `Picker` shows the current choice in a field and opens a themed bottom sheet: one row per option, the selected one in the accent colour with a check, Back and the backdrop close it. The three selects now use it, so iOS and Android look the same.

**Verified:** `yarn ts:check`, `yarn lint`, `yarn test` (269/269). **Not verified:** the sheet on a device or emulator (touch routing through `data-hit`, safe-area padding, a 29-language list scrolling).

### fix(android): use the OpenMedia launcher icon

**Cause:** `tauri icon` had written the OpenMedia icons to `src-tauri/icons/android/`, but `src-tauri/gen/android` was created afterwards by `tauri android init` with Tauri's default icons, and the build only reads `gen/android/app/src/main/res`. The adaptive-icon files (`mipmap-anydpi-v26`, `values/ic_launcher_background.xml`) were never copied either.

**Change:** Copied the OpenMedia mipmaps and the adaptive-icon definition into the Android resources and removed the template's default vector drawables. The adaptive foreground is scaled to 46% of its canvas, leaving clear padding inside the launcher mask instead of the logo being cropped or touching its edge (the same files are updated in `icons/android/`).

**Verified:** rebuilt and installed on an API 36 emulator; the launcher shows the OpenMedia logo, uncropped, in a circular mask. **Not verified:** other launcher mask shapes, themed (monochrome) icons, the Play Store listing icon.

### fix(onboarding): show the whole fan in the hold-for-favorites step

**Change:** The step-3 illustration still showed five favorites and a lone Settings button. It now pops out the same five favorites plus the Incognito, Usage, History and Settings column above the button, as the real fan does; the existing animation, ring and stagger (now 70 ms so all nine are open together) are unchanged otherwise. English step-3 text names the four controls.

**Verified:** `yarn ts:check`, `yarn lint`, `yarn format:check`, `yarn test`. **Not verified:** the layout on small devices. Other locales still carry the old step-3 sentence ("Settings is the small button set apart"); it needs a native-speaker pass.

### feat(gestures): Android Back, pull to refresh and edge swipes on both platforms

**Gap:** Android had no handling for the Back button or gesture: any press left the app, even with page history or a sheet open, and Android had no pull-to-refresh. iOS already had the web view's edge-swipe back and forward and pull to refresh on pages, but the app's own full-screen pages had no back swipe.

**Change:** Back now dismisses the open fan, then a sheet, then an onboarding step, then goes back in the page, and only then leaves the app (a stack in `features/back/backStack.ts`, a Tauri `back-button` listener registered only while a press is wanted). Pages get pull-to-refresh through `SwipeRefreshLayout`. Regions at a screen edge are excluded from the system back gesture so dragging the floating button does not trigger it. Settings, History, Usage and the paywall close on an edge swipe (right edge in right-to-left languages) where the platform gives none.

**Verified (Android API 36 emulator):** Back goes back in the page, closes Settings, closes the fan, and leaves the app when there is nothing left; the system edge-swipe goes back in the page; a pull-down reloads the page; dragging the button from the edge moved it without going back. `yarn ts:check`, `eslint src`, `prettier --check src`, `yarn test` (269/269). **Not verified:** the iOS edge swipe on a simulator or device (WebKit's own gesture was already enabled; the shell swipe's thresholds are unit-tested but the touch hook was not driven), Android three-button navigation, predictive back animation, pull-to-refresh on pages that scroll inside an inner container.

### fix(fab): readable Pro lock and clearance around the open floating button

**Change:** The Pro lock badge used the theme's `ink` token with a white icon, which is near-white in light mode and dark on dark pages in dark mode. It now has its own navy fill, white icon and white rim (`.pro-badge`) in both themes, and the badges sit above the ring animation instead of under it (`z-10`). Fan badges are smaller so they stop covering the item's icon. The fan geometry now measures clearance from the button as it looks while open (scaled by `HOLD_SCALE`, plus its badge), not its resting size, so the settings column no longer touches the button; an exact-distance placement was also being rejected by float rounding and silently shrinking the arc, which a new test covers.

**Verified:** `yarn ts:check`, `eslint src`, `prettier --check src`, `yarn test` (261/261); light and dark themes with the fan open on an API 36 emulator. **Not verified:** other screen sizes on a device.

### fix(android): keep shell content clear of the system bars

**Change:** Android's WebView reports `env(safe-area-inset-*)` as 0 under edge-to-edge, so headers, the command bar and the page slot sat under the status bar. The shell now reads `--safe-top` and `--safe-bottom` (defaulting to `env()` on iOS); the siteview plugin sets them on the root element from the window insets (system bars and display cutout, in CSS pixels) and re-applies them to every document the shell loads.

**Verified:** `yarn ts:check`, `eslint src`, `prettier --check src`; on an API 36 emulator the variables read `24px` and survive a shell reload, and Settings' header sits below the status bar. **Not verified:** a device with a display cutout, landscape, gesture vs three-button navigation.

### fix(android): fix WebView threading and touch routing

**Change:** Android runs `shouldInterceptRequest` off the UI thread. Cache the current page URL in volatile session state instead of calling `WebView.url` from a worker. Convert shell DOM rectangles from CSS pixels to density-scaled Android pixels so shell hit regions match native touch coordinates.

**Verified:** `yarn tauri android dev "Medium_Phone"` built, installed and launched on `sdk_gphone64_arm64`; tapping onboarding's Next control advanced to step 2, and tapping the floating control opened the Pro screen. Broader Android behavior and physical devices remain unverified.

**PR:** [#41](https://github.com/skepjandi/openmedia/pull/41)

### docs: simplify project docs and add store release instructions

**Change:** Shorten the README, correct stale wiki status and implementation claims, add iOS App Store and Google Play build/signing instructions, declare Android's version code, add license metadata to both native plugin crates, and align checked-in iOS build metadata.

**Not verified:** Signed store builds, Android runtime behavior, and store submission.

### fix(release): align Apple build numbers with Android

**Change:** Set iOS and macOS `CFBundleVersion` to `1000` for marketing version `0.1.0`, matching Android's version code. Increment both Apple build numbers for each subsequent upload.

**Verified:** `yarn tauri info` parsed the config. **Not verified:** iOS or macOS archive/signing builds.

### fix(build): restore Rust formatting check

**Change:** Apply `rustfmt` import ordering in the siteview plugin and avoid a desktop-only unnecessary `mut` warning while preserving mobile initialization.

**Verified:** Both Rust formatting checks; `cargo clippy --all-targets -- -D warnings`.

### fix(build): avoid DOM.Iterable requirement for hit regions

**Change:** Use `Array.from` to iterate DOM query results without depending on the `DOM.Iterable` TypeScript library.

**Verified:** `yarn build:web`, `yarn tauri android build --aab --ci` (universal AAB across four ABIs), and `jarsigner -verify` (`jar verified`).

### fix(store): add iPhone 6.1-inch screenshots

**Change:** Render the eight existing App Store screens at 1179 × 2556, accepted for iPhone 6.1-inch uploads. The screenshots use the existing simulator captures and are reproducible with `scripts/render-store-assets.mjs`.

**Verified:** Rendered the 6.1-inch set and checked pixel dimensions and PNG alpha channels.

**PR:** [#36](https://github.com/skepjandi/openmedia/pull/36)

## 2026-11-08

### feat(paywall): add anonymous RevenueCat entitlements for iOS and Android

**What:** AI features, Incognito and Usage are Pro; opening sites remains free. Plans are lifetime ($18.99), yearly ($10) and monthly ($2, with a 14-day trial).

**Change:** Native StoreKit / Google Play Billing adapters feed one RevenueCat `pro` entitlement; Restore Purchases supports the same store account on another device. Rust gates paid commands, desktop remains unchanged, and live HTTPS Terms and Privacy pages are required before purchases activate. Debug builds can set `EXPO_PUBLIC_FORCE_ENABLE_PRO_ON_SIMULATOR=true`; native code grants Pro only after confirming an iOS Simulator or Android Emulator.

**Verified:** `yarn ts:check`, `yarn lint`, `yarn format:check`, `yarn test` (260/260), and `cargo fmt --check`. Rust host tests/check passed earlier but were not rerun after final Rust edits because of disk pressure. **Not verified:** native iOS/Android builds, simulator override on device/emulator, store transactions, restore on another device, Android site-view build/runtime. Billing keys, store products, trial and legal URLs remain release prerequisites.

**PR:** n/a

### chore(store): App Store and Google Play artwork from simulator captures

**What:** The store listings needed screenshots and a feature graphic at the sizes Apple and Google accept.

**Change:** `assets/store/` holds 8 portrait shots each for iPhone 6.3" (1206 × 2622, the required slot), iPhone 6.9" (1320 × 2868), iPad 13" (2064 × 2752), Android phone (1080 × 1920) and Android tablet (1440 × 2560), plus the 1024 × 500 Play feature graphic, all alpha-free PNG. They are composed by `scripts/render-store-assets.mjs` from unedited iPhone 17 Pro Max and iPad Pro 13" (M5) Simulator captures kept in `assets/store/captures/`. Sizes, capture method and how to regenerate are in `assets/store/README.md`.

**Limits:** Usage and Limits screens show synthetic sample data. The Android sets reuse the iOS captures in a neutral frame, because there is no Android build yet; recapture on Android before submitting to Google Play.

### fix(shell): disable pinch zoom on the app's own screens

**What:** Settings, Usage, onboarding and the other shell screens could be pinched and zoomed like a web page.

**Change:** The shell's viewport meta now pins scale to 1 (`user-scalable=no`), `body` sets `touch-action: pan-x pan-y`, and the iOS plugin fixes the shell web view's zoom range at 1 and disables its pinch recognizer. Site views are separate web views and keep their own zoom.

**Verified:** Diff only. **Not verified:** on a device or simulator (iOS pinch, Android WebView); the Swift change was not compiled here.

### feat(fab): unread badges and local notifications for quick-access sites

**What:** Quick-access sites (messages and the like) gave no sign of new activity while another page was showing.

**Change:** The shell reads the leading `(N)` in each quick-access session's title. A badge shows the count on the fan item (and a dot on the floating button); when a hidden session's count rises the plugin posts a local notification (`notify`, title = favorite name, body = "New activity" in the user's language). Tapping it shows that session (`siteview:notification-tap`). Page text never enters a notification, and each session is limited to one per 30 s. iOS permission is requested when the first one is due.

**Limits:** Local only: no push, so nothing arrives once iOS suspends the app; sites without a count in the title raise nothing; Android is not implemented. Non-English notification text is machine-drafted.

**Verified:** Vitest (title parsing, rise/baseline/rate-limit rules, badge lookup), Rust validation test, all JS and Rust checks, and the plugin's Swift compiles for the iOS Simulator. **Not verified:** the permission prompt, banner and tap on a simulator or device, and real sites' titles.

### feat(incognito): second quick-access set behind a biometric check

**What:** A new Incognito button sits above Usage in the fan. Pressing it asks for Face ID, Touch ID or the passcode, then swaps the quick-access favorites and the recipe switches for a separate incognito set and grays every icon in the app. Pressing it again leaves, with no check.

**Change:** Settings gains collapsed, locked "Incognito favorites" and "Incognito recipes" sections that ask for the check each time they open. The incognito set is never persisted as active, is kept out of `get_state`, and while on it records neither history nor the last page. The check is a Rust-only plugin method (`authenticate`), with no capability reachable from a site. See [UI Design](docs/wiki/ui-design.md#incognito) and [Security](docs/wiki/security.md).

**Unverified:** The real Face ID prompt and passcode fallback on a simulator or device (the Swift builds for `aarch64-apple-ios-sim`; the shell flow ran against a mocked `invoke`); native-speaker review of the new strings. Incognito does not isolate cookies.

**PR:** n/a

### fix(settings): rename "Pre-made recipes" to "Recipes"

**What:** The Settings section lists bundled recipes and the user's changed copies of them, but its name called them all pre-made.

**Change:** The section is now "Recipes" in every language (title, the assistant's "Find it in Settings" hint, and the sentences that mention it); `PremadeRecipesSection` is now `RecipesSection`. README, wiki pages and code comments follow.

**Unverified:** Native-speaker review of the 28 non-English strings; rendering in the running app.

**PR:** n/a

### feat(i18n): app-wide translations

**Change:** The shell UI is translated into 29 languages: English plus German, French, Spanish, Portuguese, Italian, Dutch, Swedish, Polish, Czech, Romanian, Greek, Russian, Ukrainian, Turkish, Arabic, Urdu, Chinese (Simplified and Traditional), Japanese, Korean, Thai, Vietnamese, Indonesian, Malay, Hindi, Bengali, Tamil and Sinhala. Settings > Language picks one or follows the device; the choice persists as `locale` in `library.json`. Arabic and Urdu lay out right to left.

**Unverified:** Native-speaker review of the translations, and on-device rendering of each script. Recipe names and option labels are not translated; see [Internationalization](docs/wiki/i18n.md).

### feat(settings): collapse only Pre-made recipes and More favorites by default

**Change:** Settings sections now start open; only the long Pre-made recipes section starts collapsed, via a new `defaultOpen` prop on `Section`. "More favorites" is a collapsible block, collapsed by default.

**Verified:** TypeScript, ESLint, Prettier, 178 frontend tests. Rendering in the running app not exercised.

**PR:** n/a

### feat(usage): slider-based limits for favorites, and a clearer Usage page

**Change:** Usage now has Activity and Limits tabs. Limits lists every favorite; tap one, pick a preset or drag a slider for "Pause the site after" and "Remind me at". Drags show a live meter against today's time and save on release; the reminder and limit can never cross, so there is no validation message. Other sites are added from suggestions or an address. Activity gains site icons, a daily average, a "Limits today" card and per-site meters. The in-page reminder and the limit-reached screen show the site icon, a live meter, time left and "Adjust limit" (opens Limits on that site); the block screen counts down to midnight. The old minutes form is removed. All new strings are in the i18n catalog (43 keys, 29 languages; the 28 non-English translations are machine-drafted and need native review), and the slider and meter lay out right to left. Limits storage, validation and native blocking are unchanged.

**Verified:** TypeScript, ESLint, Prettier and the frontend suite, including new tests for stops, reconcile, presets, status and site lists. Real `StatsSheet` and `UsageGuard` driven in a browser with mocked IPC: presets, slider drags in both directions, both switches, removal, adding a site, reminder deep link, blocking and unblocking after raising the limit.

**Unverified:** Touch dragging, slider look and the Limits tab on a physical iOS/Android device; light theme was not inspected.

### perf(web): keep quick-access sites warm after opening

**Change:** Retain one reusable session per first-six favorite across routine idle sweeps and other browsing, so favorite taps switch pages rather than reload them. The usual five-session budget expands only as needed, to at most six quick-access pages plus the visible page; favorite edits reconcile retention immediately. Memory warnings still release every hidden page. No preloading or extra speculative requests.

**Verified:** Retention regressions and a real-store smoke with mocked IPC: all six pages survive an idle sweep and 12 typed opens, favorite taps reuse the original sessions, removal immediately releases a stale page, and memory pressure releases hidden pages before a fresh reopen. Native switching latency, memory and battery costs remain unmeasured on-device.

### feat(browsing): favorites, connected assistant, site icons and daily usage controls

**Change:** Favorite stars on the current page and History, offline icons for all 18 bundled recipes, shared cached icons for custom sites/history, and collapsed-by-default Settings sections. The command bar now uses the active BYOK provider through redacted preview, validated proposals and explicit accept/reject instead of always reporting it disconnected.

**Usage:** The fan's Usage button sits above History. Configure warnings and daily limits for any site; top notices warn, while native iOS blur shields stop exhausted sessions' interaction, navigation, loads and media. Other sites remain usable; midnight and policy changes re-evaluate blocks.

**Verified:** TypeScript, ESLint, Prettier, 172 frontend tests, 172 app Rust tests plus 10 plugin tests, Clippy, production build, iOS Swift compilation and domain checks. Production-shell smoke with in-memory IPC exercised favorite stars, History icons, provider preview/send/accept, collapsed Settings, warning display, per-site blocking and policy removal. All 18 PNGs decoded at 96×96 and match their recorded hashes; the icon pipeline reuses its cache offline and a mocked redirect smoke confirmed icon services are rejected before contact.

**Unverified:** Physical-device interactions and authenticated calls to a real provider. Native media suspension and shields compiled but were not exercised on a device. Limits do not suspend arbitrary page JavaScript.

**PR:** [#23](https://github.com/skepjandi/openmedia/pull/23)

### feat(web): simple loader while a site opens

**Change:** Show a small accent spinner in the page area until the active session paints or finishes loading; errors dismiss it and ready sessions switch without it. Uses existing page events, follows the app theme, and respects reduced motion.

**Verified:** Browser smoke with the real `WebLayer` and simulated native state: opening, first paint, hidden-session events, ready-session switching, errors and open-failure recovery; light/dark themes and reduced motion. Native/on-device rendering was not checked.

### perf(startup): no empty screens, page opens at launch

**What:** Launching showed an empty screen, then the splash, then an empty screen again (about 0.5 s or more on script-rendered sites) before the page.

**Change:** The launch screen and the splash show the same logo in the same place, and the splash's logo and stylesheet ride in the first HTML, so no frame is empty. The splash now stays until the page has painted (native `painted` flag on `siteview:state`, from the page's first contentful paint) instead of leaving at the first address. Core opens the start page from `setup`, in parallel with the shell's boot (`boot.rs`, `adopt_boot_session`, optional rect on the native `open`), and resolves its host first. The shell requests `get_state` before React renders, runs its hot commands off the main thread, loads Settings, Stats and the guide as separate chunks, and fetches site options and favicons after the first page shows; the library file is no longer rewritten at every launch. On the simulator, empty frames after the app appears went from 1.4-2.9 s to 0 over three alternating runs; time to page has a wide spread and is not claimed beyond its direction. Real devices and real sites were not measured. See [Platform Support](docs/wiki/platform-support.md#startup).

### feat(stats): on-device usage stats sheet

**What:** There was no way to see how much time goes to which site or to which part of it (Shorts, Reels, Watch).

**Change:** A Stats button in the fan, directly above History, opens a sheet with Today / 7 days / 30 days, total time, per-site time with bars and, per site, time per first-path-segment area (`/watch`, `/shorts`; handles and ids are filed as Other, the root as Home). The shell counts foreground seconds (`features/stats`) and flushes batches to Rust (`record_usage`, `get_usage`, `clear_usage`), which keeps them in `usage.json` (30 days, capped, validated). Nothing leaves the device; only site names, section names and seconds are stored; "Clear stats" wipes it. See [UI Design](docs/wiki/ui-design.md#stats) and [Security](docs/wiki/security.md).

### fix(siteview): no white or black flashes, no blocked first page

**What:** Cold start, opening a page and the first launch after an install showed a blank white or black screen, up to 7 s.

**Change:** Themed launch screen and a themed backdrop under every page; a new page is shown only after it paints (fade-in); `open` no longer waits for content rule lists to compile (they attach later without a reload) and Rust converts them at launch; the splash waits for the first page. On the simulator, unthemed frames went from 1.5-8 s to none (before/after table in [Platform Support](docs/wiki/platform-support.md#verified-results)), and scroll, inertia, pull-to-refresh, long-press, keyboard, button drag and sheet scrolling were checked there; pinch, hold-slide-lift and edge-swipe back were not.
### feat(settings): rework Settings and History, unlimited favorites, star pre-made recipes

**What:** Settings and History looked flat and crowded, favorites were capped at six, and pre-made sites could not be added to favorites.

**Change:** Both pages share a new frame (large title, grouped rows with hairlines, site tiles). Settings is regrouped into Appearance, Browsing, Pre-made recipes, Favorites, AI assistant and Data and help; the Sites section is now Pre-made recipes, and each recipe has a star that adds or removes its site (`set_site_favorite`, `meta.homepage` on bundled recipes). Favorites no longer have a limit: the first six are the quick-access menu in the fan, the rest list under More favorites, and every edit saves at once. `TooManyFavorites` is removed.

**PR:** n/a

## 2026-11-07

### fix(ui): reduce app icon padding

**What:** The padded icon master left too much empty space around the logo.

**Change:** Scale the logo in `assets/icon-source.svg` from 62% to 86% of the square and regenerate the platform icons.

### feat(ui): new logo, padded app icon, draggable back button

**What:** The logo was replaced; the app icon needed more padding and the optional back button was pinned to the bottom instead of floating.

**Change:** Update `assets/logo.svg`, regenerate `assets/icon-source.svg` (logo at 62% of a 1024 square) and all platform icons, and use the new mark for the floating button and first-run guide. The back button is now draggable, snaps to the nearer edge and remembers its position (`om.back`).

### feat(app): splash screen while the shell loads

**What:** The webview showed a black screen until the JS bundle booted and app state loaded.

**Change:** `index.html` paints a themed splash (logo mark on the ink background) before any script runs; `App` fades it out once `load()` settles (`src/app/splash.ts`). Large logo with pop-in, float and expanding-ring animations; honors `prefers-color-scheme` and reduced motion. Dev builds can set `VITE_SPLASH_MIN_SECONDS` (see `.env.example`) to keep the splash visible for a minimum time; ignored in production builds.

**Verified:** TypeScript, ESLint, Prettier and 94 frontend tests pass. **Not verified:** on-device iOS/Android cold start.

### feat(settings): free and paid model recommendations for BYOK

**What:** The AI assistant settings gave no hint where to get a key or which providers have free models.

**Change:** Add a recommendations card with provider websites (OpenRouter, OpenCode Zen / Console, local Ollama or LM Studio) and an OpenCode Zen preset. Distinguish free variants, paid usage and local hosting; note that OpenCode's free-tier chat models are not available to external clients. Update the AI assistant wiki page and README.

**Verified:** TypeScript, ESLint, Prettier and all 94 frontend tests pass in the feature worktree. Browser smoke at 390px with in-memory app/AI state: recommendation text, no horizontal overflow, and selecting Zen fills its name and URL. Provider terms and URL checked against official docs; the model-list endpoint returned HTTP 200. **Not verified:** native/on-device rendering or authenticated model generation.

**PR:** [#13](https://github.com/skepjandi/openmedia/pull/13)

### feat(recipes): pre-made recipes for 13 more platforms and update-safe forks

**What:** Only five sites had pre-made recipes, and a changed recipe would have been overwritten by the next app update.

**Change:** (1) New bundled recipes, each with a `meta.homepage` so the star in Settings > Pre-made recipes adds the site to favorites, for Threads, Telegram, Douyin, Messenger, Discord, Kuaishou, LinkedIn, WhatsApp, Snapchat, Pinterest, Weibo, TikTok and Twitch (annoyances such as install sheets, sign-in pop-ups and cookie bars default ON; suggestions, comments, counters and similar default OFF). WeChat and QQ have none: their logged-out pages offer nothing to hide. (2) Forks: a changed copy of a bundled recipe is saved in `<app_data>/recipes/<id>.json` with the same id and `forkedFrom`, replaces the bundled one while it exists, and survives app updates; the recipe card says so and offers "Restore the original". New Rust commands `save_recipe_fork` (validated, origin user/ai) and `restore_recipe_original`; the recipe store is now `Recipes::load(dir)`.

**Verified:** Rust tests for fork save, replace, reload after restart, restore, refusals (bundled/imported origin, unknown id, invalid selector, oversize writes nothing), damaged fork files ignored, and the listing flags (`customized`, `originalUpdated`); every new rule matches its DOM fixtures, no `hide` rule touches a `data-keep` element, and every homepage belongs to its own recipe (existing tests). Selectors were counted on the real logged-out pages in headless Chromium with an iPhone user agent, except LinkedIn, whose counts come from server-rendered HTML fetched with curl. **Not verified:** any logged-in selector; WebKit rendering and the switches on a simulator or device; `save_recipe_fork` has no UI caller yet (the assistant's accept step will call it); the Restore button was not rendered; Kuaishou and Douyin were reached only from a non-China network; TikTok's cookie rule, Twitch's ad slot and Discord's recipe are thin or best-effort.

**PR:** n/a

### fix(siteview): sign-in popups and a Safari user agent

**What:** On the iPhone 17 Pro Max simulator, Reddit's Continue with Google did nothing, and Continue with Apple's popup was loaded over the page or dropped.

**Change:** Pages that call `window.open` (Google and Apple sign-in) now get a real popup view above the site view, sharing its data store, closed when the page closes it; link clicks with `target=_blank` still load in the page. `javaScriptCanOpenWindowsAutomatically` is on. The site view and popups report a Mobile Safari user agent (with a `Safari` token) instead of WebKit's default, which Google treats as an embedded browser.

**Verified:** on the simulator, Reddit's Log In sheet: Continue with Apple opened its popup (`createWebView` logged), Continue with Google opened "Choose an account" with the already signed-in Google account, and choosing it logged Reddit in (header shows the account and notifications). Reddit's Open App button was gone in the same build. **Not verified:** other sign-in flows, that the new user agent changes nothing on Instagram, Facebook and X, a physical device.

**PR:** n/a

### feat(recipes): per-site options for the default favorites, bottom margin, favorites only in Settings

**What:** The five default sites could only be customized by editing code, Reddit's prompt removal could not be turned off, and the command bar could add to the favorites while browsing.

**Change:** Recipes gain `options` (named switches) and a per-rule `option`; annoyances default on, content off (tested). Bundled recipes for Instagram, Facebook, X (Twitter), Reddit and YouTube, one switch per thing worth hiding (Reels, Shorts, Stories, suggested posts, all posts, app prompts, sign-in pop-ups, Premium upsells, promoted posts, Grok, comments, related videos and more). Settings gets a Sites section with a card per site, a shared Bottom margin slider and a per-site override. Choices persist as overrides in `library.json` (no migration). `set_site_option` recompiles the script and the new plugin command `set_document_start_script` swaps it and reloads; it is Rust-only, not granted to the shell. The bottom margin shrinks the native view; Rust resolves which site a URL belongs to. The command bar's "add this page to favorites" button is removed. New wiki page `site-playbooks.md` records what every selector matched (`LIVE`, `SOURCE` or `INFERRED`), pitfalls, what CSS cannot do, and selector-writing rules for the in-app assistant.

**Verified:** Rust tests for option defaults, saved choices, per-site script compilation, matcher-based site lookup, margin bounds and persistence, and old library files loading; DOM fixtures for every rule, plus a check that no `hide` rule touches elements a fixture marks `data-keep`. Selectors were run against the real logged-out pages with an iPhone user agent in Chromium. The Swift plugin compiles for the iOS Simulator SDK. **Not verified:** any logged-in selector (Instagram feed, Stories and suggested posts; Facebook Stories; X premium, promoted and Grok rules; YouTube promos and ads); WebKit rendering; the switch, reload and margin on a device or simulator.
### feat(siteview): live sessions, domain pinning with a popup browser, and history

**What:** Opening a site closed the one before it, and going back to it reloaded it. A page could navigate away from its own domain. Favorites in the fan had solid white tiles.

**Change:** Every opened site is now a session, its own native view kept alive under the visible one. A favorite switches to its live session without reloading; a typed address always opens a new session, so a favorite's is never replaced. The shell closes hidden sessions that sit idle for 20 minutes, beyond a cap of 5 (typed before favorite, oldest first), or all of them on an OS memory warning. A session is pinned to its registrable domain: outside links, `target=_blank` and `window.open` open in an `SFSafariViewController` popup and the session stays put (redirects during the first load may still move the domain, e.g. `twitter.com` to `x.com`). New History button in the fan, directly above settings, lists typed addresses (newest first, up to 100); Settings has a confirmed "Clear history", which also forgets the last page. Library format v4 adds `history` and reads v2 and v3 files. Fan items now use the button's clear glass. Plugin API: `open` takes a `session`, new `activate` and `close(session)`, state events carry `session` and `scope`, new `siteview:closed` and `siteview:memory` events. [Security](docs/wiki/security.md#sessions-and-the-popup-browser), [UI Design](docs/wiki/ui-design.md#sessions) and [Platform Support](docs/wiki/platform-support.md) are updated.

**Verified:** unit tests for the session policy, history, fan geometry and the v3 to v4 migration; `scripts/test-domain-scope.sh` for the Swift domain rules. On a throwaway iOS 26.5 simulator against a local request-logging server: a live favorite and a live history entry switched with no new request; an external link and a `target=_blank` link opened the popup without moving the session; a closed (evicted) history entry reloaded; a posted memory warning (temporary hook, removed) closed hidden sessions; Clear history left `history: []` and `lastUrl: null` with favorites intact. **Not verified:** a physical device, the real Simulator memory-warning menu, the 20-minute idle sweep end to end, a dying web content process, and CPU. iOS gives this app no per-page CPU or memory figure [INFERENCE], so "too heavy" is bounded by idle time, count and memory warnings, not measured. Cross-domain sign-in (for example Google) now happens in the popup and cannot hand its cookies back to the session.

**PR:** n/a

### docs: MPL-2.0 license and open-source community files

Area: `docs`. Adds `LICENSE` (MPL-2.0), `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, issue/PR templates, Dependabot config, and license metadata in `package.json` and `Cargo.toml`.

### feat(shell): optional floating back button

**Change:** Some sites have no back control. Settings gets a "Back button" switch (default off, persisted as `backButton` in `library.json`; older files load with it off). When on, a floating button appears on the edge opposite the main button whenever the page `canGoBack`, and calls the existing `go_back` siteview command. New `set_back_button` app command; no native or capability changes.

**Verified:** `cargo test library` (default off, persistence), `ts:check`, `lint`, `format:check`, `vitest`. Not verified: on-device appearance and touch pass-through of the new hit region.

**PR:** n/a

### feat(shell): button-edge hold ring and YouTube favorite

**Change:** Keep the progress ring on the floating button's border instead of outside it, and remove the inward jump during a hold. Update the onboarding illustration to match. Add YouTube as the fifth default favorite; library v3 upgrades v2 files with the original four defaults without changing their IDs, and leaves customized lists and later removals alone.

**Verified:** browser geometry checks: the ring and button bounds match at rest (64 px) and during hold (83.2 px), without shifting the button's center. On the iOS 26.5 simulator, a native long press opened the fan and tapping YouTube navigated to `https://m.youtube.com/`. Physical-device appearance remains unverified.

**PR:** n/a

### feat(siteview): ad and tracker blocking from bundled EasyList and EasyPrivacy

**What:** Pages loaded every ad and tracker the site served.

**Change:** Add Brave's `adblock` crate (MPL-2.0) to convert `blocklists/easylist.txt` and `easyprivacy.txt` (compiled into the binary; no downloads) to WebKit content rule lists. `src-tauri/src/ad_block.rs` writes the JSON once per list version to the app cache; `tauri-plugin-siteview` looks each list up in `WKContentRuleListStore` by id, compiles it only on a miss, attaches it to the site view and removes stale ones. `open_site` passes the lists; the new `set_ad_block` command (and a Settings switch, default on) swaps them on the open page and reloads. Bare `if-domain` entries from the converter get a `*` prefix because WebKit matches them against the exact host only. A failure to build or compile the lists opens the page unblocked and shows a banner. See [Ad Blocking](docs/wiki/ad-blocking.md).

**Verified:** on the iOS 26.5 simulator against a local fixture page: Google Analytics and AdSense scripts blocked, the page's own script loaded, an `#ad_banner` element hidden; the switch off then on reloaded the page loaded-then-blocked (driven by timers in a temporary patch, not by tapping the switch); a changed list replaced the stored one; a list WebKit rejected left the page loading, the other list blocking, and a banner shown. **Not verified:** a physical device, real sites' look and breakage, cold-compile time on a device. Not built: Android, desktop, a per-site allowlist.

**PR:** n/a

### feat(shell): calmer button, favicons, themes, pull-to-refresh, and BYOK provider settings

**What:** The icon and button logo were small, the hold animation was too flashy, a thumb hid the ring, the fan had no site icons, a black bar sat under the page, settings had a confusing icon and no theme, API key or onboarding reset, and the page could not be pulled to refresh.

**Change:** Crop the logo to its artwork for the app icon and the button (the SVG's own `viewBox` had wide margins). The button is 64 px, translucent, with a 40 px logo; holding grows it about 30% and fills a ring outside it (shifted inward at the edge); the halo and hue animation are gone. The fan shows each site's icon, fetched natively from the site itself and cached by host. Remove the bar under the page. Settings is now four sections: Appearance (System, Light, Dark; also sets the site view's color scheme), Favorites, AI assistant, and Guide (Reset onboarding), with a sliders icon. Add native pull-to-refresh. Add BYOK groundwork: provider list with presets (Anthropic, OpenAI, Gemini, OpenRouter, custom), keys written to the Keychain through Rust (`SecretStore` trait over `keyring`) and never returned to the shell, and a connection test that lists models over `reqwest` with no redirects and fixed error messages. Dev builds use line-tables-only debuginfo to keep `target/` small.

**Verified:** on the iOS 26.5 simulator, by eye and through a temporary harness: favicons for three of four sites, a key saved to and removed from the Keychain with no key in the provider JSON or the error, theme and onboarding reset persisting, light and dark settings rendering, the ring staying on screen, and a Reddit video playing inline. **Not verified:** pull-to-refresh, a real provider accepting a key, Instagram's icon, a real device.

**PR:** [#1](https://github.com/skepjandi/openmedia/pull/1)

### feat(shell): logo, hold animation, onboarding, and a Reddit app-prompt recipe

**What:** The button was a plain dot, holding gave no feedback, there was no guide, and Reddit's "Open App" prompts got in the way in the web view.

**Change:** Use `assets/logo.svg` for the app icon (new square master `assets/icon-source.svg`, icons regenerated) and for the floating button, and move the palette to the logo's cyan. Holding fills a ring and pulses a halo whose hue drifts. Add a four-step first-run guide, replayable from Settings (`onboarded` in `library.json`). Add the first slice of the recipe engine in Rust (schema subset, selector and declaration validation, URL matching, CSS compile, one document-start script) and a bundled `reddit.no-app-nag` recipe with a DOM fixture test; the shell now opens pages through the async `open_site` command, and the plugin's `open` is no longer granted to it. Enable inline video playback. Verified on the iOS 26.5 simulator by eye: the Open App button is gone on live Reddit, the logo and hold animation render, and onboarding renders. Not verified: the 30-second blocking modal, inline video, a real device.

**Fix:** the first build of `open_site` was synchronous, which deadlocked the app on the main thread (black screen, no errors). It is `async` now and the rule is in the development guide.

**PR:** n/a

### feat(shell): floating-button UI over a native site view

**What:** The first UI was a home list plus a browser screen with a toolbar; the page was never the whole screen.

**Change:** Replace it with one full-screen page and a draggable, edge-snapping floating button. Tap opens a command bar (addresses; the AI prompt is not connected yet), hold fans out favorites (Instagram, Facebook, Twitter, Reddit by default) with settings set apart, and settings edits the favorites. The native site view now sits below a transparent shell with a native `TouchRouter` and shell-reported interactive regions. Library v2 keeps one hidden profile, favorites and the last page; profiles UI, home/tabs and the Android Kotlin code are removed. Fixes a React crash from an unstable Zustand selector and an invalid `Info.plist` left by an earlier cleanup. Verified on the iOS 26.5 simulator with synthetic pointer events and a native hit-test log; not with a real finger or device.

**PR:** n/a

### feat(shell): iOS-first app foundation

**What:** The repository had docs only.

**Change:** Add the Tauri v2 + React/TS app, a Rust library for profiles and saved sites (`library.json`, atomic writes), the in-repo `tauri-plugin-siteview` (iOS `WKWebView` host with per-profile data stores, state events, http/https-only navigation, a write-only page bridge; Android Kotlin source included but never run), a home view and a browser view, ESLint/Prettier/Vitest/clippy tooling, and `ci.yml`. Verified on the iOS 26.5 simulator against a local fixture only. Desktop site views and Android verification are deferred; iOS 17 is the minimum.

**PR:** n/a

### docs(wiki): mobile-first priorities and corrections

**What:** The wiki ranked macOS as a first platform, overstated the SocialLite comparison, and left the bridge decision open.

**Change:** Make iOS and Android first-class and defer desktop, hedge the SocialLite mechanism claim, label unverified prior-art and advisory claims, record the iOS verification results, and settle the mobile bridge, iOS 17 minimum, and Android profile-isolation requirement.

**PR:** n/a

### docs: bootstrap agent rules, changelog, wiki, and roadmap

**What:** The repository had no contributor guidance, no documentation surface, and a generic Node `.gitignore`.

**Change:** Add `AGENTS.md` (wiki-first, worktree-only, architecture invariants for a no-backend BYOK app), this changelog, the `docs/wiki/` source tree with its sync workflow, and a phased roadmap. Extend `.gitignore` for Tauri/Rust, iOS/Android, signing material, and agent worktrees.

**PR:** n/a (initial bootstrap)

### docs: add logo and README

**What:** The project had no brand mark or README content.

**Change:** Add `assets/logo.svg`, reference it from `README.md` and the wiki index (absolute raw URL there, since relative paths do not resolve in the flattened GitHub Wiki), and plan icon generation in Phase 1.

**PR:** n/a
