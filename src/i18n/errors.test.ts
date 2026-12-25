import { describe, expect, it } from "vitest";
import { describeError, USAGE_LOCKED } from "./errors";
import { createTranslator } from "./translate";

describe("describeError", () => {
  const t = createTranslator("en");

  it("explains the settings lock refusal", () => {
    expect(describeError(USAGE_LOCKED, t)).toBe(t("usage.lock.refused"));
  });

  it("explains a login the form refused", () => {
    expect(describeError("login-duplicate", t)).toBe(t("passwords.errDuplicate"));
  });

  it("explains a rule the editor refused", () => {
    expect(describeError("rule-selector-empty", t)).toBe(t("rules.editor.error.selectorEmpty"));
  });

  it("localizes a capture refused by the pixel limit", () => {
    expect(describeError("page-capture-too-large", t)).toBe(t("pageTools.captureTooLarge"));
  });

  it("says what to set up when the device has no screen lock", () => {
    expect(describeError("no-screen-lock", t)).toBe(t("favoriteLock.noScreenLock"));
  });

  it("passes other Rust messages through", () => {
    expect(describeError("invalid usage record: invalid host", t)).toBe(
      "invalid usage record: invalid host",
    );
  });
});
