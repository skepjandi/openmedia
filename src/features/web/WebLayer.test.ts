import { beforeEach, expect, it, vi } from "vitest";
import { library, siteView, type Rect } from "../../shared/ipc";
import { useApp } from "../../app/store";
import { newSession } from "./sessions";
import { closeAbandoned, collectActions, keepNewestInFront, perform } from "./WebLayer";

const openSite = vi.spyOn(library, "openSite");
const close = vi.spyOn(siteView, "close");
const rect: Rect = { x: 0, y: 0, width: 1, height: 1 };

beforeEach(() => {
  openSite.mockReset();
  close.mockReset().mockResolvedValue(undefined);
});

it("stops a preload batch and closes its in-flight page when its profile becomes stale", async () => {
  let finishOpen!: () => void;
  const promise = new Promise<void>((resolve) => {
    finishOpen = resolve;
  });
  openSite.mockImplementationOnce(() => promise);
  let current = true;
  const forget = vi.fn();
  const opening = perform(
    {
      nonce: 1,
      type: "preload",
      opens: [
        { id: "warm-1", url: "https://one.example/" },
        { id: "warm-2", url: "https://two.example/" },
      ],
    },
    rect,
    forget,
    () => current,
  );

  expect(openSite).toHaveBeenCalledTimes(1);
  current = false;
  finishOpen();
  await opening;

  expect(close).toHaveBeenCalledWith("warm-1");
  expect(openSite).toHaveBeenCalledTimes(1);
  expect(forget.mock.calls).toEqual([["warm-1"], ["warm-2"]]);
});

const activate = vi.spyOn(siteView, "activate");

it("closes a page whose tab was closed while it was opening, and brings the front back", async () => {
  activate.mockReset().mockResolvedValue(undefined);
  useApp.setState({
    sessions: [newSession("front", "typed", "https://a.example/", 1)],
    activeId: "front",
  });
  await closeAbandoned({
    nonce: 1,
    type: "open",
    id: "gone",
    url: "https://gone.example/",
    previousId: "front",
    previousLayout: null,
  });
  expect(close.mock.calls).toEqual([["gone"]]);
  expect(activate.mock.calls).toEqual([["front"]]);
});

it("leaves a page alone while its tab is open", async () => {
  activate.mockReset().mockResolvedValue(undefined);
  useApp.setState({ sessions: [newSession("a", "typed", "https://a.example/", 1)], activeId: "a" });
  await closeAbandoned({
    nonce: 1,
    type: "open",
    id: "a",
    url: "https://a.example/",
    previousId: null,
    previousLayout: null,
  });
  expect(close).not.toHaveBeenCalled();
  expect(activate).not.toHaveBeenCalled();
});

it("shows the shell's front page when a later page of a folder does not open", async () => {
  activate.mockReset().mockResolvedValue(undefined);
  useApp.setState({
    sessions: [newSession("a", "favorite", "https://a.example/", 1)],
    activeId: "a",
  });
  openSite.mockResolvedValueOnce(undefined).mockRejectedValueOnce(new Error("refused"));
  const opening = perform(
    {
      nonce: 1,
      type: "openAll",
      opens: [
        { id: "a", url: "https://a.example/" },
        { id: "b", url: "https://b.example/" },
      ],
      focus: "a",
      previousId: "before",
    },
    rect,
    vi.fn(),
  );
  await expect(opening).rejects.toThrow("refused");
  expect(activate.mock.calls).toEqual([["a"]]);
});

it("keeps the page asked for last in front when an earlier one finishes after it", async () => {
  activate.mockReset().mockResolvedValue(undefined);
  const start = { nonce: 1, type: "activate", id: "start" } as const;
  const link = { nonce: 2, type: "activate", id: "link" } as const;
  useApp.setState({ activeId: "link", action: link });
  await keepNewestInFront(link);
  expect(activate).not.toHaveBeenCalled();
  await keepNewestInFront(start);
  expect(activate.mock.calls).toEqual([["link"]]);
});

it("keeps both of two actions asked for before a render", () => {
  const waiting: Parameters<typeof collectActions>[0] = [];
  useApp.setState({ action: null });
  const stop = collectActions(waiting);
  useApp.setState({ action: { nonce: 10, type: "activate", id: "start" } });
  useApp.setState({ action: { nonce: 11, type: "activate", id: "link" } });
  useApp.setState({ activeId: "link" });
  stop();
  useApp.setState({ action: { nonce: 12, type: "activate", id: "later" } });
  expect(waiting.map((action) => action.nonce)).toEqual([10, 11]);
});
