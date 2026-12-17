import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  NO_FOCUS,
  addressOf,
  durationSeconds,
  focusSession,
  parseSites,
  remainingAt,
  useFocusSession,
  validMinutes,
} from "./focusSession";
import type { FocusStatus } from "../../shared/ipc";
import type { Session } from "../web/sessions";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const running: FocusStatus = {
  active: true,
  remainingSeconds: 1500,
  noEarlyExit: true,
  allowedSites: ["example.com"],
};

beforeEach(() => {
  vi.mocked(invoke).mockReset();
  useFocusSession.setState({ status: NO_FOCUS, readAt: 0, loaded: false });
});

describe("parseSites", () => {
  it("splits on commas, spaces and lines, lowercases and drops duplicates", () => {
    expect(parseSites(" Example.com,  news.org\nexample.COM ,,")).toEqual([
      "example.com",
      "news.org",
    ]);
  });

  it("returns nothing for blank input", () => {
    expect(parseSites(" , \n ")).toEqual([]);
  });
});

describe("remainingAt", () => {
  it("counts down from when the status was read", () => {
    expect(remainingAt(running, 1_000, 1_000 + 90_400)).toBe(1500 - 90);
  });

  it("never goes below zero", () => {
    expect(remainingAt(running, 0, 10_000_000)).toBe(0);
  });
});

describe("minutes", () => {
  it("converts minutes to seconds", () => {
    expect(durationSeconds(25)).toBe(1500);
  });

  it("accepts whole minutes from one to 1440 only", () => {
    expect(validMinutes(1)).toBe(true);
    expect(validMinutes(1440)).toBe(true);
    expect(validMinutes(0)).toBe(false);
    expect(validMinutes(1441)).toBe(false);
    expect(validMinutes(2.5)).toBe(false);
  });
});

describe("addressOf", () => {
  const session = (url: string | null, openedUrl: string): Session =>
    ({ url, openedUrl }) as Session;

  it("prefers the current address and reads a bare domain as https", () => {
    expect(addressOf(session("news.org", "https://example.com/a"))).toBe("https://news.org");
    expect(addressOf(session(null, "https://example.com/a"))).toBe("https://example.com/a");
  });
});

describe("focusSession store", () => {
  it("adopts the status Rust reports, with the time it was read", async () => {
    vi.mocked(invoke).mockResolvedValue(running);
    await focusSession.load();
    expect(invoke).toHaveBeenCalledWith("get_focus_session");
    expect(useFocusSession.getState().status).toEqual(running);
    expect(useFocusSession.getState().loaded).toBe(true);
  });

  it("starts with the request and adopts the running status", async () => {
    const request = { durationSeconds: 1500, allowedSites: ["example.com"], noEarlyExit: true };
    vi.mocked(invoke).mockResolvedValue(running);
    await focusSession.start(request);
    expect(invoke).toHaveBeenCalledWith("start_focus_session", { request });
    expect(useFocusSession.getState().status).toEqual(running);
  });

  it("ends the session and adopts the idle status", async () => {
    useFocusSession.setState({ status: running, loaded: true });
    vi.mocked(invoke).mockResolvedValue(NO_FOCUS);
    await focusSession.end();
    expect(invoke).toHaveBeenCalledWith("end_focus_session");
    expect(useFocusSession.getState().status).toEqual(NO_FOCUS);
  });
});
