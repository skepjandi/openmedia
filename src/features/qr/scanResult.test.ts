import { describe, expect, it, vi } from "vitest";
import { describeScan, openScannedAddress } from "./scanResult";

describe("describeScan", () => {
  it("reads a secure link as an address with no warnings", () => {
    expect(describeScan("https://example.com/a?b=1")).toEqual({
      kind: "address",
      address: "https://example.com/a?b=1",
      host: "example.com",
      warnings: [],
    });
  });

  it("warns about plain http, shorteners and punycode names", () => {
    const result = describeScan("http://bit.ly/x");
    expect(result).toMatchObject({ kind: "address", warnings: ["plainHttp", "shortener"] });
    expect(describeScan("https://xn--mnchen-3ya.de")).toMatchObject({
      kind: "address",
      warnings: ["punycode"],
    });
  });

  it("keeps script links, Wi-Fi payloads and plain words as text", () => {
    expect(describeScan("javascript:alert(1)")).toEqual({
      kind: "text",
      text: "javascript:alert(1)",
    });
    expect(describeScan("WIFI:S:home;T:WPA;P:secret;;")).toMatchObject({ kind: "text" });
    expect(describeScan("  hello world ")).toEqual({ kind: "text", text: "hello world" });
  });
});

describe("openScannedAddress", () => {
  const link = describeScan("https://example.com/a");

  it("never opens an address that was not confirmed", () => {
    const open = vi.fn();
    expect(openScannedAddress(link, false, open)).toBe(false);
    expect(open).not.toHaveBeenCalled();
  });

  it("opens a confirmed address exactly once", () => {
    const open = vi.fn();
    expect(openScannedAddress(link, true, open)).toBe(true);
    expect(open).toHaveBeenCalledExactlyOnceWith("https://example.com/a");
  });

  it("never opens text, even when confirmed", () => {
    const open = vi.fn();
    expect(openScannedAddress(describeScan("WIFI:S:home;;"), true, open)).toBe(false);
    expect(open).not.toHaveBeenCalled();
  });
});
