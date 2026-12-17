import { describe, expect, it } from "vitest";
import { USERCSS_MAX_BYTES, usercssFileFits } from "./usercssLimit";

describe("usercssFileFits", () => {
  it("accepts a file up to the limit and refuses one byte more", () => {
    expect(usercssFileFits(USERCSS_MAX_BYTES)).toBe(true);
    expect(usercssFileFits(USERCSS_MAX_BYTES + 1)).toBe(false);
  });
});
