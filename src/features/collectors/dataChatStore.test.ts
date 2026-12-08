import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AuthorStep, DataReply, DataRequest } from "./types";

const mocks = vi.hoisted(() => ({
  dataAsk: vi.fn<(request: DataRequest) => Promise<DataReply>>(),
  dataPreview: vi.fn(),
  dataReset: vi.fn(() => Promise.resolve(null)),
  stopListening: vi.fn(),
  onStep: null as ((step: AuthorStep) => void) | null,
}));

vi.mock("./ipc", () => ({
  collectors: {
    dataAsk: mocks.dataAsk,
    dataPreview: mocks.dataPreview,
    dataReset: mocks.dataReset,
    onDataStepFor: (_chatId: string, handler: (step: AuthorStep) => void) => {
      mocks.onStep = handler;
      return Promise.resolve(mocks.stopListening);
    },
  },
}));

import { selectDataChat, useDataChat } from "./dataChatStore";

const chat = (id = "market.nanotek") => selectDataChat(id)(useDataChat.getState());
const answer = (text: string) => (request: DataRequest) =>
  Promise.resolve({ chatId: request.chatId, text });

beforeEach(() => {
  useDataChat.setState({ chats: {} });
  vi.clearAllMocks();
  mocks.onStep = null;
});

describe("asking about a dashboard's data", () => {
  it("keeps the question, the steps taken and the answer, under one chat id", async () => {
    mocks.dataAsk.mockImplementationOnce(async (request) => {
      mocks.onStep?.({
        id: "s1",
        chatId: request.chatId,
        label: "Looking up items",
        status: "done",
        detail: "3 rows, 400 bytes sent",
      });
      return { chatId: request.chatId, text: "Three items dropped." };
    });
    mocks.dataAsk.mockImplementationOnce(answer("The biggest was the mouse."));

    await useDataChat.getState().ask("market.nanotek", "  What dropped?  ", { preview: false });
    expect(chat().messages).toEqual([
      { role: "user", text: "What dropped?" },
      { role: "assistant", text: "Three items dropped." },
    ]);
    expect(chat().steps.map((step) => step.label)).toEqual(["Looking up items"]);
    expect(chat().working).toBe(false);
    expect(mocks.stopListening).toHaveBeenCalledTimes(1);

    await useDataChat.getState().ask("market.nanotek", "Which one?", { preview: false });
    const [first, second] = mocks.dataAsk.mock.calls.map(([request]) => request);
    expect(first.collectorId).toBe("market.nanotek");
    expect(first.message).toBe("What dropped?");
    expect(second.chatId).toBe(first.chatId);
    expect(chat().messages).toHaveLength(4);
    expect(chat().steps).toEqual([]);
  });

  it("does nothing for a blank question or while an answer is still coming", async () => {
    let finish: (reply: DataReply) => void = () => undefined;
    mocks.dataAsk.mockImplementationOnce(
      () => new Promise<DataReply>((resolve) => (finish = resolve)),
    );
    await useDataChat.getState().ask("market.nanotek", "   ", { preview: false });
    expect(mocks.dataAsk).not.toHaveBeenCalled();

    const pending = useDataChat.getState().ask("market.nanotek", "First", { preview: false });
    expect(chat().working).toBe(true);
    await useDataChat.getState().ask("market.nanotek", "Second", { preview: false });
    expect(mocks.dataAsk).toHaveBeenCalledTimes(1);
    finish({ chatId: "x", text: "Done" });
    await pending;
    expect(chat().working).toBe(false);
  });

  it("stops working and keeps the question when the provider fails", async () => {
    mocks.dataAsk.mockRejectedValueOnce(new Error("offline"));
    await expect(
      useDataChat.getState().ask("market.nanotek", "What dropped?", { preview: false }),
    ).rejects.toThrow("offline");
    expect(chat().working).toBe(false);
    expect(chat().messages).toEqual([{ role: "user", text: "What dropped?" }]);
    expect(mocks.stopListening).toHaveBeenCalled();
    useDataChat.getState().setError("market.nanotek", "Could not reach the provider.");
    expect(chat().error).toBe("Could not reach the provider.");
  });

  it("shows the exact first message and sends nothing until it is confirmed", async () => {
    mocks.dataPreview.mockResolvedValueOnce({ payload: "The question", tokenEstimate: 900 });
    mocks.dataAsk.mockImplementationOnce(answer("Answered."));
    await useDataChat.getState().ask("market.nanotek", "What dropped?", { preview: true });
    expect(mocks.dataAsk).not.toHaveBeenCalled();
    expect(chat().preview).toMatchObject({ payload: "The question", tokenEstimate: 900 });
    expect(chat().messages).toEqual([]);

    await useDataChat.getState().confirmPreview("market.nanotek");
    expect(mocks.dataAsk).toHaveBeenCalledTimes(1);
    expect(chat().preview).toBeNull();
    expect(chat().messages.at(-1)).toEqual({ role: "assistant", text: "Answered." });
  });

  it("drops a preview that was cancelled", async () => {
    mocks.dataPreview.mockResolvedValueOnce({ payload: "The question", tokenEstimate: 900 });
    await useDataChat.getState().ask("market.nanotek", "What dropped?", { preview: true });
    useDataChat.getState().cancelPreview("market.nanotek");
    expect(chat().preview).toBeNull();
    expect(mocks.dataAsk).not.toHaveBeenCalled();
  });

  it("keeps each collector's conversation apart, and a new chat forgets only its own", async () => {
    mocks.dataAsk.mockImplementation(answer("Fine."));
    await useDataChat.getState().ask("a", "How is A?", { preview: false });
    await useDataChat.getState().ask("b", "How is B?", { preview: false });
    expect(chat("a").messages[0].text).toBe("How is A?");
    expect(chat("b").messages[0].text).toBe("How is B?");
    const [forA, forB] = mocks.dataAsk.mock.calls.map(([request]) => request.chatId);
    expect(forA).not.toBe(forB);

    await useDataChat.getState().restart("a");
    expect(mocks.dataReset).toHaveBeenCalledWith(forA);
    expect(chat("a").messages).toEqual([]);
    expect(chat("b").messages).toHaveLength(2);
    await useDataChat.getState().ask("a", "Again?", { preview: false });
    expect(mocks.dataAsk.mock.calls.at(-1)?.[0].chatId).not.toBe(forA);
  });
});
