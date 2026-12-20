// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { CollectorIcon, CollectorIconById } from "./CollectorIcon";

const { get, changed } = vi.hoisted(() => ({ get: vi.fn(), changed: { run: () => {} } }));

vi.mock("./ipc", () => ({
  collectors: {
    get,
    onChanged: (handler: () => void) => {
      changed.run = handler;
      return Promise.resolve(() => {});
    },
  },
}));
vi.mock("../../shared/ipc", () => ({ library: { refreshIcons: () => Promise.resolve({}) } }));

let host: HTMLDivElement;
let root: Root;

const reads = (homepage: string | null, hosts: string[]) => ({
  item: { homepage, hosts },
});
const shown = () => host.querySelector("img")?.getAttribute("src") ?? null;
const letter = () => host.textContent;

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  get.mockReset();
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
});

describe("collector icon", () => {
  it("shows the bundled icon of the site a collector reads", async () => {
    await act(async () =>
      root.render(
        createElement(CollectorIcon, {
          name: "TecRoot price tracker",
          homepage: "https://tecroot.lk/",
          hosts: ["tecroot.lk"],
        }),
      ),
    );
    expect(shown()).toContain("tecroot-lk");
  });

  it("shows the first letter until it knows what the collector reads, then the site icon", async () => {
    get.mockResolvedValue(reads("https://www.nanotek.lk/", ["www.nanotek.lk"]));
    await act(async () =>
      root.render(createElement(CollectorIconById, { id: "a", name: "Nanotek price tracker" })),
    );
    expect(shown()).toContain("nanotek-lk");
  });

  it("falls back to the letter when the collector cannot be read", async () => {
    get.mockRejectedValue(new Error("gone"));
    await act(async () =>
      root.render(createElement(CollectorIconById, { id: "a", name: "Nanotek price tracker" })),
    );
    expect(shown()).toBeNull();
    expect(letter()).toBe("N");
  });

  it("never shows the sites of another collector id or profile after a change", async () => {
    get.mockResolvedValueOnce(reads("https://tecroot.lk/", ["tecroot.lk"]));
    await act(async () =>
      root.render(createElement(CollectorIconById, { id: "local.mine", name: "Mine" })),
    );
    expect(shown()).toContain("tecroot-lk");

    get.mockResolvedValueOnce(reads(null, []));
    await act(async () => changed.run());
    expect(shown()).toBeNull();
    expect(get).toHaveBeenCalledTimes(2);
  });
});
