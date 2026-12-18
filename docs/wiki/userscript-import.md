# Userscript import

> **Status: Design.** No `.user.js` importer exists. This page records the trust boundary and implementation decision for issue #728.

## Decision

A `.user.js` is not an imported recipe. Imported recipe scripts must pass the default-deny script policy and most general userscripts will not; weakening that policy or labeling imported code as trusted is not acceptable. The import path must create a personal `origin: user` recipe with `custom.<slug>` identity and one script rule. The existing user-script tier is explicitly the reader's own code: show the complete source and the scanner's powers/findings, then require a deliberate Save/accept action. Never run it while parsing, previewing, or reviewing. It remains local and personal, not shareable as imported content.

The assistant review is not included in the initial importer. The configured-provider consent/preview flow could be reused, but a script review prompt and exact reviewed payload require a separate security-focused change. Until then the importer must clearly identify scanner findings and not describe them as an assistant review.

## Metadata handling

Parse only a bounded `// ==UserScript==` metadata block. Support `@name`, `@match` and `@include`, `@exclude`, `@grant`, and `@run-at`; report every ignored or unsupported directive. Match/exclude scope must be represented without broadening execution: `@exclude` cannot be silently discarded. If the recipe matcher cannot encode exclusions exactly, reject that import rather than produce a broader recipe. `@include` patterns require explicit translation and validation, not permissive glob guessing.

Reject the import if it declares a `GM_*` grant, even when the API name appears superficially harmless, until the app has a documented, enforced implementation. In particular, no `GM_xmlhttpRequest`, cookie, web-request, storage, download, menu or style API is emulated. Reject remote code directives such as `@require`; never fetch updates, code or metadata. Unknown grants and unsupported run-at values are reported and cannot be silently accepted. Since the current `script` rule runs after `DOMContentLoaded`, `@run-at document-start` must not be claimed as supported; preserve only the existing timing or refuse if the script requires earlier timing.

## Acceptance and reporting

Use the existing `script_policy::scan` to report powers/findings, not to silently rewrite the user's source. The scanner's default-deny policy is a useful warning for the personal-script review but is not a substitute for understanding arbitrary user code. The save action must submit the recipe through Rust validation and persist it only after acceptance; the recipe preview must show the exact code. No script can execute during import or assistant review.

## Options considered

| Option | Verdict | Reason |
|---|---|---|
| Save as `origin: imported` | Rejected | The default-deny policy intentionally refuses many useful scripts; pretending those are valid imports creates misleading behavior. |
| Treat every file as trusted | Rejected | File origin cannot establish trust and would bypass invariant 4. |
| Save as the reader's own personal script | Chosen | Matches the existing `user` trust tier and invariants 4 and 7: code and powers are visible, acceptance precedes execution, and no share path is granted. |
| Implement selected GM APIs | Deferred / not in scope | Each API expands persistent state, download/network behavior or webview capabilities; absent need, no implementation is safe to claim. |
| Assistant review during import | Deferred | Requires configured-provider consent and a preview of the exact source sent; not required to establish the import trust model. |

## References

- [Script Policy](./script-policy.md)
- [Recipe Format](./recipe-format.md)
- [UserCSS import and assistant preview](../../src/features/settings/UserCssImport.tsx) (implementation precedent)
- Issues [#728](https://github.com/skepjandi/openmedia/issues/728), [#773](https://github.com/skepjandi/openmedia/issues/773), [#801](https://github.com/skepjandi/openmedia/issues/801)
