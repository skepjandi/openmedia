import { describe, expect, it, vi } from "vitest";
import { startPageDownloadAfterConfirmation } from "./pageDownloadConfirmation";

describe("startPageDownloadAfterConfirmation", () => {
  it("does not start the download when the person cancels", async () => {
    const startDownload = vi.fn<() => Promise<unknown>>();

    await startPageDownloadAfterConfirmation(async () => false, startDownload);

    expect(startDownload).not.toHaveBeenCalled();
  });

  it("starts the download only after confirmation", async () => {
    const order: string[] = [];
    const startDownload = vi.fn(async () => {
      order.push("download");
    });

    await startPageDownloadAfterConfirmation(async () => {
      order.push("confirm");
      return true;
    }, startDownload);

    expect(order).toEqual(["confirm", "download"]);
  });
});
