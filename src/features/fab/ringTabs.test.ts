import { describe, expect, it } from "vitest";
import { applyState, newSession } from "../web/sessions";
import { ringTabs } from "./ringTabs";

const open = (id: string, url: string, current?: string) => {
  const session = newSession(id, "typed", url, 1);
  return current
    ? applyState(session, {
        session: id,
        scope: new URL(current).hostname,
        url: current,
        title: null,
        loading: false,
        progress: 1,
        canGoBack: false,
        canGoForward: false,
        playing: false,
        painted: true,
      })
    : session;
};

const none = new Set<string>();
const ids = (sessions: { id: string }[]) => sessions.map((session) => session.id);

describe("ringTabs", () => {
  const plain = open("plain", "https://plain.example/");
  const saved = open("saved", "https://saved.example/a");

  it("lists every open page when nothing is bookmarked", () => {
    expect(ids(ringTabs([plain, saved], none, none, none))).toEqual(["plain", "saved"]);
  });

  it("keeps a page that is only a bookmark out of the ring", () => {
    const bookmarked = new Set(["https://saved.example/a"]);
    expect(ids(ringTabs([plain, saved], none, none, bookmarked))).toEqual(["plain"]);
  });

  it("judges a page by where it is now, not where it opened", () => {
    const moved = open("moved", "https://start.example/", "https://saved.example/a");
    const bookmarked = new Set(["https://saved.example/a"]);
    expect(ids(ringTabs([moved], none, none, bookmarked))).toEqual([]);
    const away = open("away", "https://saved.example/a", "https://elsewhere.example/");
    expect(ids(ringTabs([away], none, none, bookmarked))).toEqual(["away"]);
  });

  it("keeps a page a favorite owns, even when it is bookmarked", () => {
    const bookmarked = new Set(["https://saved.example/a"]);
    expect(ids(ringTabs([saved], none, new Set(["saved"]), bookmarked))).toEqual(["saved"]);
  });

  it("leaves out pages a quick-access favorite already shows", () => {
    expect(ids(ringTabs([plain, saved], new Set(["plain"]), none, none))).toEqual(["saved"]);
  });
});
