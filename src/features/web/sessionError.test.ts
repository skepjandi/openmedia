import { describe, expect, it } from "vitest";
import { visibleSessionError } from "./sessionError";

const failure = { session: "front", message: "The network connection was lost." };

describe("visibleSessionError", () => {
  it("shows the failure of the page in front", () => {
    expect(visibleSessionError(failure, "front")).toBe("The network connection was lost.");
  });

  it("keeps quiet about a page warming up behind it", () => {
    expect(visibleSessionError({ ...failure, session: "warming" }, "front")).toBeNull();
  });

  it("keeps quiet when no page is in front", () => {
    expect(visibleSessionError(failure, null)).toBeNull();
  });
});
