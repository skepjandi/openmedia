import { beforeEach, expect, it, vi } from "vitest";
import { library, siteView, type Rect } from "../../shared/ipc";
import { perform } from "./WebLayer";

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
