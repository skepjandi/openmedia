import { describe, expect, it } from "vitest";
import { externalWebUrl, normalizeWebUrl } from "./url";

describe("normalizeWebUrl", () => {
  it("adds https to bare hosts", () => {
    expect(normalizeWebUrl("instagram.com")).toBe("https://instagram.com/");
    expect(normalizeWebUrl("  www.youtube.com/feed ")).toBe("https://www.youtube.com/feed");
  });

  it("keeps explicit http and https", () => {
    expect(normalizeWebUrl("http://example.com/a?b=1")).toBe("http://example.com/a?b=1");
    expect(normalizeWebUrl("HTTPS://Example.com")).toBe("https://example.com/");
  });

  it("treats host:port as a host, not a scheme", () => {
    expect(normalizeWebUrl("example.com:8443")).toBe("https://example.com:8443/");
  });

  it("reads an address on the reader's own network or machine as http", () => {
    expect(normalizeWebUrl("localhost:3000")).toBe("http://localhost:3000/");
    expect(normalizeWebUrl("192.168.1.1")).toBe("http://192.168.1.1/");
    expect(normalizeWebUrl("10.0.0.2:8080/admin?tab=1")).toBe("http://10.0.0.2:8080/admin?tab=1");
    expect(normalizeWebUrl("printer.local")).toBe("http://printer.local/");
    expect(normalizeWebUrl("[::1]:8080")).toBe("http://[::1]:8080/");
  });

  it("keeps https for a site that only looks like one, and where it was typed", () => {
    expect(normalizeWebUrl("192.168.1.1.example.com")).toBe("https://192.168.1.1.example.com/");
    expect(normalizeWebUrl("local.example.com")).toBe("https://local.example.com/");
    expect(normalizeWebUrl("https://192.168.1.1")).toBe("https://192.168.1.1/");
  });

  it("rejects non-web schemes", () => {
    for (const input of [
      "javascript:alert(1)",
      "file:///etc/passwd",
      "data:text/html,hi",
      "ipc://localhost/x",
    ]) {
      expect(normalizeWebUrl(input)).toBeNull();
    }
  });

  it("rejects text that is not a host", () => {
    for (const input of ["", "   ", "not a url", "justoneword"]) {
      expect(normalizeWebUrl(input)).toBeNull();
    }
  });
});

describe("externalWebUrl", () => {
  it("accepts only bounded absolute HTTP and HTTPS addresses", () => {
    expect(externalWebUrl("https://example.com/a?q=1")).toBe("https://example.com/a?q=1");
    expect(externalWebUrl("http://localhost:3000")).toBe("http://localhost:3000/");
    expect(externalWebUrl("javascript:alert(1)")).toBeNull();
    expect(externalWebUrl("openmedia://open")).toBeNull();
    expect(externalWebUrl("https://user:pass@example.com")).toBeNull();
    expect(externalWebUrl("x".repeat(8193))).toBeNull();
  });
});
