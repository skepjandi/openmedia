import type { MessageKey } from "./messages";
import type { Translate } from "./translate";

/** The code Rust sends when the settings lock refuses to relax a restriction. */
export const USAGE_LOCKED = "usage-locked";
/** The code for an address a running focus session does not allow. */
export const NAVIGATION_REFUSED = "navigation-refused";

/** The reasons Rust gives for refusing a login the person typed in. */
const LOGIN_FORM_MESSAGES = new Map<string, MessageKey>([
  ["login-url", "passwords.errUrl"],
  ["login-password", "passwords.errPassword"],
  ["login-totp", "passwords.errTotp"],
  ["login-duplicate", "passwords.errDuplicate"],
  ["login-invalid", "passwords.errInvalid"],
]);

/** The codes Rust sends when the rule editor refuses a rule, each with its sentence. */
const RULE_EDITOR_ERRORS: Partial<Record<string, MessageKey>> = {
  "rule-label-invalid": "rules.editor.error.label",
  "rule-selector-empty": "rules.editor.error.selectorEmpty",
  "rule-selector-too-long": "rules.editor.error.selectorTooLong",
  "rule-selector-characters": "rules.editor.error.selectorCharacters",
  "rule-selector-brackets": "rules.editor.error.selectorBrackets",
  "rule-selector-complex": "rules.editor.error.selectorComplex",
  "rule-page-hidden": "rules.editor.error.pageHidden",
  "rule-declarations-empty": "rules.editor.error.declarationsEmpty",
  "rule-property-unknown": "rules.editor.error.propertyUnknown",
  "rule-property-repeated": "rules.editor.error.propertyRepeated",
  "rule-value-invalid": "rules.editor.error.valueInvalid",
  "rule-site-unnamed": "rules.editor.error.siteUnnamed",
  "rule-recipe-mismatch": "rules.editor.error.recipeMismatch",
  "rule-not-editable": "rules.editor.error.notEditable",
  "rule-not-found": "rules.editor.error.ruleNotFound",
};

/** The codes Rust sends when a focus session refuses to start or to end early. */
const FOCUS_SESSION_ERRORS: Partial<Record<string, MessageKey>> = {
  "focus-session-active": "focus.alreadyRunning",
  "focus-session-locked": "focus.locked",
};

const PAGE_CAPTURE_ERRORS: Partial<Record<string, MessageKey>> = {
  "page-capture-too-large": "pageTools.captureTooLarge",
};

/** The code Android sends when the device has no lock to check its owner with. */
const OWNER_CHECK_ERRORS: Partial<Record<string, MessageKey>> = {
  "no-screen-lock": "favoriteLock.noScreenLock",
};

/** The codes Rust sends when a vote, a review or a report did not go through. */
const FEEDBACK_ERRORS: Partial<Record<string, MessageKey>> = {
  "feedback-sign-in": "feedback.error.signIn",
  "feedback-blocked": "feedback.error.blocked",
  "feedback-refused": "feedback.error.refused",
  "feedback-busy": "feedback.error.busy",
  "feedback-offline": "feedback.error.offline",
  "feedback-unavailable": "feedback.error.unavailable",
};

/**
 * The message for something that went wrong. Rust sends short fixed texts, so what reaches the
 * user is already safe to show; anything the app cannot describe gets a translated line.
 */
export function describeError(error: unknown, t: Translate): string {
  if (error === USAGE_LOCKED) return t("usage.lock.refused");
  if (error === NAVIGATION_REFUSED) return t("focus.blocked");
  if (typeof error === "string") {
    const message =
      LOGIN_FORM_MESSAGES.get(error) ??
      RULE_EDITOR_ERRORS[error] ??
      FOCUS_SESSION_ERRORS[error] ??
      PAGE_CAPTURE_ERRORS[error] ??
      OWNER_CHECK_ERRORS[error] ??
      FEEDBACK_ERRORS[error];
    return message ? t(message) : error;
  }
  return error instanceof Error ? error.message : t("app.unknownError");
}
