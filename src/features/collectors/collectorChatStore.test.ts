import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("./ipc", () => ({
  collectors: {
    authorSend: vi.fn(),
    authorPreview: vi.fn(),
    authorAccept: vi.fn(),
    authorDiscard: vi.fn(),
    authorReset: vi.fn(),
    tabsEnd: vi.fn(),
    tabsList: vi.fn(),
    tabsAttach: vi.fn(),
    onAuthorStepFor: vi.fn(),
  },
}));

import { collectors } from "./ipc";
import { useCollectorChat } from "./collectorChatStore";
import type { AuthorReply, Proposal } from "./types";

const ipc = vi.mocked(collectors);
const proposal = { id: "p1", collector: { name: "Prices" } } as unknown as Proposal;
const reply = (overrides: Partial<AuthorReply> = {}): AuthorReply => ({
  chatId: "c",
  text: "Here it is.",
  proposal: null,
  ...overrides,
});

beforeEach(() => {
  vi.resetAllMocks();
  ipc.onAuthorStepFor.mockResolvedValue(() => {});
  ipc.authorDiscard.mockResolvedValue(null);
  ipc.authorReset.mockResolvedValue(null);
  ipc.tabsEnd.mockResolvedValue(null);
  useCollectorChat.setState(useCollectorChat.getInitialState(), true);
});

describe("collector conversation", () => {
  it("sends the user's words with the page on screen and keeps the proposal", async () => {
    ipc.authorSend.mockResolvedValue(reply({ proposal }));
    useCollectorChat.getState().begin();
    await useCollectorChat
      .getState()
      .send("track prices", { pageUrl: "https://shop.example/", preview: false });
    expect(ipc.authorSend).toHaveBeenCalledWith(
      expect.objectContaining({
        message: "track prices",
        url: "https://shop.example/",
        editId: null,
      }),
    );
    expect(useCollectorChat.getState()).toMatchObject({
      working: false,
      proposal,
      messages: [
        { role: "user", text: "track prices" },
        { role: "assistant", text: "Here it is." },
      ],
    });
  });

  it("holds the exact request for a preview, then sends that request when confirmed", async () => {
    ipc.authorPreview.mockResolvedValue({ payload: "the first message", tokenEstimate: 12 });
    ipc.authorSend.mockResolvedValue(reply());
    useCollectorChat.getState().begin();
    await useCollectorChat
      .getState()
      .send("track prices", { pageUrl: "https://shop.example/", preview: true });
    expect(ipc.authorSend).not.toHaveBeenCalled();
    expect(useCollectorChat.getState().preview?.payload).toBe("the first message");
    await useCollectorChat.getState().confirmPreview();
    expect(ipc.authorSend).toHaveBeenCalledWith(
      expect.objectContaining({ message: "track prices", url: "https://shop.example/" }),
    );
    expect(useCollectorChat.getState().preview).toBeNull();
  });

  it("keeps the conversation when the user goes back to the page chat and returns", async () => {
    ipc.authorSend.mockResolvedValue(reply({ proposal }));
    useCollectorChat.getState().begin("local.mine");
    await useCollectorChat.getState().send("only drops", { pageUrl: null, preview: false });
    useCollectorChat.getState().leave();
    useCollectorChat.getState().begin("local.mine");
    expect(useCollectorChat.getState()).toMatchObject({ active: true, proposal });
  });

  it("starts over, discarding the old proposal, when another collector is to be changed", async () => {
    ipc.authorSend.mockResolvedValue(reply({ proposal }));
    useCollectorChat.getState().begin("local.mine");
    await useCollectorChat.getState().send("only drops", { pageUrl: null, preview: false });
    const { chatId } = useCollectorChat.getState();
    useCollectorChat.getState().begin("local.other");
    expect(useCollectorChat.getState()).toMatchObject({
      editId: "local.other",
      proposal: null,
      messages: [],
    });
    expect(useCollectorChat.getState().chatId).not.toBe(chatId);
    await vi.waitFor(() => expect(ipc.authorDiscard).toHaveBeenCalledWith("p1"));
  });

  it("ends the conversation once the proposal is accepted", async () => {
    ipc.authorSend.mockResolvedValue(reply({ proposal }));
    ipc.authorAccept.mockResolvedValue({ id: "local.prices" });
    useCollectorChat.getState().begin();
    await useCollectorChat.getState().send("track prices", { pageUrl: null, preview: false });
    await expect(useCollectorChat.getState().accept()).resolves.toEqual({
      id: "local.prices",
      name: "Prices",
    });
    expect(useCollectorChat.getState()).toMatchObject({
      active: false,
      proposal: null,
      messages: [],
    });
  });

  it("does not send while a request is running, and surfaces a failed one", async () => {
    let finish: (value: AuthorReply) => void = () => {};
    ipc.authorSend.mockReturnValue(new Promise<AuthorReply>((resolve) => (finish = resolve)));
    useCollectorChat.getState().begin();
    const first = useCollectorChat
      .getState()
      .send("track prices", { pageUrl: null, preview: false });
    await useCollectorChat.getState().send("again", { pageUrl: null, preview: false });
    expect(ipc.authorSend).toHaveBeenCalledTimes(1);
    finish(reply());
    await first;
    ipc.authorSend.mockRejectedValue(new Error("offline"));
    await expect(
      useCollectorChat.getState().send("retry", { pageUrl: null, preview: false }),
    ).rejects.toThrow("offline");
    expect(useCollectorChat.getState().working).toBe(false);
  });
});
