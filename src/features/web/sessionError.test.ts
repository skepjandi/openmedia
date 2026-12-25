import { describe, expect, it } from "vitest";
import { failureMessageKey } from "./sessionError";

describe("failureMessageKey", () => {
  it.each([
    ["offline", "web.reason.offline"],
    ["cannotFindServer", "web.reason.cannotFindServer"],
    ["timedOut", "web.reason.timedOut"],
    ["connectionReset", "web.reason.connectionReset"],
    ["secureConnectionFailed", "web.reason.secureConnectionFailed"],
    ["localNetworkBlocked", "web.reason.localNetworkBlocked"],
  ] as const)("maps %s to its localized message", (reason, key) => {
    expect(failureMessageKey(reason)).toBe(key);
  });
});
