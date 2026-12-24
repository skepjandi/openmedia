import { describe, expect, it, vi } from "vitest";
import { downloadSource, startPageDownloadAfterConfirmation } from "./pageDownloadConfirmation";

describe("downloadSource", () => {
  it("names the file and the host it comes from", () => {
    expect(downloadSource("https://cdn.example.com:8443/files/My%20report.pdf?token=1")).toEqual({
      name: "My report.pdf",
      host: "cdn.example.com:8443",
    });
  });

  it("has no name to show for an address without one", () => {
    expect(downloadSource("https://example.com/")).toEqual({ name: "", host: "example.com" });
  });

  it("keeps a name that is not valid percent-encoding as it is written", () => {
    expect(downloadSource("https://example.com/100%.zip").name).toBe("100%.zip");
  });

  it("drops hidden characters that disguise an extension", () => {
    expect(downloadSource("https://example.com/photo-%E2%80%AEgpj.exe%00").name).toBe(
      "photo-gpj.exe",
    );
  });
});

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
