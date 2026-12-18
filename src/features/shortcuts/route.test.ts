import { describe, expect, it } from "vitest";
import { parseShortcutRoute } from "./route";

describe("parseShortcutRoute", () => {
  it("reads a favorite id", () => {
    expect(parseShortcutRoute("openmedia://favorite/fav-1_a.b~c")).toEqual({
      kind: "favorite",
      id: "fav-1_a.b~c",
    });
  });

  it("refuses links that try to apply a focus mode, and anything else", () => {
    for (const value of [
      "openmedia://shortcut",
      "openmedia://shortcut/focus/abc",
      "openmedia://focus/abc",
      "openmedia://shortcut?kind=focus&id=abc",
      "openmedia://shortcut#x",
      "openmedia://favorite/",
      "openmedia://favorite/a/b",
      "openmedia://favorite/a b",
      "openmedia://favorite/%2e%2e",
      "openmedia://favorite/..%2fsecret",
      "openmedia://favorite/a?next=https://example.com",
      `openmedia://favorite/${"x".repeat(129)}`,
      "openmedia://user@favorite/a",
      "openmedia://favorite:80/a",
      "openmedia://widget/local/counter-1",
      "https://favorite/a",
      "not a url",
    ]) {
      expect(parseShortcutRoute(value), value).toBeNull();
    }
  });
});
