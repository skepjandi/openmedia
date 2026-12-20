import { describe, expect, it } from "vitest";
import { isLinux, isWindows, supportsPdfViewer } from "./platform";

const LINUX_DESKTOP = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko)";
const ANDROID = "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36";
const WINDOWS = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36";
const MAC = "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/605.1.15";

describe("isLinux", () => {
  it("is true only for Linux desktop, not Android", () => {
    expect(isLinux(LINUX_DESKTOP)).toBe(true);
    expect(isLinux(ANDROID)).toBe(false);
    expect(isLinux(WINDOWS)).toBe(false);
    expect(isLinux(MAC)).toBe(false);
  });
});

describe("isWindows", () => {
  it("is true only for Windows", () => {
    expect(isWindows(WINDOWS)).toBe(true);
    expect(isWindows(LINUX_DESKTOP)).toBe(false);
    expect(isWindows(ANDROID)).toBe(false);
    expect(isWindows(MAC)).toBe(false);
  });
});

describe("supportsPdfViewer", () => {
  it("targets Android and Linux desktop only", () => {
    expect(supportsPdfViewer(LINUX_DESKTOP)).toBe(true);
    expect(supportsPdfViewer(ANDROID)).toBe(true);
    expect(supportsPdfViewer(WINDOWS)).toBe(false);
    expect(supportsPdfViewer(MAC)).toBe(false);
  });
});
