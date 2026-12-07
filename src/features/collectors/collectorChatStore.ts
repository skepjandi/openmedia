import { create } from "zustand";
import { collectors } from "./ipc";
import type { AuthorRequest, AuthorStep, CollectorTab, Proposal } from "./types";

export interface CollectorMessage {
  role: "user" | "assistant";
  text: string;
}

/** The exact first message, shown before it is sent when the user asked for previews. */
export interface CollectorPreview {
  request: AuthorRequest;
  payload: string;
  tokenEstimate: number;
}

interface CollectorChat {
  /** Whether the bar shows this conversation instead of the page chat. */
  active: boolean;
  chatId: string;
  /** The collector this conversation changes; `null` when it makes a new one. */
  editId: string | null;
  /** A page address the user typed in "Add context"; the page on screen is used when empty. */
  address: string | null;
  attached: string[];
  tabs: CollectorTab[];
  messages: CollectorMessage[];
  steps: AuthorStep[];
  proposal: Proposal | null;
  preview: CollectorPreview | null;
  error: string;
  working: boolean;
}

interface CollectorChatStore extends CollectorChat {
  /** Opens the conversation; a different collector to change starts a new one. */
  begin: (editId?: string) => void;
  /** Back to the page chat; the conversation is kept. */
  leave: () => void;
  /** Forgets the conversation, discarding an unaccepted proposal. */
  restart: () => Promise<void>;
  loadTabs: () => Promise<void>;
  setAddress: (address: string) => void;
  attach: (tabId: string) => Promise<void>;
  setError: (message: string) => void;
  send: (message: string, options: { pageUrl: string | null; preview: boolean }) => Promise<void>;
  confirmPreview: () => Promise<void>;
  cancelPreview: () => void;
  /** Saves the proposal as a collector and ends the conversation. */
  accept: () => Promise<{ id: string; name: string } | null>;
  discard: () => Promise<void>;
}

const blank = (editId: string | null): CollectorChat => ({
  active: true,
  chatId: crypto.randomUUID(),
  editId,
  address: null,
  attached: [],
  tabs: [],
  messages: [],
  steps: [],
  proposal: null,
  preview: null,
  error: "",
  working: false,
});

const requestFor = (
  chat: CollectorChat,
  message: string,
  pageUrl: string | null,
): AuthorRequest => ({
  chatId: chat.chatId,
  message,
  editId: chat.editId,
  tabIds: chat.attached,
  url: chat.address ?? pageUrl,
});

export const useCollectorChat = create<CollectorChatStore>()((set, get) => {
  async function run(request: AuthorRequest) {
    set((chat) => ({
      messages: [...chat.messages, { role: "user", text: request.message }],
      steps: [],
      preview: null,
      proposal: null,
      error: "",
      working: true,
    }));
    const stop = collectors.onAuthorStepFor(request.chatId, (step) =>
      set((chat) => ({ steps: [...chat.steps.filter((entry) => entry.id !== step.id), step] })),
    );
    try {
      const reply = await collectors.authorSend(request);
      set((chat) => ({
        messages: [...chat.messages, { role: "assistant", text: reply.text }],
        proposal: reply.proposal,
      }));
    } finally {
      set({ working: false });
      void stop.then((unlisten) => unlisten());
    }
  }

  return {
    ...blank(null),
    active: false,

    begin: (editId) => {
      const wanted = editId ?? null;
      if (get().editId !== wanted) void get().restart();
      set({ active: true, editId: wanted });
    },

    leave: () => set({ active: false }),

    restart: async () => {
      const { chatId, proposal } = get();
      set({ ...blank(null), active: get().active });
      await Promise.allSettled([
        proposal ? collectors.authorDiscard(proposal.id) : Promise.resolve(null),
        collectors.authorReset(chatId),
        collectors.tabsEnd(chatId),
      ]);
    },

    loadTabs: async () => set({ tabs: await collectors.tabsList() }),

    setAddress: (address) => set({ address: address.trim() === "" ? null : address }),

    attach: async (tabId) => {
      const { chatId, attached } = get();
      if (attached.includes(tabId)) return;
      const next = [...attached, tabId];
      await collectors.tabsAttach(chatId, next);
      set({ attached: next });
    },

    setError: (message) => set({ error: message }),

    send: async (message, { pageUrl, preview }) => {
      const text = message.trim();
      if (text === "" || get().working) return;
      set({ error: "", proposal: null, preview: null });
      const request = requestFor(get(), text, pageUrl);
      if (preview) {
        const shown = await collectors.authorPreview(request);
        set({ preview: { request, ...shown } });
        return;
      }
      await run(request);
    },

    confirmPreview: async () => {
      const { preview } = get();
      if (preview) await run(preview.request);
    },

    cancelPreview: () => set({ preview: null }),

    accept: async () => {
      const { proposal, chatId } = get();
      if (!proposal) return null;
      const { id } = await collectors.authorAccept(proposal.id);
      set({ ...blank(null), active: false });
      void Promise.allSettled([collectors.authorReset(chatId), collectors.tabsEnd(chatId)]);
      return { id, name: proposal.collector.name };
    },

    discard: async () => {
      const { proposal } = get();
      if (!proposal) return;
      await collectors.authorDiscard(proposal.id);
      set({ proposal: null });
    },
  };
});
