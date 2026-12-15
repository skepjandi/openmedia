import { describe, expect, it } from "vitest";
import { parseWidgetRoute } from "./widgetRoute";

describe("parseWidgetRoute", () => {
  it("accepts page, item, and local widget routes with encoded identifiers", () => {
    expect(parseWidgetRoute("openmedia://widget/page/store-1/prices%20today")).toEqual({
      kind: "page",
      collectorId: "store-1",
      pageId: "prices today",
    });
    expect(parseWidgetRoute("openmedia://widget/collector/store-1")).toEqual({
      kind: "collector",
      collectorId: "store-1",
    });
    expect(parseWidgetRoute("openmedia://widget/item/store-1/a%2Fb%3Fc")).toEqual({
      kind: "item",
      collectorId: "store-1",
      itemId: "a/b?c",
    });
    expect(parseWidgetRoute("openmedia://widget/local/counter-1")).toEqual({
      kind: "local",
      widgetId: "counter-1",
    });
  });

  it("rejects malformed, unrelated, ambiguous, or unbounded routes", () => {
    for (const value of [
      "not a url",
      "https://widget/page/store-1/prices",
      "openmedia://other/page/store-1/prices",
      "openmedia://widget/page/store-1/prices?next=https://example.com",
      "openmedia://widget/page/store-1/prices#section",
      "openmedia://widget/page/store-1/%E0%A4%A",
      "openmedia://widget/page/store-1/",
      "openmedia://widget/page/../prices",
      `openmedia://widget/item/store-1/${"x".repeat(513)}`,
    ]) {
      expect(parseWidgetRoute(value)).toBeNull();
    }
  });
});
