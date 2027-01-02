// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn<(command: string) => Promise<unknown>>());
vi.mock("@tauri-apps/api/core", () => ({ invoke: (command: string) => invoke(command) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import { useApp } from "../../app/store";
import { useConfirm } from "../confirm/confirmAction";
import { FocusCover } from "../focusSession/FocusCover";
import { NO_FOCUS, useFocusSession } from "../focusSession/focusSession";
import { createTranslator } from "../../i18n/translate";
import { askHttpConsent } from "./httpConsent";
import { OpeningCover } from "./OpeningCover";
import { canStepBack, newSession, type Session } from "./sessions";
import { perform } from "./WebLayer";

const t = createTranslator("en");
const rect = { x: 0, y: 0, width: 1, height: 1 };
const page = (id: string, patch: Partial<Session> = {}): Session => ({
  ...newSession(id, "typed", `https://${id}.example/`, Date.now()),
  loading: false,
  ...patch,
});
const drawn = (id: string) =>
  page(id, { url: `https://${id}.example/`, painted: true, canGoBack: false });
const sessions = () => useApp.getState().sessions;
const called = () => invoke.mock.calls.map(([command]) => command);

let host: HTMLDivElement;
let root: Root;

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  invoke
    .mockReset()
    .mockImplementation(async (command) => command === "http_request_needs_approval");
  useApp.setState({
    sessions: [],
    activeId: null,
    blankTab: false,
    layout: null,
    action: null,
    error: null,
    sheet: "none",
  });
  useFocusSession.setState({ status: NO_FOCUS, loaded: false, blocked: new Set() });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

const button = (label: string) =>
  [...host.querySelectorAll("button")].find((entry) => entry.textContent === label);

describe("a page that failed to load", () => {
  it("names the address that failed and leads back to the page that works", async () => {
    useApp.setState({ sessions: [drawn("works")], activeId: "works" });
    useApp.getState().setSessionFailure("works", "connectionReset", "https://broken.example/x");
    await act(async () => root.render(createElement(OpeningCover)));

    expect(host.textContent).toContain("broken.example");
    expect(host.textContent).not.toContain("works.example");

    await act(async () => button(t("common.back"))?.click());
    expect(called()).toEqual(["plugin:siteview|dismiss_failure"]);
    expect(sessions()[0].failureReason).toBeNull();
  });

  it("loads again on Retry", async () => {
    useApp.setState({ sessions: [page("down")], activeId: "down" });
    useApp.getState().setSessionFailure("down", "offline", "https://down.example/");
    await act(async () => root.render(createElement(OpeningCover)));

    await act(async () => button(t("common.retry"))?.click());

    expect(called()).toContain("plugin:siteview|reload");
    expect(sessions()[0]).toMatchObject({ loading: true, failureReason: null });
  });
});

describe("Cancel on the HTTP question", () => {
  const request = { session: "new", url: "http://plain.example/" };
  const cancel = async () => {
    await vi.waitFor(() => expect(useConfirm.getState().request).not.toBeNull());
    useConfirm.getState().request?.settle(false);
  };

  it("goes back to the page that was open and closes the new session", async () => {
    useApp.setState({
      sessions: [drawn("before"), page("new", { loading: true, returnTo: "before" })],
      activeId: "new",
    });
    const asked = askHttpConsent(request, t);
    await cancel();
    await asked;

    expect(useApp.getState().activeId).toBe("before");
    expect(sessions().map(({ id }) => id)).toEqual(["before"]);
    expect(called()).toContain("plugin:siteview|close");
    expect(called()).not.toContain("allow_http_request");
  });

  it("says the page was not opened when there is nothing to go back to", async () => {
    useApp.setState({ sessions: [page("new", { loading: true })], activeId: "new" });
    const asked = askHttpConsent(request, t);
    await cancel();
    await asked;

    expect(sessions()[0]).toMatchObject({ unopened: "declined", loading: false });
    expect(canStepBack(sessions()[0])).toBe(false);
  });

  it("leaves a page with a tapped link as it is", async () => {
    useApp.setState({ sessions: [drawn("new")], activeId: "new" });
    const asked = askHttpConsent(request, t);
    await cancel();
    await asked;

    expect(sessions()[0]).toMatchObject({ unopened: null, painted: true });
  });

  it("asks a second question after the first instead of answering the first no", async () => {
    useApp.setState({ sessions: [drawn("one"), drawn("two")], activeId: "one" });
    const first = askHttpConsent({ session: "one", url: "http://one.example/" }, t);
    const second = askHttpConsent({ session: "two", url: "http://two.example/" }, t);
    await vi.waitFor(() => expect(useConfirm.getState().request?.message).toContain("one.example"));
    await cancel();
    await first;
    await vi.waitFor(() => expect(useConfirm.getState().request?.message).toContain("two.example"));
    await cancel();
    await second;
  });
});

describe("an address a focus session refuses", () => {
  const refuse = () =>
    invoke.mockImplementation((command) =>
      command === "open_site" ? Promise.reject("navigation-refused") : Promise.resolve(undefined),
    );

  it("stays as a covered session without an error, and opens once the session is over", async () => {
    refuse();
    useApp.setState({
      sessions: [drawn("allowed"), page("other", { returnTo: "allowed" })],
      activeId: "other",
    });
    useFocusSession.setState({ status: { ...NO_FOCUS, active: true }, loaded: true });
    const forget = vi.fn();
    await perform(
      {
        nonce: 1,
        type: "open",
        id: "other",
        url: "https://other.example/",
        previousId: "allowed",
        previousLayout: null,
      },
      rect,
      forget,
    );
    await act(async () => root.render(createElement(FocusCover)));

    expect(forget).not.toHaveBeenCalled();
    expect(host.textContent).toContain(t("focus.blocked"));
    expect(button(t("common.back"))).toBeDefined();
    expect(useApp.getState().action).toBeNull();

    await act(async () => useFocusSession.setState({ status: NO_FOCUS }));

    expect(useApp.getState().action).toMatchObject({
      type: "open",
      id: "other",
      url: "https://other.example/",
    });
    expect(host.textContent).toBe("");
  });
});
