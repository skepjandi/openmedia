import { describe, expect, it } from "vitest";
import { createActivityReporter } from "./autoClear";

describe("createActivityReporter", () => {
  it("reports the first input and then at most once per interval", () => {
    let clock = 0;
    let reports = 0;
    const report = createActivityReporter(
      () => {
        reports += 1;
      },
      10_000,
      () => clock,
    );

    report();
    clock = 5_000;
    report();
    expect(reports).toBe(1);

    clock = 10_000;
    report();
    expect(reports).toBe(2);
  });
});
