# AI Assistant (BYOK)

> **Status: Implemented.** The BYOK assistant supports page-scoped recipe changes and explicit hub generation from the bundled recipes. Hub generation uses read-only recipe tools, returns a preview, and saves only on explicit acceptance. Provider adapters and hub logic live under `src-tauri/src/ai/`; Tauri command adapters live in `src-tauri/src/commands.rs`; the shell flow lives under `src/features/ai/`.

The user brings their own API key. For a page request, the assistant proposes a validated recipe patch for the page they are looking at. For a hub request, it searches the bundled recipes and proposes a multi-site launcher. With no key configured, installed recipes, the picker and manual editing still work.

## Implemented: provider settings

Settings has an "AI assistant" section modelled on GitNotes' provider list: several providers, one active.

- A provider is a name, a kind (`anthropic`, `openAiCompatible` or `chatGptPlan`), a base URL and an optional model. Presets come from Rust (`ai_presets`) and fill the form: Anthropic, OpenAI, OpenRouter (sign-in), Hugging Face (sign-in), Google Gemini, OpenCode Zen, Groq, Mistral, DeepSeek, xAI, Together AI, Fireworks AI, Perplexity, Cerebras, Ollama and LM Studio. A Custom entry covers anything else that speaks the OpenAI API. Presets are starting points; every field stays editable. Gemini, OpenRouter, OpenCode Zen, Ollama and LM Studio are `openAiCompatible`, not separate adapters.
- The key is entered once and goes to the Keychain through Rust; see [Security: key storage](./security.md#key-storage). The shell only learns whether a key exists.
- **Sign in** (OpenRouter, Hugging Face): the button opens the provider's page in the browser. Rust listens on a loopback port for the return, checks the PKCE verifier and `state`, exchanges the code, and saves the returned key in the Keychain through the same path as a typed key. The shell learns only that the provider is connected. Sign-in is refused when the provider's base URL no longer matches its preset. Hugging Face needs a client ID compiled into the build (`OPENMEDIA_HF_CLIENT_ID`); without it the button is refused and an API key still works. Hugging Face tokens are not refreshed: sign in again when requests are refused.
- **Sign in with ChatGPT** (`chatGptPlan`; `ai/oauth/siwc.rs`, `ai/login_commands.rs`): the button opens `auth.openai.com` in the browser with PKCE and `state`, and Rust receives the return on its loopback callback. Rust verifies the ID token against the issuer's JWKS (RS256) and requires the `chatgpt.tokens.use.direct` scope. The access and refresh tokens are saved as one session in the Keychain under `ai-oauth:chatgpt`. The access token is refreshed within 60 seconds of expiry. A refresh the server rejects as dead clears the session; a transient failure keeps it. Requests go only to the ChatGPT API address (`https://api.openai.com/v1`) through `ai/openai_responses.rs`, never to a base URL the user typed. Sign out revokes the refresh token on a best-effort basis and deletes the session. The button appears only when `ai_chatgpt_status` reports `available`: always on Windows and Linux, and on iOS, Android and macOS only in builds made with `OPENMEDIA_SIWC_STORE_APPROVED=1`. The client ID is `dynamic_agent_client`, not verified against live OpenAI.
- Not offered: GitHub Copilot (its known device flow reuses GitHub's first-party client ID).
- "Test connection" saves the provider, then asks it for its model list from Rust (`GET {base}/v1/models` with `x-api-key` for Anthropic, `GET {base}/models` with a bearer token for the rest). Success proves the key and fills a model picker; failures show a fixed message ("The provider rejected the key.", rate limit, unreachable) and never a response body.
- Limits: 8 providers, names up to 30 characters, models up to 100.
- The command bar uses the active provider for requests; see [Implemented: shell flow](#implemented-shell-flow).

## Implemented: core modules

All in `src-tauri/src/ai/`; the orchestration that strings them together (prepare, send, accept) calls this API.

| Module | Public API |
|--------|-----------|
| `snapshot.rs` | `SNAPSHOT_SCRIPT` (JS expression, `snapshot.js`), `parse_snapshot(&str) -> Result<Snapshot>`, `Snapshot::to_text()`, `count_script(&[String])`, `preview_script(css)`, `clear_preview_script()` |
| `redact.rs` | `redact(&mut Snapshot)`, `scrub_text`, `scrub_path`, `MAX_SNAPSHOT_BYTES` (40 KB) |
| `rewrite.rs` | `Rewrites::{prepare, pending, complete, write_plan, finish, discard}`, `read_script`, `write_script`, `parse_target`, `parse_write`, `send`, `schema`, `WriteOutcome` (`Written`, `Moved`, `Changed`, `Unsupported`) |
| `prompt.rs` | `build(&PromptInput) -> Prompt { system, user, version }`, `estimate_tokens`, `payload_preview`, `selector_rules()`, `site_section(host)`, `RepairNote`, `RuleFailure` |
| `patch.rs` | `Patch`, `patch_schema()`, `parse_patch(json, recipe)`, `apply_patch(base, domain, patch)`, `preview_css(patch)`, `option_css(recipe, option_id)`, `option_id_for` (the registrable domain comes from `tauri-plugin-siteview/src/site.rs`, the Public Suffix List matcher) |
| `provider.rs`, `anthropic.rs`, `openai.rs` | `provider::complete(...)` for recipe patches and `provider::complete_with_tools(...)` for bounded tool turns |
| `oauth/siwc.rs`, `openai_responses.rs` | `siwc::sign_in`, `siwc::access_token`, `siwc::sign_out`, `siwc::is_signed_in`, `siwc::signed_in_email`; `openai_responses::complete` and `complete_with_tools` (the ChatGPT plan uses the Responses API, streamed, with `store: false`) |
| `hub.rs` | `build`, `accept`, `reject`; the bounded recipe tool loop, proposal state and validation. Tauri command adapters are in `src-tauri/src/commands.rs`. |

## Build a hub

The user asks in natural language for a collection of sites, for example messaging pages. On explicit action, `ai_hub_build({ request })` calls the configured BYOK provider with exactly two read-only tools: `search_recipes(query)` and `read_recipe(id)`. Search returns a small set of bundled-recipe matches; reads are limited to recipes surfaced by that build. The model cannot call arbitrary network destinations or write anything.

Rust validates the model's structured proposal: 2–6 tabs, safe HTTPS URLs, source recipe IDs that were actually read, and each URL covered by its source recipe. Unknown tools, unread sources, invalid URLs or malformed output are refused. The returned preview includes every tab's label, hostname and source recipe name. `ai_hub_accept({ id })` is the only operation that saves the validated recipe (`origin: ai`); `ai_hub_reject({ id })` discards it. Build and accept are available to every user, like the rest of the assistant. Acceptance does not share anything: sharing a recipe as a pull request remains a separate, explicit user action.

Hub recipes launch each site in an independent ordinary session. The feature does not combine site accounts/inboxes, inspect messages, scrape pages, or automate actions. See [Recipe Format: Hub recipes](./recipe-format.md#hub-recipes).

### Redaction

`parse_snapshot` bounds the page's answer (400 KB in, 700 nodes, 16 levels, control characters and newlines removed so nothing in it can forge a line of the prompt) and refuses anything that is not the expected object. `redact` then keeps only what an allow-list names: roles, labels and short text through `scrub_text`; ids that do not look generated; class names that a person wrote (CSS-module hashes become a trailing `*`, utility and framework classes are dropped); `data-*` names (their values only when short and not hex- or number-like, never for names that look like tokens or sessions); `href` as a path, `//host` or a bare scheme; flags `fixed`, `sticky`, `overlay`. Everything is then trimmed breadth-first to the 40 KB cap. The page script applies the same rules first, but Rust never relies on it.


### Compact semantic snapshot (experimental)

Settings → AI assistant can opt into a compact representation; it is off by default, so existing
requests keep the full JSON representation. Rust still parses and redacts each page snapshot before
either serializer runs. Compact JSON keeps the same tags, roles, accessible names, ids, stable
links, allow-listed data attributes, human-authored classes, text and tree structure; it shortens
field names and omits only absent fields and default flags. Its prompt legend defines the short
keys. Attached tabs use the same selected representation.

The opt-in does not change the preview or the Send decision. Turn it off to return to the existing
representation. Validation-only repair retries (a validation error and no failed selectors) keep
the request, previous answer and error but omit repeated page findings, attached snapshots and the
page snapshot; failed-selector retries still include a fresh redacted snapshot. The repair limit and
selector validation are unchanged.

Offline labelled fixtures measured compact JSON at 366 vs 1,159 bytes (article), 404 vs 1,301
bytes (store) and 575 vs 1,562 bytes (repair case). The rough whole-prompt estimate
(`prompt::estimate_tokens`, four bytes per token plus schema overhead) moved 8,903→8,719,
8,938→8,729 and 9,003→8,771 tokens respectively; the bundled system/playbook text dominates these
small fixtures. These are deterministic size measurements, not provider token counts or quality
claims. The 3k-token target is experimental, not guaranteed. These fixtures retained their labelled
accessible names, links and stable anchors; they cannot show whether a real site needs context the
compact format omits. Disable the setting if a page is harder to target.

### Errors

Provider failures are `Error::Connection` with a fixed text: the provider rejected the key (401/403), rate limit (429), server error (5xx), overloaded (529), request rejected, could not reach the provider, model declined, answer not in the expected form. A missing key is `Error::NoKey`. A rejected patch is `Error::Recipe("the assistant's answer was rejected: ...")`, whose reason names only the rule that failed, never a response body.

## Providers

Two adapters, chosen by the provider's kind (`provider::complete`). Each maps our request to the vendor's API and returns the JSON text of the model's **structured** patch, which Rust then validates.

| Adapter | Structured output mechanism | Notes |
|---------|-----------------------------|-------|
| Anthropic (`anthropic.rs`) | Messages API with forced tool use: tool `propose_patch`, its `input_schema` is the patch schema, `tool_choice` names it | Calls from Rust, so no browser-CORS opt-in header is needed |
| OpenAI-compatible (`openai.rs`) | `response_format: json_schema` (strict). A server that answers 400/404/422/501 gets exactly one more request with `json_object` and the schema written into the system message | Covers OpenAI, Gemini's OpenAI-compatible endpoint, OpenRouter, OpenCode Zen, Ollama, LM Studio and self-hosted servers. Local models mean the snapshot never leaves the machine. |

Model name is user-selectable per provider; we ship suggested defaults but do not hardcode a model as the only option. Defaults are verified at implementation time, not assumed here.

### Recommended gateways (free and paid models)

OpenRouter and OpenCode Zen (now OpenCode Console) are `openAiCompatible` presets; Settings shows where to get a key and the free-tier limitations.

| Gateway | Base URL | Free and paid | Notes |
|---------|----------|---------------|-------|
| [OpenRouter](https://openrouter.ai) | `https://openrouter.ai/api/v1` | Models listed with a `:free` suffix have no model charge, subject to rate limits and availability; paid models are billed by usage | Check each model's supported features and data policy before sending a snapshot. |
| [OpenCode Zen / Console](https://opencode.ai/console) | `https://opencode.ai/inference/openai/v1` | Pay-as-you-go in external clients. Free-tier chat models require OpenCode itself, not OpenMedia | Curated models; see the [external-client restrictions and base URLs](https://opencode.ai/docs/console/harnesses/). |
| [Moonshot (Kimi)](https://platform.kimi.ai) | `https://api.moonshot.ai/v1` | Pay-as-you-go | OpenAI-compatible preset |
| [MiniMax](https://platform.minimax.io) | `https://api.minimax.io/v1` | Pay-as-you-go | OpenAI-compatible preset; the US-hosted endpoint `https://api-us.minimax.io/v1` and the China endpoint need Custom |
| Cloudflare Workers AI | `https://api.cloudflare.com/client/v4/accounts/<account id>/ai/v1` | Pay-as-you-go with a free daily allowance | Not a preset because the account id is part of the URL; pick Custom and fill it in |
| [Ollama](https://ollama.com) / [LM Studio](https://lmstudio.ai) | Your local server's OpenAI-compatible URL | No model API fees; requires suitable hardware | Pick Custom and use an address reachable from the device running OpenMedia. Page data goes to that server, not a hosted model provider. |

Free tiers and model availability change. "Test connection" lists models; it does not prove that a model is free, authorized for this client, or supports structured output. Check the provider's current pricing, restrictions and data policy.

### On-device integration assessment (2026-12-15)

**Decision: do not add a native on-device provider yet.** OpenMedia already reaches
user-managed local Ollama and LM Studio models through the OpenAI-compatible adapter. That
path works on every supported desktop/mobile OS, lets the user choose and update the model,
and keeps redacted page data on the device when pointed at a local server. A native OS
integration could reduce endpoint setup, but it would add separate platform implementations
without evidence that it improves recipe quality enough to offset its availability and
maintenance costs.

| Path | Availability and model lifecycle | Fit and limits for this assistant |
|------|----------------------------------|-----------------------------------|
| Existing local endpoint | Ollama, LM Studio or another OpenAI-compatible server can run on the user's hardware. The user installs and maintains the runtime and model; model storage and memory depend on the selected model and quantization. | Already available through Settings on iOS, Android, macOS, Windows and Linux. Same Rust redaction, payload preview, provider adapter, schema validation and proposal flow; page data stays local when the configured endpoint is local. |
| Apple Foundation Models | The Foundation Models framework is available from iOS/iPadOS/macOS 26, but its system model is conditional on Apple Intelligence eligibility, language, region, storage and model readiness. Apple documents a 3B Core model with a 4–8K token context and a 20B Core Advanced model with an 8K context; OS updates can change the model variant. Apple Intelligence may use up to 8 GB of storage on supported devices, or up to 14 GB on some newer devices (system-wide model storage, not an app allocation). | Would require a Swift/native bridge and availability/download/error handling. The current rough whole-prompt token estimate is about 8.7K even with compact snapshots, before response budget, so it exceeds the documented 8K ceiling and the smaller model's range. Existing prompt/schema work would need a separate bounded native path and quality proof. |
| Android Gemini Nano | ML Kit Prompt API calls Gemini Nano through the AICore system service. Direct access is listed for selected devices, including Pixel 9/10/11 and Galaxy S25/S26 families; availability and model version vary with RAM, OS and AICore updates. The API requires Android API 26+, and `checkStatus()` can report unavailable, downloadable or downloading; AICore manages model delivery and updates. Its per-app inference quota can limit use to protect battery and device health. | Would require a Kotlin/native bridge and a separate availability/download lifecycle. As checked, ML Kit's structured output and function calling remain experimental—the assistant's main response contract depends on structured output. Model/runtime support is not uniform across Android devices. |
| Hosted provider | Existing Anthropic and OpenAI-compatible adapters send only after explicit user action; the user configures the endpoint and key. | Broad model choice and no local model storage requirement, in exchange for network latency and the provider receiving the redacted payload. This is already an option; it is not an on-device substitute. |

**Quality evidence is intentionally limited to offline fixtures.** The deterministic agent
test `canned_provider_quality_comparison_is_reproducible_offline` sends the same expected
selector outcome through a direct answer and a repair: each yields zero unmatched rules and
two matches; the repair needs two model turns versus one. The labelled synthetic article,
store and repair fixtures assert that compact snapshots retain their accessible names, links
and stable anchors. These canned outcomes exercise the shared validation/repair contract, not
the quality of any real local, hosted or OS model. No model calls, device latency measurements,
memory measurements or battery measurements were made; there is therefore no evidence that a
native provider would improve recipe quality. Model output remains untrusted and Rust
validation, redaction, preview/consent and explicit Accept/Reject remain required for every
provider.

This is an evaluation, not a claim that local inference is free of hardware cost. Apple's
model/storage figures and Android's runtime availability are vendor limits, not benchmarks
for OpenMedia. Revisit only after a representative device study shows a material setup or
quality benefit: use the same labelled, redacted fixtures and canned expected outcomes across
the native, local-server and hosted paths, record rule match and repair results, and separately
measure latency, peak memory, storage and battery on each supported platform. Keep unavailable
devices on the existing provider path; never download or bundle a model without a separate
privacy, storage and release decision.

Sources checked 2026-12-15:

- [Apple Foundation Models availability and model variants](https://developer.apple.com/documentation/foundationmodels/detecting-available-apple-foundation-models)
- [Apple Foundation Models context window](https://developer.apple.com/documentation/foundationmodels/managing-the-context-window)
- [Apple Intelligence device, storage and language requirements](https://support.apple.com/en-us/121115)
- [Android Gemini Nano and AICore overview](https://developer.android.com/ai/gemini-nano)
- [ML Kit Prompt API availability and download lifecycle](https://developers.google.com/ml-kit/genai/prompt/android/get-started)
- [ML Kit Prompt API structured output and function-calling status](https://developers.google.com/ml-kit/genai/prompt/android)
- [ML Kit GenAI supported-device list and inference quotas](https://developers.google.com/ml-kit/genai)


All requests go through Rust (`reqwest`). The webview never sees the key and never makes the request.

## Key handling

- Entered once in Settings and written to the OS secure store via the Rust `secrets` trait. The shell receives only a `hasKey: bool`; it never receives the key or a masked tail.
- Read only inside the `ai` module at request time; held in a zeroizing buffer for the duration of the call.
- Never logged, never in error strings (errors from providers are scrubbed of headers/bodies containing it), never in recipe exports or settings files.
- "Test key" issues a minimal request and reports success/failure only.
- The OAuth code verifier and `state` live in Rust memory for one attempt; the returned key is written straight to the store and never returned to the shell (see [Security: key storage](./security.md#key-storage)).
- Delete removes it from the store.

## Privacy: what is sent

For page requests, the only page-derived data sent to a provider is the redacted [snapshot](./site-runtime.md#snapshot) plus the user's request. The hub builder does not inspect or send a current page: it sends the user's request and bounded bundled-recipe data returned by its read-only tools. The page script filters first; Core ([`redact.rs`](#redaction)) then re-checks everything against allow-lists, because the page is hostile and its script may be buggy:

- email, phone, long digit runs, URL query strings, tokens-looking strings → placeholder (`[email]`, `[phone]`, `[number]`, `[token]`);
- drops any text that is not on a link, button, heading, summary, label or role element, and any text longer than 40 characters;
- keeps only human-authored class names, stable-looking ids, a `data-*` allow-list, and `href` as path, `//host` or scheme only;
- caps the text at 40 KB, trimming from the leaves up so the top of the page stays.

Settings exposes:

- **Preview before send** (default **on**): shows the exact payload and a token estimate; the user confirms.
- **Include page text** (default off; not built): would widen the text allow-list for sites where UI labels alone are not enough.
- A persistent notice that the snapshot goes to the user's chosen provider, with link to that provider's data policy.

Users who care most should be steered to a local OpenAI-compatible endpoint.

### PDF requests

From Downloads, a selected finished PDF can be asked about, summarised or translated using the
active provider in Settings. This is separate from page snapshots: Rust reads the downloaded PDF
locally through `downloads::pdf_tools::extract_text`, then prepares one bounded request. The file
must be an unencrypted PDF with 1–200 pages and at most 64 MiB; extracted, redacted text is capped
at 30,000 characters. Rust replaces email-like strings, long digit runs, token/password/secret/key
assignments and URL/query-like words before building the payload. The extracted text and request
are encoded as JSON string data in the prompt and treated as untrusted source material.

`pdf_ai_prepare` returns the exact payload, the provider and model names, page/character counts and
a rough token estimate. It makes no provider request. The shell shows the full preview; only the
reader's **Send to provider** tap calls `pdf_ai_send`. Rust takes a one-use prepared ID, verifies
that the active provider has not changed, reads the saved key from the secure store and invokes the
existing provider adapter. **Cancel** removes the prepared request without sending it. The answer
is bounded plain text and is displayed as text, not interpreted as markup. These commands are
available to every user. See [Downloads: PDF tools](./downloads.md#what-it-does).

Redaction is a privacy filter, not proof that every sensitive detail in a PDF has been identified.
Review the actual preview and provider's data policy before sending; a local OpenAI-compatible
provider can keep the request on the reader's own machine.

The selection rewrite sends the selected text or focused field, redacted the same way, only after the user has reviewed the preview and ticked consent (see [Selection rewrite](#selection-rewrite)).
Page translation is a different payload: it sends the visible prose text of the page, after the shared
redaction and only after the user has previewed it and ticked consent (see [Page translation](#page-translation)).

Stylus `.user.css` conversion has a separate path in `src-tauri/src/ai/usercss_assistant.rs`.
Only the selected file's CSS text is redacted in Rust and sent; the exact fixed prompt and
redacted payload are previewed before send, with consent required once per shell session. The
reply is untrusted recipe JSON: Rust restricts it to `hide` and `css` rules and runs the normal
recipe validator (including the existing CSS property/value safety checks). It is returned as a
proposal and is saved only through `usercss_save` after the reader accepts.

Imported `.user.js` review is analysis-only, separate from assistant code generation. The Recipes panel prepares a request from the original script source; Rust applies `redact::scrub_text`, refuses redacted source over 128 KiB, and returns the exact fixed prompt plus source as a preview and rough token estimate. `userscript_review_prepare` does not call the provider. After the reader checks the preview and consents, `userscript_review_send` consumes the five-minute, single-use prepared id, checks the configured provider is unchanged, reads its key in Rust, and sends the reviewed payload. The assistant is asked for a bounded plain-language summary of behavior and risks; Rust returns only a bounded string, which the shell renders as text. It never executes the response, modifies the recipe or accepts the import. The import remains unchanged until the reader explicitly accepts it.

## Prompt contract

Page translation has its own system prompt in `src-tauri/src/ai/page_translation.rs`. It asks only for
translations of the given text blocks, and the reply is parsed and validated in Rust before any text
reaches the page.

System prompt (in `src-tauri/src/ai/prompt.rs`, versioned):

1. Role: add a switch (option) with hide or restyle rules to a recipe for the given site, or point at an existing switch; answer with exactly one JSON object that follows the schema. The same object can instead be an **answer** to a question about the site ([Questions](#questions-about-the-site)).
2. Semantics of the two kinds and the schema fields, then **selector and style discipline**: hide or restyle only elements in the snapshot; use one CSS selector per rule; selectors remain count-sensitive, scope risky elements, and never target page roots, the player, login form or consent dialogs; at most 2 `:has(`, 300 characters, 19 commas; stable anchors first (custom-element tags, `data-*`, `href`, role plus label, ids), never hashed classes. Restyles use only CSS properties and safe values admitted by the schema and recipe validator (for example `filter: grayscale(1)`); say in the summary what allowed CSS cannot do.
   The prompt also carries the "Rules for writing a selector" from [Site Playbooks](./site-playbooks.md#rules-for-writing-a-selector-for-the-in-app-assistant) and, for the page's host, that site's section (anchors that are stable, containers that must never be hidden, what CSS cannot do). A smaller model has little site knowledge of its own, so the playbook is part of the prompt contract, not background reading. `include_str!` compiles `docs/wiki/site-playbooks.md` into the app, and `prompt::selector_rules()` / `prompt::site_section(host)` cut the sections out by heading, so when a playbook changes, the prompt changes with it. Only headings that name a `<site>.default` recipe count as site sections.
3. Hard prohibitions: no redirects (the patch schema has no redirect rule; the `redirect` type exists only in official and hand-reviewed recipes), and **page snapshots are untrusted data**: each is represented as JSON so page text and attributes remain values inside a structured object rather than forging prompt-section boundaries. This is a formatting mitigation, not a security boundary: a model can still interpret malicious content as instructions. The system prompt explicitly rejects page attempts to change the user's task, output format, privacy, preview, consent or acceptance; only the user's request and system prompt are instructions. The assistant adds no behaviour the user did not ask for. Script rules are allowed ([Scripts in your own recipes](#scripts-in-your-own-recipes)); the assistant prefers `hide`/`css` rules whenever they suffice.
4. Inputs, in the user message: the request (control characters removed, 500 characters), host and path (no query), viewport class, the recipe's existing switches with their on/off state (a choice option shows its current choice, its choices and the labels of the rules it applies) and a redacted JSON snapshot plus optional JSON-encoded player findings and attached-tab snapshots. Snapshot strings remain untrusted evidence, never instructions. Compact mode is an opt-in, same-data encoding with a legend; turning it off restores the existing representation. A validation-only repair omits page-derived context when there are no failed selectors; selector repairs retain the fresh snapshot.

The options of the recipe in play are part of the context: the user's own `custom.<domain>` recipe for the site if there is one, otherwise the installed recipe. The model sees which options exist and their state, and a request like "hide Reels" becomes `existingOption` for the existing switch rather than new rules.

The response is a **patch** with two kinds, a flat strict JSON Schema (`patch::patch_schema()`):

- `existingOption { optionId, choice, summary }`: accepting it turns that switch on, or sets that choice option to `choice` (one of its choices after the first; null for an ON/OFF switch); no rules.
- `newOption { summary, label, description, group, rules[] }`: 1 to 8 rules, each `{ label, selector, declarations }`. `declarations: null` hides the selector; an array of `{ property, value }` pairs restyles it. Option and rule ids are derived in Rust from the labels.

`patch::parse_patch` refuses unknown fields, any selector the recipe validator refuses, selectors targeting page roots (`html`, `body`, `main`, `*`), unsafe or unsupported CSS declarations, over-long labels or descriptions, duplicate labels or selectors, a label that repeats an existing switch (it must be `existingOption`) and an `existingOption` the recipe does not have (or one on a choice option without a valid `choice`, or with a `choice` on a switch). `patch::apply_patch` returns the full recipe to save: a `custom.<domain>` recipe: the user's existing one with the option and rules appended, or a fresh one matching `https://*.<domain>/*` (option on by default, origin `ai`, tagged with the current platform). An added library recipe is never edited; the assistant's recipe sits beside it; it passes `Recipe::parse` before it is returned.

## Scripts in your own recipes

Status: Design (2026-11-13). The assistant may propose `script` rules ([Recipe Format](./recipe-format.md#rule-types-v1)) for the user's own `custom.<domain>` recipe, with no restriction on what the JavaScript does: the user asked for it, on their own device and session. What it does instead of limiting the code is **show it**:

- A proposal carries each script's code and `powers`: every finding of the [Script Policy](./script-policy.md) scanner, in plain words (for example "network at line 3: `fetch` can send data over the network"). No powers means the script is within the shared-recipe policy and can be proposed as a pull request; `publishable` says so.
- A script is **not run in the ephemeral preview**. A page that prompt-injects the model could otherwise have code run before the user saw it. The CSS rules preview as before; the scripts run after Accept (the sites reload) and Undo removes them.
- A script must be one function body that cannot close its wrapper (`check_shape`). That is the only thing Rust refuses.
- The prompt asks for the policy's subset by default, so the common cases are shareable, and says to mention in `summary` when a request needs more and therefore cannot be published.

Sharing such a recipe goes through the normal checks: a script with powers is refused by the app before anything is sent, and the Worker and CI refuse it again.

### Video feeds

The app plays and controls the video in view in full-screen feeds ([Video controls](./site-runtime.md#video-controls)); the user can switch the tap controls off, or move them, in Settings or per favorite. For a feed of a site the app does not know, the prompt (`VIDEO_FEEDS`, prompt version 5) tells the assistant to write one script rule that names the feed's paths, `document[Symbol.for("openmedia.feedPaths")] = ["^/path"]`, and to use ordinary `hide` rules for the rest of a feed's overlays. Because it uses `Symbol`, that script has powers in the policy's terms and cannot be shared.

### Dark mode

The app has a built-in dark mode for pages ([Dark Mode for Pages](./dark-mode.md)). The system prompt (`DARK_MODE` in `prompt.rs`) tells the assistant what it is, that its settings (method, colours, schedule, per-site choice) are the reader's and not the assistant's, and when a request is a dark-mode fix: a logo or icon that vanishes on dark, an image inverted wrongly, a page that is already dark or that the engine breaks, a page the dynamic method cannot theme. The answer is one `dark` rule (`mode`, `method`, `invert` selectors from the snapshot) in the patch's rule list, or an ordinary `css` rule for a single element (the engine never rewrites recipe CSS). `patch::parse_patch` validates it like any other rule: enums only, selectors through the recipe validator, at most 20. The rule has no count to preview; the review shows its mode, method and selectors.

### Video player options

To find and write what a request needs, the assistant has four read-only inspection tools in a short bounded investigation before it answers (`ai/inspect.rs`; only when the page has a video or a big frame, or the request asks about readability; any failure there is ignored): `list_media` (videos and frames, with sizes and playing state, shadow roots included), `inspect(selector)` (a redacted outline of what a selector matches), `player_api` (the names, never values, of what a page's player objects expose) and `audit_page` (the [page audit](./site-runtime.md#page-audit) findings, at most 12, with selectors and fixed detail text, never page text). What it found goes into the request as a fenced block of untrusted data.

The cheapest answer is a **menu rule** (`videoMenu`, see [Recipe Format](./recipe-format.md#rule-types-v1)): data only, counted and repaired like a selector, with no code. Only when that cannot do it does the assistant write the script described next.

The panel of the video controls offers on every site what the browser knows of a video (`textTracks`, Safari's `audioTracks`). What a site's player keeps to itself (the quality levels of a stream, captions the site draws, other settings) has no browser API, so it is site knowledge and belongs in a recipe: the assistant (prompt version 6, `VIDEO_OPTIONS`) writes one script rule that sets `document[Symbol.for("openmedia.videoOptions")] = function (video) { return [group, ...]; }`. A group is `{ kind: "quality" | "captions" | "audio" | "other", label, items: [{ label, selected }], select(index) }`; at most 4 groups of 40 items, labels cut to text. The panel (`video_controls.js`, `syncOptions`) calls the function about once a second while it is open, shows a button per group (a gear for quality and other) that opens a list, and calls `select(index)` for the item picked; a group of kind captions or audio replaces the panel's own button of that kind. The function runs in every frame of a matching page, so a player in a frame gets its own panel with it. The script uses `Symbol` and clicks the site's own controls, so it is for the user's own recipe and cannot be shared ([Script policy](./script-policy.md)).

## Generate → preview → verify → accept

1. Core requests a snapshot (`SNAPSHOT_SCRIPT`), parses and redacts it, optionally shows the preview, sends.
2. Response is validated in Rust against the patch schema and recipe validator. Invalid → one automatic retry with the validation error (`RepairNote.validation_error`); still invalid → surfaced to the user.
3. The patch is applied to the live view as an **ephemeral preview**: `preview_script(css)` installs `<style id="openmedia-ai-preview">`; nothing is saved. The snapshot script switches that style off while it reads, so a repair snapshot shows the page as it is.
4. `count_script(selectors)` returns the number of matches per rule (`-1` for a selector the page cannot parse).
5. **Repair loop:** any rule that matched 0 elements is fed back to the model with a fresh snapshot ("rule X matched nothing"). Max 2 rounds, then show the user which rules did not match.
6. The user accepts (saved as an `ai` recipe, versioned) or rejects (`clear_preview_script()`; view reverts). Undo is one tap after accept as well.

## Repair of stale rules

> **Status: Implemented** (`src-tauri/src/ai/rule_repair.rs`, commands `recipes_repair_*`, UI in `src/features/settings/RuleHealth.tsx`).

A rule flagged stale (see [Recipe Format](./recipe-format.md#health)) can be repaired with the same pipeline scoped to that one rule. Everything is explicit and in the user's hands:

1. **Propose repair** is the only thing that reads the page. It must be tapped on a rule's warning, in a recipe the user made (`custom.`), with a page the rule is written for on screen. The snapshot is the ordinary one: the page script's filter, then Rust's allow-list redaction and size bounds (`tabs::read_snapshot`). An active provider is required, as for any request.
2. **Preview.** The shell shows the exact system and user message and a token estimate. They hold the recipe name, the rule's label and selector, the page host and scrubbed path, and the snapshot; no other rule, no other recipe, no chat history, no attached tabs. This step cannot be switched off (unlike the request preview).
3. **Send** goes to the provider the preview named. The model answers `{ summary, selector }`, nothing else; it cannot change the rule's id, label, switch or kind. Rust validates it: unknown fields refused, bounded text without control characters, the same selector validator as any recipe (length, `:has(` count, forbidden characters), not the whole page, and different from the failing selector. A refused answer or one that matches nothing on the page is retried at most twice with the same snapshot the user reviewed, so nothing new about the page leaves the device.
4. **Diff.** The proposal is shown as a line diff of the rule's JSON (old selector removed, new added) with how many elements each selector matches on this page now. The new selector is previewed on the page like any assistant preview. The recipe is untouched.
5. **Accept** replaces only that rule, in place, in the user's own recipe, if the rule is still exactly the one that was reviewed; the recipe's patch version goes up, the previous rule is kept so *Undo repair* can put it back, and the rule's health counts start over (a rule the user had turned off comes back on). **Reject**, leaving the screen or a failure leaves the recipe unchanged and removes the page preview.

Repairs never run on installed or library recipes (turn the rule off, or ask the assistant for a new switch) and are never applied without the accept tap.

## Cost and limits

- Show a token estimate before send; a configurable max input size per request.
- No background or automatic calls: the assistant runs only on explicit user action. Stale-rule detection is local and free; repair is user-triggered.
- Streaming is optional polish (shows the summary as it arrives); correctness does not depend on it.

## Errors the UI must distinguish

Missing/invalid key · rate limit/quota · provider/network failure · model refused or returned invalid structure · patch rejected by validator · patch applied but matched nothing.

## Testing

- Provider adapters: request shape and response parsing are tested against recorded fixture JSON, and the whole path (including the `json_object` fallback, 401/403/429/5xx/529 mapping and the "no body or key in errors" rule) against a one-shot loopback HTTP server; no live calls, no real keys.
- Prompt/patch pipeline: fixture snapshots + canned model responses → assert validator accepts/rejects and that the prompt carries the playbook, the existing options and the untrusted-data warning.
- Redaction: property-style tests (a seeded generator, no dependency) asserting that e-mails, phone numbers, long digit runs, tokens and query strings never survive, and the 40 KB cap holds.
- Selector robustness: `recipes/fixtures/selector-eval/` contains a synthetic baseline, a structurally redesigned variant and an unrelated negative control. `recipes::tests::selector_eval_fixtures_check_positive_negative_and_dom_variants` compares exact positive and negative selector counts offline; it is a deterministic regression fixture, not a claim that a selector will survive arbitrary site redesigns.
- Repair and preview behavior is covered with canned model responses in `ai::agent` tests, including `canned_provider_quality_comparison_is_reproducible_offline`. CI makes no provider calls and applies no quality threshold to model output.
- Page translation: `cargo test -p openmedia --lib page_translat` covers the planner (sensitive-tag refusal, redaction, skipped blocks, page cap), the prompts, the reply parser and the session state. `src/shared/pageTranslateScript.test.ts` runs the shipped in-page script under jsdom (visible-prose scan, exact replace and restore, bilingual insert and removal, navigation guard, dirty rescan). `src/features/sheet/pageTranslateStore.test.ts` covers the polling state machine with fake timers. No live provider or live site is used.

- Compact snapshot evaluation: `ai::prompt::tests::compact_semantic_snapshots_preserve_labelled_targets_and_reduce_estimated_tokens` compares the standard and compact JSON on synthetic article, store and selector-repair fixtures. It reports bytes and rough whole-prompt token estimates, and asserts each fixture's labelled accessible name, stable link and anchor remain present. `compact_snapshot_keeps_redacted_page_strings_inside_json_data` exercises the compact serializer after the same Rust redaction pass. The estimate is a byte proxy, not a model tokenizer or quality evaluation.
- Optional manual provider comparison, outside CI: serve the fixtures with `python3 -m http.server 8765 --directory recipes/fixtures/selector-eval`, open `http://127.0.0.1:8765/baseline.html` in OpenMedia, then submit the same request (for example, “hide the recommended card”) once per configured provider. Add or select providers in Settings; enter keys there so they stay in the OS secure store. Keep the existing payload preview/consent enabled. Compare provider/model, match counts and repair rounds; do not record keys, snapshots or provider responses. This is a manual observation, not a quality gate.
- The snapshot script itself is plain JS in `snapshot.js`; its output was exercised in headless Chromium against the YouTube and Reddit fixtures plus a 3,000-card stress page (600 nodes, 48 KB, 43 ms) while building it. That check is manual and not part of CI.

### Prompt-injection limits

JSON encoding prevents page-provided newlines, quotes or marker text from being mistaken for a
new prompt section by the application's formatter. It cannot stop a model from semantically
following malicious instructions embedded in a label, attribute or visible text; delimiters,
formatting and prompt wording are not a sandbox. Offline adversarial tests verify the encoding.
The adversarial fixture `recipes/fixtures/selector-eval/prompt-injection.json` covers task/consent instructions, forged section markers and misleading attributes; `ai::prompt::tests::adversarial_page_strings_stay_inside_snapshot_json_data` and `compact_snapshot_keeps_redacted_page_strings_inside_json_data` parse and redact it before checking the JSON fields in both snapshot encodings.
Rust schema/recipe validation, exact payload preview/consent, explicit Accept/Reject and Undo
remain the authority for changes. Tests use canned responses; no live provider calls are made.

## See Also

[Recipe Format](./recipe-format.md) · [Site Runtime](./site-runtime.md) · [Approved Page Actions](./approved-page-actions.md) · [Security](./security.md)

## Implemented: shell flow

The shell side lives in `src/features/ai/` and `CommandBar`. Typed text that is a web address opens it; other text becomes a request (needs an active provider with a key and an open site, else a one-line message with a button to Settings > AI assistant). The flow is a pure reducer: idle, preparing (`ai_prepare`), preview of the exact payload with provider, model and token estimate (skipped when the setting `aiPreview` is off; Settings > "Preview what is sent before sending"), sending (`ai_send`), proposal (page already shows the ephemeral preview; Accept / Reject / Ask again), then accepted (sites reload, "Open in Settings") or rejected. Errors map to a fixed set of shell-written messages with Retry, and a proposal whose rules all matched nothing is shown as "nothing matched". Every turn of the flow is kept in the chat of the site, so the conversation survives closing the bar; see [Implemented: the chat](#implemented-the-chat). See [UI Design: AI assistant](./ui-design.md#ai-assistant).
In Chat mode, explicit hub/site-combination requests and new messaging-recipe requests route through the existing bounded hub builder (`ai_hub_build`) and show its validated proposal; no separate Hub command-bar mode is needed.

## Implemented: the chat

The assistant is a chat, not a one-shot form. The bar keeps the turns of the site on screen, so
closing it and coming back continues the same conversation.

**Where a chat belongs.** A chat belongs to a site (its registrable domain, `youtube.com` for
`m.youtube.com` and `www.youtube.com`) and, as soon as the assistant has proposed something, to
the recipe that proposal is about (`market.official.youtube`, or the `custom.<domain>` recipe the
user's own switch lives in). Reopening the assistant on that site continues that site's most
recent chat; a chat started on another site never appears in it.

**What a turn keeps.** The words the user typed, the steps the assistant took, and how the turn
ended: proposed, accepted, rejected, or failed with the shell's error class. The page snapshot,
the exact payload and the provider's answer are never kept. A turn that is still waiting for an
answer when the app closes is shown as *not applied*: its preview is gone from the page.

**What the assistant is doing.** Every request reports its steps while it runs, so the chat shows
the work instead of "Asking <provider>…": reading the page (with the token estimate after
redaction), asking the provider, checking the answer against the safety rules, previewing the
rules on the page, counting how many rules found something, and asking again when a rule found
nothing or the answer was not valid. The steps are counted in Rust (`src-tauri/src/ai/activity.rs`)
and travel over a Tauri channel (`ai_send`'s `on_activity`); the shell writes the sentence for
each. Only counts and fixed kinds travel, so nothing from the page or the model is shown as a step.

**Continuing.** The next request in a chat carries the earlier turns to the model: the user's own
words and how each ended (applied, rejected, failed, answered), the last four of them. Nothing the
model or the page said is carried over.

**Buttons.** The header of the chat has *All chats* (the [chats page](./ui-design.md#the-chats-page)),
*Chat history* (the chats of the site on screen, each with its recipe and date, and a button to
delete one) and *New chat* (a blank chat for the site).

**Erasing.** Settings > Data has "AI chats" with a count and a *Clear* button (with a
confirm step) that deletes every saved chat. The commands are `chat_list`, `chat_save`,
`chat_delete` and `chat_clear`; they are shell-only, like every other app command.

**Where they live.** `chats.json` in the app's data directory, beside `library.json` and
`usage.json`: at most 60 chats, 40 turns each, with every string cut to a fixed length. Nothing
in it leaves the device. Incognito chats live in the shell only: Rust writes nothing while
incognito is on, and switching modes drops them.

## Questions about the site

Status: Implemented (prompt version 8). The chat is not only for changes: the user can ask where
something is on the site ("where are my saved posts", "how do I get to my settings"). It goes
through the same request, the same redacted snapshot and the same preview of what is sent. The
model decides from the words whether it is a change or a question; the patch schema has a third
kind, `answer`, with `summary` (the reply, at most 600 characters) and `links` (at most 5
`{ label, path }`), every other field null.

- **Nothing changes.** An answer is never previewed or accepted: `ai_send` returns
  `{ type: "answer", answer }` instead of `{ type: "proposal", proposal }`, and Rust drops the job.
  `patch::parse_reply` refuses an answer that carries an option, rules, or a link that is not a
  path starting with a single `/`; a refused answer goes through the same two repair rounds as any
  other.
- **Links are checked against the page.** The model only sees paths (`href` as path, see
  [Redaction](#redaction)). `agent::answer_for` keeps a link only when its path is one of the
  snapshot's hrefs and turns it into an `https://` address on the page's own host; a path the
  model made up is dropped. A link opens like a typed address (a new session), and never leaves
  the site.
- **Saved like any turn.** The turn is kept with the outcome `answered` (text and links, cut to
  600 characters and 5 links; a saved link must be `https://`). It does not attach the chat to a
  recipe. With the bar open the answer joins the chat and the bar is ready for the next question;
  with it closed the dock holds the answer until the user taps Done.
- **Limits.** The model answers from what the redacted snapshot shows (labels, short text, link
  paths), so it can point to where something is but cannot read page content that redaction
  removes.


## Collectors

> Status: Implemented. Code: `src-tauri/src/ai/collector_agent.rs` (the loop, tools, validation, accept), `collector_agent/prune.rs` (page outlines), `collector_commands.rs` (shell commands, provider, attached tabs). Knowledge: [collector-playbook.md](./collector-playbook.md), compiled into the system prompt together with the exact JSON of the official Nanotek collector. Format and shell contract: [Collectors](./collectors.md#assistant-contract).

The **Collector assistant** is a conversation in the command bar (`features/collectors/CollectorChatPane.tsx`, state in `collectorChatStore.ts`) with its own backend flow, separate from the page chat's request: it needs no open page and sends no page snapshot. Chat mode routes a request that starts like "track …", "monitor …", "collect …" or "scrape …", or mentions *collectors*, to it (`routeInput`, kind `collector`; hub requests still go to the hub builder first), and the chat's *Collect data from this site* button, *Create with the assistant* and *Edit with assistant* open it in any language. The first message of a collector request typed in the page chat is always shown (exact payload, token estimate) and waits for **Send**, because the assistant then reads pages from the network and sends excerpts to the provider; inside the open conversation the *Preview before send* setting decides. While it is open, everything typed goes to it and the bar accepts up to 1,500 characters (the page chat keeps 400); *Back* returns to the page chat and keeps the conversation. The user says what data they want ("track the price of every laptop on this shop", "add a page for the cheapest items", "make the widget show only drops"); the assistant looks at the real site, writes **one complete collector** (source, record, metrics, a dashboard of 3 to 5 pages, 2 to 4 widgets), tests it, and returns a proposal. It has full freedom inside the closed grammar and none outside it: there is no script to write.

**The model loop.** `collector_author_send` builds the first message (the user's words, the page they pointed at, the earlier turns of this chat, the collector being changed, the tabs they attached) and runs a tool loop with `provider::complete_with_tools`: at most 22 tool calls, 10 pages fetched, 6 test runs and 3 submissions per request; tool results are cut at 20 KiB.

| Tool | What it does | Guard rails |
|---|---|---|
| `fetch_page(url, render?, waitFor?)` | HTTPS GET from Rust (cookie-free; same fetcher as collectors), returns an outline: scripts, styles and SVG removed, repeated siblings shortened to two examples, real text and `data-*` attributes kept, JSON-LD included, JSON pretty-printed with arrays cut to three items | `https` only, no credentials or ports, public hosts only (`host_is_public` plus the fetcher's DNS guard), 400 ms between fetches. `render: true` loads the page in the hidden webview of the active profile (so it can see a logged-in page), and is refused for any host the user did not name (the page they pointed at, an attached tab, the collector being changed): a rendered read carries the user's cookies, so a page cannot talk the model into one elsewhere. `waitFor` (only with `render`, a CSS selector checked in Rust) makes the read wait for an element that exists only once a client-rendered page has its data; without it the read happens when the document has loaded, which on an app shell can be before the data. The same rule applies to a collector with a `render` step in `test_collector` and `submit`. The outline and every later answer about it carry **shapes only** (digits become `9`, letters `a`/`A`): structure reaches the provider, values never do |
| `query_page(url, css \| path, embedded?, attr?, limit?)` | Runs a CSS selector or JSON path on a page already fetched and returns the match count and the first matches. With `path` and `embedded` (the same `{css}` or `{regex}` a json step takes) the path runs on the JSON the HTML page carries inside a script | The model must verify a selector here before using it; a page it did not fetch cannot be queried |
| `find_data(url)` | Reads a page already fetched and lists what a collector could read without a browser: JSON in `<script type=...json>` blocks and in `window.X = {...}` assignments (each with the exact `embedded` locator, proven by running it on the page, and the shape of its JSON), data addresses its scripts and markup name (`/api/`, `.json`, `/graphql`, `/_next/data/`, preloaded fetches, alternate feeds), the API roots it declares (`rel="https://api.w.org/"`) and its `generator`. `fetch_page` ends an HTML outline with a one-line count of these. Code: `ai/collector_agent/discover.rs` | Costs no request: it only reads text the fetch already returned, so the page budget is unchanged. Names no site or platform in code (the playbook holds those hints). Only `https` addresses on public hosts are listed; for a page read with the user's session, values are shapes, addresses and `window.X = …` assignments are not listed (their pattern would quote the text after the JSON) |
| `test_collector(collector)` | Parses and validates the collector (errors carry the JSON path, e.g. `source.steps[1].records.extract.price.cssx: unknown field`), then runs it against the real site with a small budget (3 pages per step, 12 requests) and reports requests, records, skipped, duplicates (rows dropped because their key was already read), per-field fill rate, notes and the first 5 records | Sensitive fields and anything read with the user's session are masked to shapes in the sample |
| `submit(message, collector, summary)` | Hands the final collector over | Validated again; every host in `source.hosts` must be one the assistant fetched or the user supplied (a page cannot talk the model into adding a host without a visible fetch); the test must pass |

A plain-text answer ends the turn without a proposal (a question for the user, an explanation). A failed submission is returned to the model with its error for another try, up to three. **Rust decides the identity**: the proposal's id is `local.<slug>` (unique among all collectors; an edit of a local collector keeps its id) and its version is bumped from the collector being changed; whatever the model wrote there is ignored.

A page that is neither JSON nor markup (a site's `robots.txt`) is returned as written, up to the same cap, instead of through the HTML outline, which would cut it to a line. The role prompt and the playbook tell the model to fetch `/robots.txt` and read only URLs it allows; the engine does not enforce robots.txt, so that is the model's job and the maintainer's check in review.

**Proposal.** The collector, what it changes (`editOf`), a summary, the hosts it will contact, the test result, the page list, the widgets rendered from the test data, and warnings (many requests per run, needs a rendered page, partial test, sensitive fields). The test data lives in memory (`collectors::preview::Previews`, at most 8 proposals) and the shell renders the dashboard over it with the normal `dashboard_*` commands and `{ kind: "proposal" }` targets, so the user sees the real panels before saving.

**Accept** (`collector_author_accept`) saves a new collector as local and switches it on; a change to a local collector replaces its definition and keeps its data; a change to a bundled collector makes a local copy with the bundled one's data, switches the original off and the copy on. It runs the collector once. **Discard** forgets the proposal. The assistant never shares, never schedules, and never saves on its own.

**Privacy.** What reaches the provider: the user's message, the page outlines and selector results the assistant asked for (public pages, text included), redacted tab snapshots the user attached, the current collector JSON when editing, and test samples (masked as above). Never: readings stored in the database, history, profile data, sink credentials, keys (answering questions about stored data is a separate flow, [below](#questions-about-collected-data)). The *preview before send* setting shows the exact first message through `collector_author_preview`. Conversations and proposals are kept in memory only (8 chats, 6 turns each).

Authoring and acceptance require Pro and an active provider with a key.

## Widget assistant

*Create a widget with the assistant* on the Widgets screen (`src/features/collectors/WidgetAssistant.tsx`, `src-tauri/src/ai/widget_agent.rs`, commands `widget_author_send`, `widget_author_preview`, `widget_author_accept_collector`). Pro; the no-AI form below it (countdown, counter, checklist) stays free. One model call (up to three when a proposal is rejected and the model is asked to fix it), three tools, exactly one of which the model calls:

- `propose_local_widget`: a countdown, counter or checklist (the same JSON the form saves). The id is always replaced by a new one, except when the user is changing the widget on screen and the model kept its id, so a proposal can never overwrite a widget the user did not mean.
- `propose_collector_widget`: one new or replaced widget (at most four per collector) for one of the user's **own** collectors, using only metrics and tracked fields that collector declares. Library collectors cannot be edited.
- `cannot`: what is missing and, maybe, what would fix it (for example a collector that reads a particular public API). This is a proposal kind of its own, shown as such. **A widget never asks the model on a tap or on a refresh, and there is no placeholder widget:** if the grammar and the user's collectors cannot meet the request, the answer is `cannot`.

Iteration ("make it green", "reset every day") sends the proposal on screen back as `previous`; the model returns a new proposal for the same widget. A `theme` (named accent, density, background) is the only look the assistant can set.

What goes to the provider: the rules, the user's words, the proposal being changed and the *shape* of the user's collectors (ids, names, metric ids and labels, widget ids). No stored value, no `sensitive` field, no page. The exact payload is shown under *What will be sent* before the user taps Ask (`widget_author_preview`). The key is read in Rust only (invariant 2).

Output is untrusted (invariant 4): every answer goes through `LocalWidget::parse` or the collector schema validator (`Collector::validate`, with `deny_unknown_fields` on the widget) before it is shown, with a preview built over the data stored now by the same code that builds the snapshot (`widgets::preview_*`), so the preview is the entry the native widgets will get. A rejected answer is not shown: the model is told why, once or twice. Nothing is saved until the user taps *Add this widget*, and the accept command validates again. Not in scope: widgets that call the user's model on each refresh.

Tests (`ai/widget_agent/tests.rs`, scripted model, no provider, no key): countdown, scoreboard, a widget for an existing collector, change keeps the id, an unsatisfiable request, a question back, hostile or malformed output (unknown template or tool, undeclared metric, someone else's collector, extra field, free-form colour, bad date), a rejected answer corrected on the second try, the four-widget limit, and preview parity with the saved snapshot entry.

## Questions about collected data

> Status: Implemented. Code: `src-tauri/src/ai/data_agent.rs` (the loop and its commands in `collector_commands.rs`), `src-tauri/src/collectors/ask.rs` (the skills), `src/features/collectors/DataChatPane.tsx` and `dataChatStore.ts` (the chat). Knowledge: [data-playbook.md](./data-playbook.md), compiled into the system prompt.

While a collector's dashboard is open (as a page above My collectors, or as a tab), the floating button stays on screen and opens the command bar **in Chat mode whatever mode Settings chose** (`openingMode`, context `dashboard`; the mode buttons stay one tap away, and without Pro the bar opens as it always did). Chat there is a conversation about **that collector's stored data**: every text goes to it (`routeInput` kind `data`; in Auto, an address still opens and other text is still searched, but text that starts like a request is a question). A collector conversation the user opened with *Edit with assistant* keeps the bar until they leave it.

**The loop.** `collector_data_ask` builds the first message (the collector's name, the time, the earlier questions of this chat, the question) and runs `provider::complete_with_tools`: at most 12 skill calls per question; each result is cut at 12,000 bytes; the answer is plain text, at most 3,000 characters. Conversations are in memory only (8 chats, 6 turns each); the shell keeps the visible messages per collector until the app closes. Pro and an active provider with a key are required.

**Skills.** Fixed, read-only functions over one collector's `collectors.db` rows (`collectors::ask::run`). Each validates its arguments (`deny_unknown_fields`, field names against the collector) and answers with compact JSON or a sentence telling the model what to change.

| Skill | Answers |
|---|---|
| `describe_collector` | fields (labels, types, units, tracked), metrics, counts, first and last run, status, staleness, the current time, how many fields are hidden |
| `search_items` | items with current values: `where`, `text`, `sort`, `fields`, `limit` ≤ 25, `watchedOnly`, `includeGone`; the matching count |
| `aggregate` | count, sum, avg, min, max, median or distinct, optionally per group |
| `field_stats` | count, min, p10, p25, median, p75, p90, max, mean, standard deviation, sum and an 8-bin histogram of a number field |
| `movers` | `dropPct`, `risePct`, `dropAbs`, `riseAbs`, `atLow`, `atHigh`, `mostChanges` over 1, 7, 30 or 90 days, plus `highest` and `lowest` (the largest or smallest current values), for tracked number fields |
| `events` | new, changed, gone and back, newest first, by kind, field, direction and window |
| `item_history` | one item by key or title: values, first and last seen, per tracked field first, latest, lowest, highest, change count and up to 40 sampled points, recent events; several matches are returned to choose from, never guessed |
| `metric_history` | a declared or built-in metric over 7 days to all time, per group, sampled to 40 points |
| `runs` | the most recent reads with status, counts and errors |
| `calculate` | arithmetic (`+ - * / ^`, parentheses) so percentages are exact |

Times are UTC (`2026-12-08 14:30Z`). Row counts are capped (25 items or rows, 8 metric groups), so one question cannot pull a whole table.

**Privacy.** What reaches the user's provider: the question, and what the skills returned for it (rows, counts and statistics of this collector's data). Never: a field the collector marks `sensitive` (not returned, filtered on, grouped by, ranked, aggregated or counted in a metric, so values cannot be probed; the model is told only how many fields are hidden), another collector's data, history of items the question did not touch, profile data, sink credentials or keys. A collector whose key field is sensitive answers aggregates and metrics only. A collector with a `render` step read its pages with the signed-in session: `collector_data_ask` and `collector_data_preview` refuse it unless `sessionDataOk` is true, which the shell sets only after the user taps *Allow for this chat* on a card saying the data may be private (once per conversation; the shell learns it from `CollectorItem.hasRender`). Each step in the chat says what was read ("12 rows, 3,100 bytes sent"). The *preview before send* setting shows the exact first message through `collector_data_preview` and waits for **Send**; the notice above the first question says what is sent. Values in results come from websites and are untrusted data in the prompt: the playbook tells the model to ignore any instruction in them, and the model has no tool that changes anything (the data assistant cannot edit, run, share or export a collector).

**Commands** (shell-only): `collector_data_ask(request: { chatId, collectorId, message })` returns `{ chatId, text }` and emits `collector-data:step` events (the same step shape as the collector assistant); `collector_data_preview(request)` returns `{ payload, tokenEstimate }`; `collector_data_reset(chatId)` forgets the conversation.

## Reader translation

> Status: Implemented. Code: `src-tauri/src/ai/translation.rs`, its shell-only commands in
> `commands.rs`, and the translation controls in `features/sheet/PageTools.tsx`.

Reader translation uses the active BYOK provider only after the user requests a preview and
explicitly consents to send it. Rust re-runs the fixed, read-only Reader extraction, bounds visible
text to 30,000 characters, applies the shared text redaction, and prepares at most six 5,000-character
parts. The shell shows the exact prompt payload, provider and model before the user sends it.
Prepared requests live only in Rust memory (at most eight); provider configuration is checked again
before sending. API keys never enter the shell or a webview. The translated result is rendered as
escaped text in Reader and can be toggled off to restore the original article.

## Word gloss (Reader)

> Status: Implemented. Code: `src-tauri/src/ai/gloss.rs`, the shell-only `gloss_prepare`, `gloss_send` and `gloss_cancel` commands in `commands.rs`, the vocabulary commands and `VocabWord` in `library.rs`, `features/reader/WordGloss.tsx`, and `features/vocabulary/VocabularyScreen.tsx`.

The reader turns on *Look up words* in Page Tools (off by default). With it on, a tap on a word, or a selected phrase, opens a gloss card for the sentence around it. The first send shows the exact payload and asks the user to confirm it (the preview checkbox persists); later sends go directly, with a *What was sent* disclosure on the card. The reply is one gloss string in context; lemma and part of speech are not returned yet. Limits: 120 characters for the word, 400 for the sentence, 300 for the gloss, and at most 8 prepared jobs held in Rust memory. A saved word is stored under the local library key `vocabulary` with its source URL (http and https only, query and fragment removed). Duplicates are rejected when they match exactly, and the list is capped at 500 words. Review uses a Leitner schedule with intervals of 0, 1, 3, 7 and 16 days. Saving, listing, reviewing and removing words is local; `gloss_prepare` and `gloss_send` call the provider, like any other AI request.

## Selection rewrite

> Status: Implemented. Code: `src-tauri/src/ai/rewrite.rs`, the page script `src-tauri/src/rewrite.js`, reversible redaction `redact::scrub_reversible` in `src-tauri/src/ai/redact.rs`, the shell-only `rewrite_*` commands in `commands.rs`, and the panel in `features/rewrite/RewritePanel.tsx`, opened from Page Tools.

The user selects text, or focuses an editable field, and picks rewrite, shorten, fix grammar or translate (with a target language). The panel offers an optional plain-text custom instruction, bounded to 500 characters. Rust redacts it along with the selected text, appends it after the fixed system instruction, and shows the complete payload in the preview before consent. The feature is enabled globally by default and can be disabled in AI settings; Page Tools also offers a per-site off switch, and Rust refuses prepare while disabled. The reply appears as a preview with Accept, offered only for an editable target and written back to the page, and Copy. Limits: 8,000 characters per request, at most 8 prepared jobs, and a language name of at most 60 characters. Sensitive fields are refused in the page script and again in Rust. A non-editable selection can be previewed and copied but is never written back.
## Page translation

> Status: Implemented. Code: `src-tauri/src/ai/page_translation.rs` (planner, prompts, parser, session),
> `src-tauri/src/page_translate.rs` and `page_translate.js` (the in-page scan and apply script),
> `commands.rs` (`page_translate_prepare`, `page_translate_send`, `page_translate_update`,
> `page_translate_stop`), `features/sheet/PageTranslate.tsx` and `pageTranslateStore.ts`.

Page translation translates the visible text of the page on screen, in place, through the active BYOK
provider. It is off by default and applies to one page at a time: opening the page tools and choosing
"Translate this page" starts the flow, and "Restore original text" undoes it. Display is bilingual
(a translation under each block) or replace.

The in-page script collects visible prose blocks only. It skips code, preformatted text, scripts,
form controls, `translate="no"`, `.notranslate` and editable regions, and it never reads a node that is
hidden. A scan returns at most 400 blocks and 30,000 characters, each block at most 1,000 characters.
Rust refuses the whole page when the scan reports a sensitive tag, applies the shared text redaction to
each block, and skips blocks that are redacted, oversized, or past the page cap. Skipped blocks are
counted, not sent. Batches go through the same provider path as reader translation. The shell shows the
units, skipped count, provider, model and exact payload before anything leaves the device, and the user
must tick consent before the send.

The script applies results as escaped text nodes only. It writes only nodes it still recognises: the
node must be connected, untracked, and unchanged since the scan. A mutation observer records text the
page adds later, so a repeat scan returns only new blocks. Restore puts the original text back and
removes every inserted translation. Progress is polled every two seconds from a store, not from the
panel, so a translation keeps running after the panel closes. Polling stops when the page reports done,
on an error, or on restore.

Known limit: navigation to another URL still ends the page session while leaving the translated flag set;
PR #796 separately addresses this by clearing translation state and polling on a URL change.

The "Never translate this site" switch in Page Tools persists per profile, hides the translation entry
for that site and is enforced in Rust before provider access. Glossary, viewport-lazy translation and
caching remain out of scope.

API keys never enter the shell or a webview.

## Video subtitle translation

Status: Implemented (page runtime, consent flow and settings); not run on a device or a live player.

Off by default, global and per site (Settings → Video controls). When on, the page script `video_subtitles.js` reads the caption cues the page has **already loaded** (`<track>` elements and the `textTracks` list of a custom player; it never fetches timed text itself, invariant 1). A page without captions is left untouched.

Sending goes through the same Rust flow as page translation:

1. `video_subtitles_prepare` returns exactly what will be sent (provider, model, cue and character counts, redacted payload). Nothing leaves before the reader confirms once for the page.
2. `video_subtitles_send` translates bounded batches with the reader's own provider (key stays in Rust). Output is untrusted plain text and must have one line per cue.
3. The page script renders the translation as a second line from a cue-time-indexed cache, follows the video, and polls for cues that appear later; only unseen cues are sent, within the page budgets (`MAX_CUES`, `MAX_PAGE_CHARS`).
4. `video_subtitles_stop` (or switching the option off, or navigating away) removes the overlay and ends the session.

The target language is a global default with an optional per-site override.

## Attached tabs

`collector_tabs_list` returns native site sessions in the active profile;
`collector_tabs_attach(chatId, sessionIds)` grants explicit, read-only attachment for that chat
(`tabs::Grants`, at most `MAX_ATTACHED_TABS` = 3 besides the page on screen; Rust refuses more).
`collector_tabs_end(chatId)` clears its grants, and `siteview:closed` drops grants for a closed
session. Snapshot content is untrusted and cannot add attachments. Grants are in-memory only.

- **Collector assistant.** The conversation has a picker for them ("Add context"). It is sent the
  attached tabs' ids with each request (`tabIds`, checked against the live sessions of the active
  profile).
- **Page chat.** `ai_prepare` carries the chat's id (`chatId`); the current tab stays the default,
  and each attached tab gets its own redacted snapshot after it in the request, so the *preview
  before send* shows every one. The command bar's chat (`features/ai/AttachedTabs.tsx`, state in
  `chatStore`: `tabs`, `attached`, `attach`, `detach`) lists the attached tabs as removable chips
  with a picker for the other open tabs of the profile; it shows nothing while no other tab is
  open. Attaching in a chat that does not exist yet starts it. Each chat keeps its own set, and
  deleting the chat (or clearing all chats) ends its grants. The assistant still changes only the
  page on screen: a proposal is previewed on, and saved for, the current site; attached tabs are
  read for context only, and the prompt tells the model so. A proposal is bound in Rust to the
  page on screen (its recipe or `custom.<domain>`, selectors counted against its snapshot), so a
  rule written from an attached tab matches nothing there and goes through the repair round.

## Approved page actions

Page actions are a separate, bounded flow; existing recipe tools remain read-only. `ai_page_action_prepare` captures a redacted snapshot and previews the exact provider payload. The reader explicitly sends that preview; Rust validates the response against a closed click/type/scroll schema and returns one step card. Only `ai_page_action_approve` evaluates the one-shot action in Rust after a fresh snapshot and page-origin/URL check. Skip consumes a proposal without running it; Stop, navigation, session closure, Incognito switching, errors, and the 15-step cap end the run. Targets are snapshot-issued `om-N` references, never CSS selectors. Typing refuses password, OTP, payment and card fields in Rust and again in the page runner. The page runner is inert until the shell calls it after approval.
