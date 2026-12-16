import type { Translate } from "./translate";

/** The code Rust sends when the settings lock refuses to relax a restriction. */
export const USAGE_LOCKED = "usage-locked";

type MessageKey = Parameters<Translate>[0];

/** The reasons Rust gives for refusing a login the person typed in. */
const LOGIN_FORM_MESSAGES = new Map<string, MessageKey>([
  ["login-url", "passwords.errUrl"],
  ["login-password", "passwords.errPassword"],
  ["login-totp", "passwords.errTotp"],
  ["login-duplicate", "passwords.errDuplicate"],
  ["login-invalid", "passwords.errInvalid"],
]);

/**
 * The message for something that went wrong. Rust sends short fixed texts, so what reaches the
 * user is already safe to show; anything the app cannot describe gets a translated line.
 */
export function describeError(error: unknown, t: Translate): string {
  if (error === USAGE_LOCKED) return t("usage.lock.refused");
  if (typeof error === "string") {
    const message = LOGIN_FORM_MESSAGES.get(error);
    return message ? t(message) : error;
  }
  return error instanceof Error ? error.message : t("app.unknownError");
}
