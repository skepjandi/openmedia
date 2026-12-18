# Approved Page Actions

> **Status: Design.** Page actions are not implemented. This decision defines a possible built-in-assistant capability; it does not grant a site view new IPC or authorize current assistant tools to act on pages.

## Decision

**Go on a narrowly bounded design; no-go on shipping page-action execution until the full shell-to-page path can be implemented and tested end to end.** No Rust step model is added in this change: there is no consumer for it today, and an unconsumed model would imply a safety guarantee the application does not enforce.

If implemented, the built-in assistant may propose only `click`, `type` and `scroll` steps. The reader previews and approves each exact step separately immediately before it runs. Approval of a plan, chat request or earlier step never approves a later step. The assistant cannot trigger page actions merely by returning a proposal.

This is a bounded exception to architecture invariant 7: the reader explicitly asks their own assistant to act on their own page. It is not a recipe rule, general automation API or capability for imported/shared content.

## Threat model

The site and its scripts are hostile. Visible text, labels, attributes, links and snapshots can contain prompt injection intended to make the model act outside the reader's request. Model output is also untrusted. A compromised or changing page can move controls, replace nodes, react to events, or misrepresent what a target does. The shell must assume that a page can observe any action delivered to its own DOM and can cause its own effects in response.

The design limits confused-deputy and replay risks as follows:

- Treat snapshot content and proposed actions as evidence/data, never instructions or authority. The reader's request and a fixed system policy define intent.
- Every proposed step is shown in the trusted shell with its verb, target label/role and outline, and exact text for `type`. Require a distinct reader approval for that step; no hidden, batched or auto-approved steps. Keep a visible Stop control while a run is active.
- Bind a step to an opaque element reference from the latest redacted snapshot, a snapshot generation, the active session and its origin. Do not accept arbitrary selectors or model-supplied scripts. Before executing, Rust and the executor must establish the reference still belongs to that snapshot and session; stale or missing references fail closed.
- Pin a run to the page's origin as captured for that run. Recheck it before each step and stop on navigation or origin change. Refuse a click whose target is a link to another origin, including redirects/URL changes caused by page behavior; never use the action runner to navigate.
- A hard, finite step budget bounds each run. The final value must be chosen and tested as part of an implementation; exceeding it stops the run and requires a new reader request.
- Keep a shell-visible audit trail of every proposed, approved, refused, attempted, completed and stopped step, including the target and exact typed text. It must distinguish an approval from a successful effect; the page can change or ignore an action. No page-provided text can rewrite or hide this trusted audit view.
- Do not execute actions on password, payment/card, or one-time-code fields, or on submit/send/buy/delete controls. Never submit a form, dispatch a submit, press Enter as a submission shortcut, or click a submit control. Field classification must fail closed for ambiguous fields; page labels and metadata are hostile hints, not proof that a field is safe.
- Revalidate target semantics and safety immediately before each action. A click is limited to an eligible non-submit control; typing is limited to an eligible non-sensitive editable field and the exact text shown in the approval; scrolling is bounded to the approved page/container and distance. Page reactions remain possible, so each next step requires a new preview and approval.

The existing read-only snapshot path redacts page data in Rust before provider requests. A proposed target may refer only to a reference derived from that redacted snapshot; typed text is reader-provided action data, not extra page context, and must not be added to snapshots, provider requests, logs or persistent storage. The shell approval must show exactly what will be typed even if that text is sensitive.

## Incognito

Do not run page actions in Incognito by default. Any future opt-in must be explicit for the current Incognito session, not inherited from normal browsing. Keep the run, approvals and visible audit trail in memory only; discard them when Incognito ends. Do not save action history, proposed steps or typed text to profile storage, chats, recipes or backups. All per-step checks and prohibitions remain in force.

## Alternatives considered

| Approach | Verdict | Reason |
|---|---|---|
| Let the model emit JavaScript or a userscript | Reject | Arbitrary page-world code is opaque at action time and can do far more than the reader sees in a step preview. Existing assistant script rules are a separate user-accepted recipe capability, not a safe executor for this feature. |
| Approve one complete plan, then run it | Reject | Page text can prompt-inject a dangerous later step; a plan-level approval does not let the reader inspect changed context immediately before each action. |
| Add a closed step grammar with per-step confirmation | Preferred design | Each action can be bounded, target-validated and individually approved in trusted UI without adding site-view IPC. It still cannot prevent the page's own event handlers from reacting to an approved action. |
| Keep the assistant read-only | Current behavior | This is the only shipped behavior. It preserves the existing trust boundary until an end-to-end action path and tests exist. |

## Platform verdicts

The existing architecture provides Rust-only page evaluation, so an action runner need not expose a new command to a site view. That does not by itself prove the required target binding, native interaction behavior or safety on any platform.

| Platform | Verdict | Why |
|---|---|---|
| iOS | Candidate for first implementation; not approved to ship yet | The native site-view evaluation path exists and iOS has the strongest current verification. Add end-to-end tests for origin pinning, fresh snapshot references, refusals, stop and per-step approval before enabling it. |
| Android | Feasible in principle; deferred pending verification | The native plugin has an evaluation path, but broader device behavior is not verified. The same action/refusal cases must be exercised through the Android adapter before enablement. |
| macOS | Feasible in principle; deferred pending verification | Desktop evaluation is Rust-only, but child-webview behavior and the trusted overlay/approval path need end-to-end verification. |
| Windows | Deferred | The shared desktop path exists, but runtime behavior is not verified on Windows; no enablement based only on compilation. |
| Linux | Deferred | The shared desktop path exists, but runtime behavior is not verified on Linux; no enablement based only on compilation. |

The design is site-agnostic. Before shipping on any platform, verify at least three unrelated sites, including a page with no eligible target, and exercise nested frames, stale/replaced targets, navigation, hostile page text and the refusal cases. Device/platform behavior remains unverified until those checks are run.

## Implementation gate

A future implementation is one vertical slice, not a standalone Rust model: Rust validation and per-step state, shell approval/audit UI, and a Rust-only page executor that revalidates against the latest snapshot. Tests must cover the complete contract, including rejected or repeated approvals, stale references, origin changes, sensitive fields, submit controls, cross-origin links, step-budget exhaustion, Stop, and Incognito cleanup. Until those consumers and tests land, current tools remain read-only and no page-action step may run.

## See also

[AI Assistant](./ai-assistant.md) · [Security](./security.md) · [Script Policy](./script-policy.md)
