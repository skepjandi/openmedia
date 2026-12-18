# Email tracker spike

> **Status: Decision (no implementation).** The required host and URL-shape measurements have not been made in the supported webviews.

## Decision

Do not add an email-tracker filter category or webmail recipe yet. The issue's central premise is that Gmail and Yahoo proxy remote images, hiding the original tracker host from network blocking. Blocking the proxy host would suppress legitimate message images, not selectively stop tracking; fragment-based original URLs are not visible to WebKit request filters. No safe per-message signal can be built from the existing recipe primitives.

Do not rewrite Outlook SafeLinks, Google redirects, or Proofpoint wrappers as an email-specific recipe. `redirect` operates on the page's own pathname and navigates; it cannot rewrite arbitrary link `href` attributes. The existing link cleaner runs only when the reader follows a link and has no mail-wrapper rules. A script would be a customization, but shipped recipes' script policy forbids navigation and automation; adding a special script would violate that boundary. No implementation is justified without measurements and a safe primitive.

## Evidence and options

| Option | Verdict | Reason |
|---|---|---|
| Optional email tracker host list | No-go pending measurements | Proxy hosts carry ordinary images, and original tracker URLs may be encoded in fragments unavailable to request filtering. A host block risks breaking all remote email images. |
| Webmail recipe with link unwrapping | No-go | The declarative recipe format has no arbitrary `href` rewrite. `redirect` is a route redirect, not a link mutation. A script that mutates links is outside the imported/shared script policy. |
| Generic email-tracker signal | No-go | No page-independent data signal or safe declarative primitive currently exists. Heuristics risk false positives; sender-side pixels would require a server and are explicitly excluded. |

The issue's requested measurements across Gmail, Outlook and Yahoo, on the target webviews, were not run on devices. The cited proxy behavior and prior-art descriptions are issue research, not measurements by this implementation. Revisit only with reproducible measurements of actual request URLs and link shapes, including whether the original address is in the query or fragment, and a design that does not block ordinary images or automate navigation.

## References

- [Ad Blocking](./ad-blocking.md)
- [Recipe Format](./recipe-format.md)
- [Script Policy](./script-policy.md)
- Issues [#725](https://github.com/skepjandi/openmedia/issues/725), [#793](https://github.com/skepjandi/openmedia/issues/793), [#791](https://github.com/skepjandi/openmedia/issues/791)
