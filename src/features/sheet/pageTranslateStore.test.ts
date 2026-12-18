import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { pageTranslate, type PageTranslateProgress } from "../../shared/ipc";
import { usePageTranslate } from "./pageTranslateStore";

vi.mock("../../shared/ipc", () => ({
  pageTranslate: { send: vi.fn(), update: vi.fn(), stop: vi.fn() },
}));

const send = vi.mocked(pageTranslate.send);
const update = vi.mocked(pageTranslate.update);
const stop = vi.mocked(pageTranslate.stop);

const progress = (applied: number, done: boolean): PageTranslateProgress => ({ applied, done });

beforeEach(() => {
  vi.clearAllMocks();
  usePageTranslate.setState({ active: false, translated: false, applied: 0, error: null });
});

afterEach(() => {
  vi.useRealTimers();
});

describe("page translate store", () => {
  it("polls until the page reports done and totals the applied blocks", async () => {
    vi.useFakeTimers();
    send.mockResolvedValue(progress(2, false));
    update.mockResolvedValueOnce(progress(1, false)).mockResolvedValueOnce(progress(0, true));

    await usePageTranslate.getState().start("preview-id");
    expect(usePageTranslate.getState()).toMatchObject({
      active: true,
      translated: true,
      applied: 2,
    });

    await vi.advanceTimersByTimeAsync(2000);
    expect(usePageTranslate.getState()).toMatchObject({ active: true, applied: 3 });

    await vi.advanceTimersByTimeAsync(2000);
    expect(usePageTranslate.getState()).toMatchObject({ active: false, applied: 3 });
    expect(update).toHaveBeenCalledTimes(2);
  });

  it("reports a failed send and does not poll", async () => {
    vi.useFakeTimers();
    send.mockRejectedValue(new Error("no provider"));

    await usePageTranslate.getState().start("preview-id");
    await vi.advanceTimersByTimeAsync(2000);

    expect(usePageTranslate.getState()).toMatchObject({
      active: false,
      error: "Error: no provider",
    });
    expect(update).not.toHaveBeenCalled();
  });

  it("stops the page session and clears the translated flag on restore", async () => {
    usePageTranslate.setState({ translated: true, active: false });
    stop.mockResolvedValue(undefined);

    await usePageTranslate.getState().restore();

    expect(stop).toHaveBeenCalledOnce();
    expect(usePageTranslate.getState()).toMatchObject({ active: false, translated: false });
  });
});

  it("resets translated state when navigation changes the page URL", () => {
    usePageTranslate.setState({
      active: true,
      translated: true,
      applied: 4,
      error: "stale",
    });

    usePageTranslate.getState().reset();

    expect(usePageTranslate.getState()).toMatchObject({
      active: false,
      translated: false,
      applied: 0,
      error: null,
    });
  });