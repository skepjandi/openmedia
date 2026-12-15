import { beforeEach, describe, expect, it, vi } from "vitest";

const snapshot = vi.fn<() => Promise<string | null>>();
vi.mock("../../shared/ipc", () => ({ siteView: { snapshotPage: () => snapshot() } }));
vi.mock("../../app/store", () => ({
  useApp: { getState: () => ({ activeId: "a" }), subscribe: () => () => {} },
}));

const load = async () => {
  vi.resetModules();
  return import("./pageBackdrop");
};

describe("page backdrop", () => {
  beforeEach(() => snapshot.mockReset());

  it("drops a picture that arrives after a shield went up", async () => {
    const { usePageBackdrop, setBackdropShielded, claimPageBackdrop } = await load();
    let arrive: (url: string) => void = () => {};
    snapshot.mockReturnValue(new Promise((resolve) => (arrive = resolve)));
    claimPageBackdrop();
    setBackdropShielded(true);
    arrive("data:image/jpeg;base64,AAAA");
    await Promise.resolve();
    await Promise.resolve();
    expect(usePageBackdrop.getState().url).toBeNull();
  });

  it("clears a held picture when a shield goes up and takes none while shielded", async () => {
    const { usePageBackdrop, setBackdropShielded, claimPageBackdrop } = await load();
    snapshot.mockResolvedValue("data:image/jpeg;base64,AAAA");
    const release = claimPageBackdrop();
    await vi.waitFor(() => expect(usePageBackdrop.getState().url).not.toBeNull());
    setBackdropShielded(true);
    expect(usePageBackdrop.getState().url).toBeNull();
    release();
    snapshot.mockClear();
    claimPageBackdrop();
    expect(snapshot).not.toHaveBeenCalled();
  });
});
