# Userscript import

> **Status: Implemented.** `.user.js` files are parsed locally by `src-tauri/src/recipes/userscript.rs` and previewed in `src/features/settings/UserScriptImport.tsx`. The user accepts the complete code and scanner findings before the recipe is saved. No assistant review is implemented.

The importer creates one `origin: user` personal recipe and never executes, fetches, or sends the script during import. The reader's ordinary script-rule path performs recipe validation; scripts run only after the user accepts and saves. The recipe uses `custom.<slug>` identity and remains personal rather than shareable as an imported recipe.

Supported metadata: `@name`, `@match`, `@include`, `@exclude`, `@grant`, `@run-at`, `@version`, and `@description`. URL-pattern conversion is validated by the existing recipe matcher. Patterns that cannot be represented safely, including regex includes, are refused. Any `@exclude` is refused rather than silently broadening execution. Only `@grant none` is accepted; GM grants, `unsafeWindow`, remote-code directives, and unsupported `@run-at` values are refused or reported. The app's existing timing is after `DOMContentLoaded`; `document-start` is not emulated.

The preview shows the exact script code and `script_policy::scan` findings as power warnings. That scanner report is not a safety guarantee for a personal script; the reader's explicit review and acceptance is the trust boundary. Assistant review is deferred: it would require a separate exact-payload provider consent and review flow.

## References

- [Script Policy](./script-policy.md)
- [Recipe Format](./recipe-format.md)
- [UserCSS import and assistant preview](../../src/features/settings/UserCssImport.tsx) (implementation precedent)
- Issues [#728](https://github.com/skepjandi/openmedia/issues/728), [#773](https://github.com/skepjandi/openmedia/issues/773), [#801](https://github.com/skepjandi/openmedia/issues/801)
