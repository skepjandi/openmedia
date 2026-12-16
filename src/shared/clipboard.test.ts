import { beforeEach, describe, expect, it, vi } from "vitest";

let clean: (url: string) => Promise<string> = (url) => Promise.resolve(url);
vi.mock("./ipc", () => ({ links: { clean: (url: string) => clean(url) } }));

import { cleanOrKeep } from "./clipboard";

describe("cleanOrKeep", () => {
  beforeEach(() => {
    clean = (url) => Promise.resolve(url);
  });

  it("returns the cleaned address", async () => {
    clean = () => Promise.resolve("https://example.com/a");
    await expect(cleanOrKeep("https://example.com/a?utm_source=x")).resolves.toBe(
      "https://example.com/a",
    );
  });

  it("keeps the typed address when the cleaner fails, so it is still reachable", async () => {
    clean = () => Promise.reject(new Error("ipc down"));
    await expect(cleanOrKeep("https://example.com/a?utm_source=x")).resolves.toBe(
      "https://example.com/a?utm_source=x",
    );
  });
});
