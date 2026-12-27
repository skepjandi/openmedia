# Recipe Library and Sharing

> **Status: Implemented; not run on a device, and the GitHub login, pull request and production database not verified.** Implementation: `src-tauri/src/recipes/bundled.rs`, `src-tauri/src/share/` and `src/features/feedback/` in the app, [`openmedia-worker`](https://github.com/skepjandi/openmedia-worker) for the GitHub login, the pull request and the counts, votes and reviews.

**The recipe library and GitHub sharing.** Every recipe the project ships is inside the app. A user who made a recipe and wants it in the app for everyone proposes it as a **pull request** on the OpenMedia repository, through a GitHub login handled by the Worker. Maintainers review and merge it; it ships in the next release.

The person receiving a recipe gets a recipe with `origin: imported`, reviewed rule by rule before anything applies.

A Stylus UserCSS file is a separate way in. The Recipes screen converts it on the device into a recipe with `origin: user` (not `imported`), and the user saves it. Nothing is shared or downloaded. See [UserCSS import](./recipe-format.md#usercss-import).

## The library

- **Where recipes live.** `recipes/official/*.json` (maintainers; ids `market.official.<site>`) and `recipes/community/*.json` (merged pull requests; ids `market.<slug>`) are compiled into the binary by `build.rs`. The `market.` prefix is a legacy: it is kept so recipes installed by earlier versions, and the switches saved against their ids, keep working.
- **Adding.** *Add* copies a bundled recipe into `<app_data>/recipes/` (the same local files as the user's own recipes) after the usual validation. A fresh install has none added; first-run onboarding offers the official recipes for the platform and the quick-access favorites made from them. *Update* appears when the bundled version is higher than the added one, which happens after an app update. Removing deletes the local copy.
- **Tags.** Platform tags (`mobile`, `desktop`) are inside the recipe. `official` / `community` come from the directory, `hub` from the recipe having hub tabs. **Subject categories** (`ai`, `archive`, `education`, `games`, `music`, `news`, `podcasts`, `productivity`, `radio`, `reference`, `search`, `shopping`, `social`, `tech`, `travel`, `video`) come from `recipes/categories.json`, which maps each bundled recipe id to one to three of them; a test requires an entry for every bundled recipe and refuses unknown or stale ones. The list shows platform tags, then categories, then the origin tag, then `hub`. The library's *Filters* button opens a popup with a section per kind (source, platform, type, status, category), a live count on each chip, and *Clear all*; chips of one kind widen the match, kinds narrow each other. **Status** (*Not added*, *Added*, *Update available*) is not a tag: the shell derives it from what is installed, so Rust never sends it. A tag is a label, not a trust level.
- **Discover.** *Popular* lists what was downloaded at least 10 times, most downloaded first, then the maintainers' own picks. *Top rated* lists what at least 5 people voted on and at least 70% like, ordered by the lower end of the 95% Wilson interval, so 95 of 100 ranks above 5 of 5 (`src/features/feedback/ranking.ts`). `recipes/discover.json` holds the maintainers' lists: `popular` is an ordered editorial ranking, which is all there is offline and in the first-run guide, and `new` is a short selection of recent additions worth surfacing. Rust sends each library item its `popularRank` and `isNew`, and a test refuses ids that are not bundled recipes or duplicate entries. The shell turns these and the counts into the `popular`, `topRated` and `new` chips (a *Discover* section in the Filters popup, with live counts) and, when not searching or filtering by those chips, shows *Popular*, *Top rated* and *New* shelves above the list for recipes not yet added. *See all* applies the matching filter; *Popular* and *Top rated* also order the list. The collector library has the same *Popular* and *Top rated* chips, once a collector qualifies. Recent picks carry a *New* badge.
- **Parsed as imported.** Every bundled file goes through the shared-recipe path, which forces `origin: imported`. Files in `recipes/official/` and `recipes/community/` are exempt from the [Script Policy](./script-policy.md) (the maintainers review every one in the pull request), so a script there gets only the size and shape checks and may click, navigate within the site and watch the page; only an official file may also carry `sponsorBlock` and `dislikeCount`. The exemption follows the directory, never a claim in the file, and a recipe about to be shared or imported from anywhere else is still held to the policy. A bundled file that fails to parse fails `cargo test`; at runtime it is skipped.
- **Nothing is downloaded.** A recipe or collector changes only when the app does, and both libraries work offline. The only thing read from a server is what people made of them (next section).

## Counts, votes and reviews

Both libraries show, for each bundled recipe and collector, how often it was downloaded, how many people like and dislike it, and written reviews, so people can choose well. The Worker keeps them in its D1 database (`openmedia-library`); they never change what ships or what a recipe may do.

| What | Needs a sign-in | What the Worker gets |
|---|---|---|
| Opening a library | no | One request for the totals of every item (kept for 5 minutes). It names no item |
| *Add* | no | An empty request that names the item. Only the first add on a device that does not have it, never an update, a first-run pick or anything added for Incognito, and not while *Count my downloads* (Settings, Data and help; on by default) is off |
| *Show reviews* | no | A request that names the item, only when tapped |
| Like, dislike, review, report | GitHub | The vote, text or report, with the remember token |

- **Sign-in.** The same GitHub login as sharing (`POST /v1/signins`, then the same browser page and polling), without a pull request. An account has to be 7 days old. One vote and one review per account and item; each can be changed or taken back.
- **What is public.** A review, with its author's GitHub login and vote. A vote without a review shows only in the totals. The screen says so before the sign-in and in the review form.
- **Rules for a review.** 3 to 500 plain characters on one line, no links, no invisible direction characters.
- **Moderation.** Anyone signed in can report a review of someone else. Three different accounts hide it from everyone but its author, and editing or deleting it does not bring it back. Maintainers take reviews down, restore them and bar accounts with SQL (see the Worker's README).
- **Only real items.** The Worker lists the recipe and collector files on the default branch once an hour; an id that is not among them cannot be counted, voted on or reviewed. Rust refuses to send, and drops from every answer, an id that does not ship in this build.
- **Counts are approximate.** Nothing ties a download to a person, so removing and adding again counts twice, and a per-network rate limit is the only brake on someone inflating a number.
- **Incognito.** The totals and reviews can be read; the account is not used and nothing is counted.
- **Code.** `src-tauri/src/share/feedback.rs` (every request, checks on every answer, stable `feedback-…` error codes), `src/features/feedback/` (store, ranking, the line in a row and the panel on an item's page). Builds without `OPENMEDIA_SHARE_URL` show none of it.

## Coverage and candidate evaluation

Run `yarn catalog:coverage` to print the current bundled catalog inventory and gaps. It reads official and community recipe/collector JSON files, recipe categories from `recipes/categories.json`, and the library's category/platform dimensions from `src/features/library/logic.ts`; it does not maintain catalog counts. Collector tags are reported separately from recipe categories. Collectors do not declare mobile/desktop support, so the report leaves their platform coverage unknown rather than assuming it.

Demand for something new is collected only from people who choose to submit a public GitHub issue/request. We do not use browsing history, site visits, analytics, or any other telemetry to discover it; download counts say only how often what already ships was added. Requesters should avoid sharing private account or browsing details; maintainers consider requests manually, combining duplicates and weighing repeated explicit requests, category/platform gaps, likely usefulness, evidence of a stable public interface, maintenance cost, and site terms/safety. Requests are not promises or a ranked usage dataset.

For a candidate, maintainers record the concrete user benefit and pages/flows it will affect, inspect the site's terms and behavior, and reject scopes that bypass a paywall, login, access control, or site restrictions. Prefer robust, user-controlled adjustments to public page UI; no new backend or telemetry. An official recipe must have scrubbed, deterministic DOM fixtures for its relevant states, pass the existing recipe and fixture checks, and be tried on each target platform before claiming support. Review the selectors, defaults, off-switches, and whether unrelated pages remain unchanged; ship only through a reviewed PR.

## Sharing a recipe

### What the person sees

Written for people who have never used GitHub: one thing per screen, no technical words.

1. **Share your recipe with everyone.** Pick one of your own recipes, describe it in a few words, tap *Continue with GitHub*. Three plain lines sit under the button: you need a free GitHub account; your recipe and your GitHub username are sent to the OpenMedia team; everyone gets it in an update after the team has reviewed and approved it.
2. **Sign in.** The browser opens GitHub. The person signs in and approves, then comes back. The app says what to do and has a *Cancel* button.
3. **Sending.** A short *Sending your recipe...*.
4. **Done.** *Thank you! Your recipe will be available in the next update after review and approval.* A quiet *See it on GitHub* link and a *Done* button.
5. **If something is wrong** one friendly sentence and *Try again*: the GitHub account is too new (try again in a few days), too many shares today (try tomorrow), the recipe uses something that cannot be shared yet (and what), no connection, or a generic failure.

There is no name, id or version to type: the app derives a unique id from the recipe name, so every share is a new recipe and can never overwrite an existing one.

### How it works

```mermaid
sequenceDiagram
  participant U as User
  participant A as App (Rust)
  participant W as Worker
  participant G as GitHub
  U->>A: Continue with GitHub (summary)
  A->>A: validate as imported (script policy)
  A->>W: POST /v1/shares {recipe, summary}
  W-->>A: id, pollToken, loginUrl
  A->>U: opens loginUrl in the system browser
  U->>G: signs in, approves read:user
  G->>W: /v1/github/callback?code&state
  W->>G: user lookup; branch, file and pull request via the GitHub App
  A->>W: GET /v1/shares/{id} (pollToken)
  W-->>A: done, prUrl
  A->>U: link to the pull request
```

- **The app** derives the id (`market.<name>-<4 random characters>`), checks the recipe first, exactly as the library and the Worker will (including the script policy), so a refused recipe never leaves the device. It sends the recipe and a one-line summary and keeps the poll token in memory only. The shell never sees the token, the login address or any GitHub token. Sharing has no Pro gate.
- **The Worker** validates again, then sends the user to GitHub with the scope `read:user` only: the login proves who the person is, it gives the Worker no write access to anything of theirs. After the callback it discards the user's token and creates the pull request with its own GitHub App installation token: branch `recipe/<slug>-<version>-<random>`, file `recipes/community/<slug>.json`, commit credited to the user with a `Co-authored-by` trailer, and a pull request whose body names `@login`, the summary, the sites it covers, whether it contains scripts and a reviewer checklist.
- **Limits.** The GitHub account has to be at least 7 days old; 5 shares per account per rolling day; a per-address rate limit; sessions expire after 15 minutes. The Worker also refuses to touch an existing community file unless the version is higher. `market.official.*` ids are refused.
- **Review.** A person reads the pull request. Continuous integration runs the recipe validation (`.github/workflows/recipes.yml`). Reviewers check what a checklist can: that it does what the summary says, hosts and selectors are reasonable, no security UI is hidden, scripts are within the policy and make sense.

### Privacy

What the libraries send is listed under [Counts, votes and reviews](#counts-votes-and-reviews): a download stores nothing but a higher number; votes, reviews and reports are stored with the GitHub numeric id (a review also with the login) until the person takes them back.

For sharing, the app contacts the Worker only when the user taps *Share on GitHub*; the Worker sees the recipe the user chose to share, their GitHub login, numeric id and account creation date, and the connection. It stores the pending session (the recipe, hashed tokens, the result) for at most 15 minutes and a counter row (GitHub id, time) for 2 days. After a first sign-in it also keeps, for 90 days or until the user taps *Sign out*, the SHA-256 of a random remember token plus the GitHub login, numeric id and account creation date. The app keeps the token (with the login, to show who is signed in) in the OS secure store and sends it as `X-Remember-Token`; the Worker then shares, votes and reviews as that account without opening the browser. It never stores a GitHub token. It stores no IP address and does not use Workers Logs. GitHub sees the login and the pull request like any other. Nothing about a share reaches the Worker unless the user shares.

## Threat model

| Threat | Control |
|---|---|
| A malicious or careless recipe is merged | Human review of a public pull request, which is the control for every bundled script (official and community files are exempt from the script policy; the policy and the Worker scan still gate what is shared before the pull request opens); the app shows every rule and script before a recipe is added; a bad recipe is removed by the next release, and the bundled version is what Update offers |
| A script steals data | The [Script Policy](./script-policy.md) has no way to send data anywhere; nothing runs before the user adds the recipe; local scripts the user's own assistant writes are shown with their powers first |
| Abuse of the share endpoint (spam pull requests) | GitHub login, 7-day account age, 5 per account per day, per-address rate limit, size cap, 15-minute sessions, maintainers can close pull requests and block accounts on GitHub |
| Fake votes, reviews or counts | One vote and one review per GitHub account of at least 7 days, per-network rate limits, only ids that exist in the repository; ratings need 5 votes and popularity 10 downloads before they rank anything. Counts can still be inflated and are only a hint |
| An abusive review | Plain text without links, shown as text (never as markup); reports hide it after three accounts; maintainers remove it and bar the account; the app checks length, characters and login again before showing it |
| The Worker is compromised | It could show wrong counts and reviews, never change a recipe. It holds a GitHub App key that can write only to the one repository and cannot merge into a protected branch; merged content is still reviewed by a person and re-validated by the app; it never has a user write token and never holds one after the callback; no secret reaches the app |
| A page or the shell talks to the Worker | Only Rust calls it. The commands are shell-only app commands, none takes a URL or token from the shell, and the Worker address is a build constant (`OPENMEDIA_SHARE_URL`) |
| Someone submits under another person's name | The pull request names the authenticated GitHub login and credits that login in the commit trailer; `meta.author` in the file is free text the reviewer sees |
| A recipe overwrites an official one | `market.official.*` ids are refused by the app, the Worker and the bundled loader (and by CI for `recipes/community`) |

## Store policy

Recipes are no longer downloaded from a server at runtime: they are part of the release the store reviews, like any other app content, and a contributed recipe reaches the app only through a reviewed pull request and an app release, so no code is downloaded (Apple 2.5.2). Reviews are user-generated content shown at runtime, so Apple 1.2 and Google Play's UGC policy apply: links are refused, every review can be reported, reports hide it, and maintainers can remove reviews and bar accounts. The store privacy forms have to declare them (see [Store Builds](./store-builds.md)). Scripts in bundled recipes are still code that changes the behaviour of web pages the user visits: they run in the site web view, pass the [Script Policy](./script-policy.md), and ship inside the signed binary. [INFERENCE] This is the posture of an app that ships built-in site customizations; it has not been through store review.

## Keeping recipes fresh

A fixture shows that a rule reaches the structure it was written for; it cannot show that the live site still serves it. Sites change without notice, so the project keeps three separate records and checks each only for what it can prove.

**What the tests prove (offline, deterministic, no network).**

| Rule type | Evidence in the repository |
|-----------|----------------------------|
| `hide`, `css` | Every rule matches something in `recipes/fixtures/<site>/`, and nothing a fixture marks `data-keep` (or an ancestor) is hidden (`recipes::tests`). Those read only the `css` part of a target; the rules that also match text run through the page runtime on the captured signed-in fixtures in `src/shared/officialTargetRules.test.ts`, which checks the exact blocks they hide. |
| `redirect` | An address-only fixture (`<meta name="openmedia-fixture-url">`, empty body) that the rule fires on. A fixture with an empty body must declare an address its recipe covers (`recipes::fixture_audit`); the one-line `following-*.html` fixtures are exactly that, not empty by mistake. |
| `prune` | Scrubbed API responses in `recipes/fixtures-json/<site>/`: each rule must remove something and nothing marked `dataKeep`. The runtime is then run on the rules **as Rust compiles them** (`recipes/fixtures-compiled/youtube.json`, pinned to the compiler by `recipes::fixture_audit`) against those responses, over mocked `fetch` and `XMLHttpRequest`: other URLs and origins untouched, option off returns the original response (`src/shared/pruneRuntime.test.ts`). |
| `sponsorBlock`, `dislikeCount` | The same compiled rules run against the crowd runtime with the two services answered by the test: only the two hosts, hash prefix or id, no cookies or referrer, only the listed categories, nothing sent from a page without a video id or a frame, everything removed when the option goes off (`src/shared/crowdData.test.ts`). Option on/off delivery is checked in Rust (`recipes::fixture_audit`). |
| `blockList` | `recipes::fixture_audit` checks the official YouTube rule's synthetic item/key selectors; `src/shared/targetRuntime.test.ts` verifies blocked keys hide and allowed keys win. The fixture uses synthetic account names and does not verify current live selectors. |
| `script` | `src/shared/officialScriptRules.test.ts` runs each official script on its fixture or a stubbed location: the Following redirect (Facebook, Instagram) with its three-tries-in-five-seconds limit, the Following tab (X), hiding the posts labelled Suggested (LinkedIn), and the YouTube and YouTube Music Keep playing option (the player's activity ping every five minutes, and one click on the site's own confirm control for its "Video paused. Continue watching?" prompt, on synthetic `desktop-paused-dialog.html` fixtures); in a frame nothing runs, and the option switching off stops it and undoes what it changed. A script that calls `fetch` fails these tests. |

**Fixture provenance.** A fixture says in its header comment or title when it is *synthetic*, *hand-written* or a *reconstruction*; those show a selector is well-formed and leaves protected content alone, not that the site serves the element. `recipes::fixture_audit::rules_reached_only_by_reconstructed_fixtures_do_not_grow` keeps a per-recipe count of hide and css rules that only such a fixture reaches (Miruro, Movy, YouTube Music and Apple Music lead it). The count may fall but not rise: a new rule needs a captured, scrubbed fixture, or a deliberate entry in that table. Small files are not a defect by themselves: the review of the fixtures under 700 bytes found the address-only ones above, the generic synthetic stand-ins for the sites whose `meta.notes` record live checks but whose DOM was not captured, and a few trimmed captures that keep only the element a rule targets.

**`lastVerified`.** `meta.lastVerified` is a promise that a person opened the real site, logged out, and checked the selectors on the date given. Update it only when that happened; a fixture or a test run is not a verification. `yarn recipes:freshness` lists every bundled recipe whose date is older than 90 days (`--max-days N`), missing, malformed or in the future; it is offline, read-only and exits 0 unless `--strict` is given. A monthly workflow (`.github/workflows/recipe-freshness.yml`) runs it and shows the findings as workflow warnings and a job summary. It never opens an issue and never opens a site: an old date is a prompt to look, not proof of breakage.

**Review procedure (a maintainer, by hand, when the list is not empty or a user reports breakage).**

1. Open the page the recipe targets in a normal browser or the app, logged out, once per user agent the recipe has fixtures for (desktop and phone). One page load per address; do not script repeated loads.
2. Check that the page is the page. A block page, captcha, "verify you are human", consent wall, regional redirect, or a login wall is *not a failure of the recipe*: note it in `meta.notes` as "not verifiable" and leave `lastVerified` alone. Do not use credentials, accounts, proxies, header spoofing or any other way around bot detection.
3. Count each selector's matches. Content that varies by experiment bucket, region, time or login state (carousels, promos, A/B layouts) can legitimately be absent once; treat a rule as broken only when it matches nothing on the expected page in two loads on different days, and fix it by capturing a new scrubbed fixture first, then the selector.
4. Update the fixtures (scrub names, handles, messages, tokens and cookies), `meta.notes` (what was seen, what was not), `version`, then `lastVerified`.

Automated live-site checks are deliberately not part of CI or the monthly workflow: they would need to reach sites without a person (rate limits, terms of use, anti-bot walls that look like failures), and a flaky red check on someone else's redesign would teach maintainers to ignore it.

## Not in scope

Runtime download of recipes or updates outside an app release, accounts of our own, payments for recipes, replies to reviews, a moderation API. If recipe updates ever need to ship faster than the app, that is a new mechanism to design, not a catalog.

## See also

[Recipe Format](./recipe-format.md) · [Script Policy](./script-policy.md) · [Security](./security.md) · [Roadmap](./roadmap.md)
