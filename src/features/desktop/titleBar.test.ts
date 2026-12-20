import { describe, expect, it } from "vitest";
import { addressTarget, shortAddress, titleBarActive } from "./titleBar";

const context = {
  searchEngine: "google" as const,
  customSearchEngines: [],
  activeCustomSearchEngine: null,
};

describe("addressTarget", () => {
  it("opens what looks like an address", () => {
    expect(addressTarget("example.com/a b".split(" ")[0], context)).toEqual({
      kind: "address",
      url: "https://example.com/a",
    });
  });

  it("searches anything else, even text the command bar would hand to the assistant", () => {
    const target = addressTarget("hide the sidebar on this page", context);
    expect(target?.kind).toBe("search");
    expect(target?.url).toContain("hide%20the%20sidebar");
  });

  it("uses a custom engine for !nickname text", () => {
    const custom = [{ name: "Wiki", nickname: "w", urlTemplate: "https://wiki.test/?q=%s" }];
    expect(addressTarget("!w tauri", { ...context, customSearchEngines: custom })?.url).toBe(
      "https://wiki.test/?q=tauri",
    );
  });

  it("does nothing for empty text", () => {
    expect(addressTarget("   ", context)).toBeNull();
  });
});

describe("shortAddress", () => {
  it("drops the scheme and a lone trailing slash", () => {
    expect(shortAddress("https://example.com/")).toBe("example.com");
    expect(shortAddress("http://example.com/a/")).toBe("example.com/a");
    expect(shortAddress("https://example.com/a?b=1")).toBe("example.com/a?b=1");
  });
});

describe("titleBarActive", () => {
  it("is drawn on Windows and Linux, not on a Mac or Android", () => {
    expect(titleBarActive("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")).toBe(true);
    expect(titleBarActive("Mozilla/5.0 (X11; Linux x86_64)")).toBe(true);
    expect(titleBarActive("Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0)")).toBe(false);
    expect(titleBarActive("Mozilla/5.0 (Linux; Android 14)")).toBe(false);
  });
});
