// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("../../i18n/useT", () => ({
  useT: () => (key: string, values?: Record<string, unknown>) =>
    values ? `${key} ${Object.values(values).join(" ")}` : key,
}));

import { useApp } from "../../app/store";
import { POLL_INTERVAL_MS } from "../library/shareFlow";
import { FeedbackPanel } from "./FeedbackPanel";
import { useFeedback } from "./feedbackStore";
import type { Mine, Totals } from "./ipc";

const ID = "market.official.youtube";
const totals = (change: Partial<Totals> = {}): Totals => ({
  kind: "recipe",
  id: ID,
  downloads: 1234,
  likes: 9,
  dislikes: 1,
  reviews: 2,
  ...change,
});
const mine: Mine = { login: "ada", votes: [], reviews: [] };

/** What each command answers; a function may throw. */
let answers: Record<string, unknown>;
let host: HTMLDivElement;
let root: Root;

const buttonNamed = (text: string) =>
  Array.from(host.querySelectorAll("button")).find((button) => button.textContent?.includes(text));
const click = (text: string) =>
  act(async () => {
    const button = buttonNamed(text);
    if (!button) throw new Error(`no button ${text}`);
    button.click();
  });
const calls = (command: string) =>
  invoke.mock.calls.filter(([name]) => name === command).map(([, args]) => args as unknown);

async function show() {
  await act(async () => useFeedback.getState().load());
  await act(async () => root.render(createElement(FeedbackPanel, { kind: "recipe", id: ID })));
}

async function type(text: string) {
  const area = host.querySelector("textarea");
  if (!area) throw new Error("no review field");
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")?.set?.call(area, text);
    area.dispatchEvent(new Event("input", { bubbles: true }));
  });
}

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  answers = {
    share_status_available: true,
    feedback_totals: [totals()],
    feedback_mine: mine,
    share_account: "ada",
  };
  invoke.mockImplementation(async (command: string, args: unknown) => {
    const answer = answers[command];
    return typeof answer === "function" ? (answer as (args: unknown) => unknown)(args) : answer;
  });
  useFeedback.setState({ totals: {}, mine: null });
  useApp.setState((state) => ({ incognito: { ...state.incognito, active: false } }));
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
  vi.useRealTimers();
  vi.clearAllMocks();
});

describe("FeedbackPanel", () => {
  it("shows the counts and asks for reviews only when the reader wants them", async () => {
    answers.feedback_reviews = (args: { before: string | null }) =>
      args.before === null
        ? {
            reviews: [{ id: "r1", login: "bob", text: "Works", createdAt: 1, vote: 1 }],
            next: "1.r1",
          }
        : {
            reviews: [{ id: "r2", login: "ada", text: "Mine", createdAt: 0, vote: null }],
            next: null,
          };
    await show();
    expect(host.textContent).toContain("feedback.downloads 1,234");
    expect(host.textContent).toContain("90% (10)");
    expect(calls("feedback_reviews")).toEqual([]);

    await click("feedback.show");
    await click("feedback.more");
    expect(host.textContent).toContain("@bob");
    expect(host.textContent).toContain("Mine");
    expect(calls("feedback_reviews")).toMatchObject([{ before: null }, { before: "1.r1" }]);
    expect(buttonNamed("feedback.more")).toBeUndefined();
    // Your own review cannot be reported.
    expect(host.textContent?.match(/feedback\.report(?!ed)/g)).toHaveLength(1);
    await click("feedback.report");
    expect(calls("feedback_report")).toEqual([{ reviewId: "r1" }]);
    expect(host.textContent).toContain("feedback.reported");
  });

  it("votes, and a second tap on the same button takes the vote back", async () => {
    answers.feedback_vote = ({ value }: { value: number }) => totals({ likes: 9 + value });
    await show();
    await click("feedback.like");
    expect(buttonNamed("feedback.like")?.getAttribute("aria-pressed")).toBe("true");
    expect(host.textContent).toContain("91% (11)");
    await click("feedback.like");
    expect(buttonNamed("feedback.like")?.getAttribute("aria-pressed")).toBe("false");
    expect(calls("feedback_vote")).toMatchObject([{ value: 1 }, { value: 0 }]);
  });

  it("publishes a review, and keeps the draft when it was refused", async () => {
    await show();
    await click("feedback.write");
    expect(buttonNamed("feedback.publish")?.disabled).toBe(true);
    await type("Hides every Short");
    answers.feedback_save_review = () => Promise.reject("feedback-refused");
    await click("feedback.publish");
    expect(host.querySelector("[role=alert]")?.textContent).toBe("feedback.error.refused");
    expect(host.querySelector("textarea")?.value).toBe("Hides every Short");

    answers.feedback_save_review = totals({ reviews: 3 });
    answers.feedback_mine = {
      ...mine,
      reviews: [{ kind: "recipe", id: ID, text: "Hides every Short", hidden: true }],
    };
    await click("feedback.publish");
    expect(host.querySelector("textarea")).toBeNull();
    expect(host.textContent).toContain("Hides every Short");
    expect(host.textContent).toContain("feedback.hidden");

    answers.feedback_delete_review = totals({ reviews: 2 });
    await click("common.delete");
    expect(buttonNamed("feedback.write")).toBeDefined();
  });

  it("offers the sign-in again when it ran out", async () => {
    await show();
    answers.feedback_vote = () => Promise.reject("feedback-sign-in");
    await click("feedback.dislike");
    expect(buttonNamed("feedback.signIn")).toBeDefined();
    expect(buttonNamed("feedback.dislike")).toBeUndefined();
  });

  it("signs in through the browser, then lets the reader vote", async () => {
    vi.useFakeTimers();
    answers.feedback_mine = null;
    await show();
    expect(buttonNamed("feedback.like")).toBeUndefined();
    answers.feedback_sign_in = { id: "s1" };
    answers.share_status = { state: "waiting", errorCode: null };
    await click("feedback.signIn");
    expect(host.textContent).toContain("share.github.waiting");
    answers.share_status = { state: "done", prUrl: null, login: "ada", errorCode: null };
    answers.feedback_mine = mine;
    await act(async () => vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS));
    expect(buttonNamed("feedback.like")).toBeDefined();
  });

  it("says why a sign-in failed and can be tried again", async () => {
    vi.useFakeTimers();
    answers.feedback_mine = null;
    await show();
    answers.feedback_sign_in = { id: "s1" };
    answers.share_status = { state: "failed", errorCode: "tooNew" };
    await click("feedback.signIn");
    await act(async () => vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS));
    expect(host.querySelector("[role=alert]")?.textContent).toBe("feedback.error.tooNew");
    await click("feedback.signIn");
    expect(calls("feedback_sign_in")).toHaveLength(2);
  });

  it("keeps the account out of Incognito", async () => {
    useApp.setState((state) => ({ incognito: { ...state.incognito, active: true } }));
    await show();
    expect(calls("feedback_mine")).toEqual([]);
    expect(buttonNamed("feedback.like")).toBeUndefined();
    expect(buttonNamed("feedback.signIn")).toBeUndefined();
    expect(host.textContent).toContain("feedback.downloads 1,234");
  });

  it("is not there in a build without the Worker, and survives being offline", async () => {
    answers.feedback_totals = () => Promise.reject("feedback-offline");
    answers.feedback_mine = () => Promise.reject("feedback-offline");
    await show();
    expect(host.textContent).toContain("feedback.none");
    await act(async () => root.unmount());
    root = createRoot(host);
    answers.share_status_available = false;
    await show();
    expect(host.textContent).toBe("");
  });
});
