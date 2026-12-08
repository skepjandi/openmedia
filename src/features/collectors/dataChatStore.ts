import { create } from "zustand";
import { collectors } from "./ipc";
import type { AuthorStep, DataRequest } from "./types";

export interface DataMessage {
  role: "user" | "assistant";
  text: string;
}

/** The exact first message, shown before it is sent when the user asked for previews. */
export interface DataPreview {
  request: DataRequest;
  payload: string;
  tokenEstimate: number;
}

/** One conversation about the data of one collector. */
export interface DataChat {
  chatId: string;
  messages: DataMessage[];
  /** What the assistant looked at while answering; it shows what was read for the provider. */
  steps: AuthorStep[];
  preview: DataPreview | null;
  error: string;
  working: boolean;
  /** The collector read its pages with the signed-in session; `null` until it is known. */
  readsSession: boolean | null;
  /** The user confirmed that such data may be sent to the provider, for this conversation. */
  sessionDataOk: boolean;
}

interface DataChatStore {
  /** Each collector's conversation, by collector id; kept while the app runs. */
  chats: Record<string, DataChat>;
  ask: (collectorId: string, message: string, options: { preview: boolean }) => Promise<void>;
  confirmPreview: (collectorId: string) => Promise<void>;
  cancelPreview: (collectorId: string) => void;
  setError: (collectorId: string, message: string) => void;
  setReadsSession: (collectorId: string, readsSession: boolean) => void;
  allowSessionData: (collectorId: string) => void;
  /** Forgets the conversation; the next question starts a new one. */
  restart: (collectorId: string) => Promise<void>;
}

const blank = (): DataChat => ({
  chatId: crypto.randomUUID(),
  messages: [],
  steps: [],
  preview: null,
  error: "",
  working: false,
  readsSession: null,
  sessionDataOk: false,
});

/** What a collector without a conversation yet shows. Shared, so selecting it never re-renders. */
export const NO_DATA_CHAT: DataChat = { ...blank(), chatId: "" };

export const selectDataChat =
  (collectorId: string) =>
  (store: DataChatStore): DataChat =>
    store.chats[collectorId] ?? NO_DATA_CHAT;

export const useDataChat = create<DataChatStore>()((set, get) => {
  const current = (collectorId: string): DataChat => get().chats[collectorId] ?? blank();
  const update = (collectorId: string, change: Partial<DataChat>) =>
    set((store) => ({
      chats: {
        ...store.chats,
        [collectorId]: { ...(store.chats[collectorId] ?? blank()), ...change },
      },
    }));

  async function run(request: DataRequest) {
    const { collectorId } = request;
    update(collectorId, {
      messages: [...current(collectorId).messages, { role: "user", text: request.message }],
      steps: [],
      preview: null,
      error: "",
      working: true,
    });
    const stop = collectors.onDataStepFor(request.chatId, (step) =>
      update(collectorId, {
        steps: [...current(collectorId).steps.filter((entry) => entry.id !== step.id), step],
      }),
    );
    try {
      const reply = await collectors.dataAsk(request);
      update(collectorId, {
        messages: [...current(collectorId).messages, { role: "assistant", text: reply.text }],
      });
    } finally {
      update(collectorId, { working: false });
      void stop.then((unlisten) => unlisten());
    }
  }

  return {
    chats: {},

    ask: async (collectorId, message, { preview }) => {
      const text = message.trim();
      const chat = current(collectorId);
      if (text === "" || chat.working) return;
      update(collectorId, { chatId: chat.chatId, error: "", preview: null });
      const request = {
        chatId: chat.chatId,
        collectorId,
        message: text,
        sessionDataOk: chat.sessionDataOk,
      };
      if (!preview) {
        await run(request);
        return;
      }
      const shown = await collectors.dataPreview(request);
      update(collectorId, { preview: { request, ...shown } });
    },

    confirmPreview: async (collectorId) => {
      const { preview } = current(collectorId);
      if (preview) await run(preview.request);
    },

    cancelPreview: (collectorId) => update(collectorId, { preview: null }),

    setError: (collectorId, message) => update(collectorId, { error: message }),

    setReadsSession: (collectorId, readsSession) => update(collectorId, { readsSession }),

    allowSessionData: (collectorId) => update(collectorId, { sessionDataOk: true }),

    restart: async (collectorId) => {
      const { chatId } = current(collectorId);
      const { readsSession } = current(collectorId);
      set((store) => ({ chats: { ...store.chats, [collectorId]: { ...blank(), readsSession } } }));
      await collectors.dataReset(chatId);
    },
  };
});
