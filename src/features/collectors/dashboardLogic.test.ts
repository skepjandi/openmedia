import { describe, expect, it } from "vitest";
import { formatDashboardError, insertAtSelection } from "./dashboardLogic";

describe("dashboard editor helpers", () => {
  it("inserts a binding at the cursor and replaces selected text", () => {
    expect(insertAtSelection("<p>price</p>", 3, 8, "{{local.price.usd}}")).toEqual({
      text: "<p>{{local.price.usd}}</p>",
      cursor: 22,
    });
  });

  it("formats validator errors as plain dashboard guidance", () => {
    expect(
      formatDashboardError("collector: invalid dashboard: binding refers to a sensitive field"),
    ).toBe("Dashboard could not be previewed: binding refers to a sensitive field");
  });
});
