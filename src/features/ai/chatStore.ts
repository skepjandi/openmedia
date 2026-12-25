import { create } from "zustand";
import type { AssistantState } from "./flow";
import { collectors } from "../collectors/ipc";
import type { CollectorTab } from "../collectors/types";
import { chats as chatIpc, type ChatSession } from "./ipc";
import { MAX_ATTACHED_TABS, newSession, resolveFocus, turnOf, withTurn } from "./chat";

interface ChatStore {
  /** Saved chats, plus the blank one a request is about to fill. */
  chats: ChatSession[];
  loaded: boolean;
  /** The chat the next request continues; `null` is a new chat that does not exist yet. */
  activeId: string | null;
  /** The chat the request in flight belongs to, whichever chat the user looks at meanwhile. */
  askingId: string | null;
  /** The site the user started a blank chat for; reopening the bar there keeps it blank. */
  blankDomain: string | null;
  /** Counts the chats the user picked to continue, so the bar can leave a mode that hides them. */
  resumed: number;
  /** The open tabs of the active profile, as of the last `loadTabs`. */
  tabs: CollectorTab[];
  /** The tabs each chat reads besides the page on screen (session ids, by chat id). */
  attached: Record<string, string[]>;
  load: () => Promise<void>;
  /** Picks the chat to continue for the site on screen. */
  focus: (domain: string | null) => void;
  /** The next request starts a new chat for the site. */
  startNew: (domain: string | null) => void;
  resume: (id: string) => void;
  /** Makes sure the chat the next request goes into exists. */
  begin: (domain: string) => void;
  /** Saves the request in flight, once it has something worth keeping. Rejects when it cannot. */
  keep: (state: AssistantState) => Promise<void>;
  loadTabs: () => Promise<void>;
  /** Lets the chat of the site on screen read another open tab; read-only, for this chat only. */
  attach: (domain: string, tabId: string) => Promise<void>;
  detach: (tabId: string) => Promise<void>;
  remove: (id: string) => Promise<void>;
  clear: () => Promise<void>;
  /** Drops what the shell holds, so incognito and normal chats never mix. */
  forget: () => void;
}

type OpenChat = Pick<ChatStore, "chats" | "activeId" | "blankDomain">;

/** `current` with a chat of the site `domain` open: the one that is, or a new one. */
function withChatFor({ chats, activeId, blankDomain }: OpenChat, domain: string): OpenChat {
  if (chats.find((chat) => chat.id === activeId)?.domain === domain)
    return { chats, activeId, blankDomain };
  const created = newSession(crypto.randomUUID(), domain, Date.now());
  return {
    // A chat that never got a turn is not worth keeping.
    chats: [created, ...chats.filter((chat) => chat.id !== activeId || chat.turns.length > 0)],
    activeId: created.id,
    blankDomain: null,
  };
}

export const useChat = create<ChatStore>()((set, get) => ({
  chats: [],
  loaded: false,
  activeId: null,
  askingId: null,
  blankDomain: null,
  resumed: 0,
  tabs: [],
  attached: {},

  load: async () => {
    try {
      const saved = await chatIpc.list();
      set((current) => ({
        chats: [
          ...saved,
          ...current.chats.filter(
            (chat) =>
              (chat.id === current.activeId || chat.id === current.askingId) &&
              !saved.some((s) => s.id === chat.id),
          ),
        ],
        loaded: true,
      }));
    } catch {
      set({ loaded: true });
    }
  },

  focus: (domain) => set((current) => resolveFocus(current.chats, domain, current)),

  startNew: (domain) => set({ activeId: null, blankDomain: domain }),

  resume: (id) =>
    set((current) => ({ activeId: id, blankDomain: null, resumed: current.resumed + 1 })),

  begin: (domain) =>
    set((current) => {
      const next = withChatFor(current, domain);
      return { ...next, askingId: next.activeId };
    }),

  keep: async (state) => {
    const { chats, activeId, askingId } = get();
    const chat = chats.find((c) => c.id === (askingId ?? activeId));
    const now = Date.now();
    const turn = turnOf(state, now);
    if (!chat || !turn) return;
    const updated = withTurn(chat, turn, now);
    set({ chats: chats.map((c) => (c.id === updated.id ? updated : c)) });
    await chatIpc.save(updated);
  },

  loadTabs: async () => set({ tabs: await collectors.tabsList() }),

  attach: async (domain, tabId) => {
    set((current) => withChatFor(current, domain));
    const chatId = get().activeId;
    if (chatId === null) return;
    const live = await collectors.tabsList();
    const kept = stillOpen(get().attached[chatId], live);
    if (kept.includes(tabId) || kept.length >= MAX_ATTACHED_TABS) {
      set({ tabs: live });
      return;
    }
    const next = [...kept, tabId];
    await collectors.tabsAttach(chatId, next);
    set((current) => ({ tabs: live, attached: { ...current.attached, [chatId]: next } }));
  },

  detach: async (tabId) => {
    const chatId = get().activeId;
    if (chatId === null) return;
    const live = await collectors.tabsList();
    const next = stillOpen(get().attached[chatId], live).filter((id) => id !== tabId);
    await collectors.tabsAttach(chatId, next);
    set((current) => ({ tabs: live, attached: { ...current.attached, [chatId]: next } }));
  },

  remove: async (id) => {
    // Rust deletes first: if it fails, the chat stays in the list and the user can try again.
    await chatIpc.remove(id);
    void collectors.tabsEnd(id).catch(() => {});
    const removed = get().chats.find((chat) => chat.id === id);
    set((current) => ({
      attached: withoutKey(current.attached, id),
      chats: current.chats.filter((chat) => chat.id !== id),
      ...(current.activeId === id ? { activeId: null, blankDomain: removed?.domain ?? null } : {}),
    }));
  },

  clear: async () => {
    await chatIpc.clear();
    for (const id of Object.keys(get().attached)) void collectors.tabsEnd(id).catch(() => {});
    set({ chats: [], attached: {}, activeId: null, blankDomain: null });
  },

  forget: () => set({ chats: [], attached: {}, loaded: false, activeId: null, blankDomain: null }),
}));

const stillOpen = (attached: string[] | undefined, live: readonly CollectorTab[]): string[] =>
  (attached ?? []).filter((id) => live.some((tab) => tab.id === id));

const withoutKey = (record: Record<string, string[]>, key: string): Record<string, string[]> =>
  Object.fromEntries(Object.entries(record).filter(([id]) => id !== key));

/** The chat the next request continues. */
export const selectActiveChat = (store: ChatStore): ChatSession | undefined =>
  store.chats.find((chat) => chat.id === store.activeId);
