# Userscript import

> **Status: Implemented.** `.user.js` files are parsed locally by `src-tauri/src/recipes/userscript.rs` and previewed in `src/features/settings/UserScriptImport.tsx`. The user accepts the complete code and scanner findings before the recipe is saved. Optional assistant review is available through `src-tauri/src/ai/userscript_review.rs`; it sends only after the reader reviews the exact redacted payload and gives consent.

The importer creates one `origin: user` personal recipe and never executes, fetches, or sends the script during import. The reader's ordinary script-rule path performs recipe validation; scripts run only after the user accepts and saves. The recipe uses `custom.<slug>` identity and remains personal rather than shareable as an imported recipe.

Supported metadata: `@name`, `@match`, `@include`, `@exclude`, `@grant`, `@run-at`, `@version`, and `@description`. URL-pattern conversion is validated by the existing recipe matcher. Patterns that cannot be represented safely, including regex includes, are refused. Any `@exclude` is refused rather than silently broadening execution. Only `@grant none` is accepted; GM grants, `unsafeWindow`, remote-code directives, and unsupported `@run-at` values are refused or reported. The app's existing timing is after `DOMContentLoaded`; `document-start` is not emulated.

The preview shows the exact script code and `script_policy::scan` findings as power warnings. That scanner report is not a safety guarantee for a personal script; the reader's explicit review and acceptance are the trust boundary. Before accepting, the reader can ask the configured assistant to explain the script and flag concrete risks. Rust redacts the source with `redact::scrub_text`, caps the source sent at 128 KiB, and stores a single-use prepared request for five minutes. `userscript_review_prepare` returns the exact prompt payload and a token estimate without contacting the provider; only `userscript_review_send` sends it, after the reader sees the preview and chooses Send. The response is plain text only and never changes or accepts the imported recipe.

## References

- [Script Policy](./script-policy.md)
- [Recipe Format](./recipe-format.md)
- [UserCSS import and assistant preview](../../src/features/settings/UserCssImport.tsx) (implementation precedent)
- Issues [#728](https://github.com/skepjandi/openmedia/issues/728), [#773](https://github.com/skepjandi/openmedia/issues/773), [#801](https://github.com/skepjandi/openmedia/issues/801)
