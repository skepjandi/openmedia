import { Channel, invoke } from "@tauri-apps/api/core";
import type { OptionGroup } from "../../shared/ipc";

/** What `ai_prepare` returns: the exact text that `ai_send` will send, for the user to read. */
export interface PreparedRequest {
  id: string;
  providerName: string;
  model: string | null;
  /** The site the request is about (a registrable domain): the chat belongs to it. */
  domain: string;
  /** The recipe that already covers the page, when one does. */
  recipeId: string | null;
  recipeName: string | null;
  /** System prompt plus user message, exactly as sent. */
  payload: string;
  tokenEstimate: number;
}

/** One thing a script can do that the script policy refuses. */
export interface Power {
  /** The policy finding code, for example `network` or `storage`. */
  code: string;
  message: string;
  line: number;
}

export interface ProposalRule {
  label: string;
  kind: "style" | "script" | "dark" | "scrollStop";
  /** Empty for a script rule; the elements a dark rule flips, comma separated. */
  selector: string;
  /** Elements a style rule hides on the page right now; 0 for a script or dark rule. */
  matches: number;
  /** A script rule's code, exactly as it is saved. It does not run before the user accepts. */
  code: string | null;
  /** What the script does beyond the script policy; empty means it could be shared. */
  powers: Power[];
}

export interface Proposal {
  id: string;
  kind: "existingOption" | "newOption";
  summary: string;
  recipeId: string;
  recipeName: string;
  option: { id: string | null; label: string; description: string; group: OptionGroup };
  rules: ProposalRule[];
  /** Style rules that matched nothing. */
  unmatched: number;
  /** Accepting saves a script that runs on the site's pages. */
  runsCode: boolean;
  /** Every script is within the script policy, so the recipe could be shared. */
  publishable: boolean;
}

export interface HubProposalTab {
  label: string;
  url: string;
  host: string;
  sourceRecipeId: string;
  sourceRecipeName: string;
}

export interface HubProposal {
  id: string;
  name: string;
  recipeId: string;
  summary: string;
  tabs: HubProposalTab[];
}

export interface SavedHub {
  recipeId: string;
  name: string;
}

export type StepKind =
  "readPage" | "askModel" | "checkAnswer" | "previewOnPage" | "countMatches" | "repair";

export type StepStatus = "running" | "done" | "failed";

/**
 * One thing the assistant did for a request. Rust reports these while the model answers; only
 * counts and fixed kinds travel, and the shell writes the sentence for each.
 */
export interface ActivityStep {
  kind: StepKind;
  status: StepStatus;
  /** 0 for the first answer, then 1 and 2 for repairs. */
  round: number;
  /** `countMatches`: rules that found at least one element. */
  matched: number | null;
  /**
   * `countMatches` and `previewOnPage`: the rules in the answer. `repair`: rules that matched
   * nothing, `null` when the answer failed validation. `readPage`: the token estimate.
   */
  total: number | null;
}

/** A page of the site an answer points to; `url` is on the page's own host. */
export interface AnswerLink {
  label: string;
  url: string;
}

/** What the assistant said to a question about the site. Nothing was changed. */
export interface Answer {
  text: string;
  links: AnswerLink[];
}

/** How a sent request ended: a change waiting for the user, or an answer to read. */
export type Reply = { type: "proposal"; proposal: Proposal } | { type: "answer"; answer: Answer };

/** How an earlier request of the chat ended, as the next request's prompt hears of it. */
export interface EarlierTurn {
  request: string;
  outcome: "applied" | "rejected" | "failed" | "answered";
}

export type TurnOutcome =
  | { status: "proposed"; proposal: Proposal }
  | { status: "accepted"; proposal: Proposal }
  | { status: "rejected"; proposal: Proposal }
  | { status: "answered"; answer: Answer }
  | { status: "failed"; kind: string; text: string | null };

export interface ChatTurn {
  id: string;
  request: string;
  /** Milliseconds since the epoch. */
  at: number;
  /** The provider that was asked, by the name the user gave it. */
  provider: string | null;
  steps: ActivityStep[];
  outcome: TurnOutcome;
}

/** A saved chat. It belongs to a site and, once the assistant proposed something, to a recipe. */
export interface ChatSession {
  id: string;
  /** The site's registrable domain. */
  domain: string;
  recipeId: string | null;
  recipeName: string | null;
  title: string;
  createdAt: number;
  updatedAt: number;
  turns: ChatTurn[];
}

export type PageAction =
  | { kind: "click"; selectorRef: string }
  | { kind: "type"; selectorRef: string; text: string }
  | { kind: "scroll"; direction: "up" | "down" };

export interface PageActionTarget {
  selectorRef: string;
  tag: string;
  role: string | null;
  label: string | null;
  id: string | null;
  text: string | null;
  href: string | null;
  inputType: string | null;
  autocomplete: string | null;
  disabled: boolean;
  editable: boolean;
}

export interface PreparedPageAction {
  id: string;
  providerId: string;
  providerName: string;
  model: string | null;
  payload: string;
  step: number;
}

export interface PageActionCard {
  action: PageAction;
  target: PageActionTarget | null;
  step: number;
  remaining: number;
}

/**
 * The assistant's own commands. They live beside the feature that uses them, so the shared IPC
 * module keeps only what the rest of the app needs. The keys never pass through here: Rust reads
 * them from the secure store when it makes the request.
 */
export const assistant = {
  /**
   * Reads the open page and the tabs attached to the chat, redacts them and builds the request.
   * Nothing leaves the device yet.
   */
  prepare: (request: string, earlier: EarlierTurn[], chatId: string | null) =>
    invoke<PreparedRequest>("ai_prepare", { chat: { request, earlier, chatId } }),
  /**
   * Sends a prepared request. A change is previewed on the page; a question is answered in
   * words. `onActivity` hears each step.
   */
  send: (id: string, onActivity: (step: ActivityStep) => void) => {
    const channel = new Channel<ActivityStep>();
    channel.onmessage = onActivity;
    return invoke<Reply>("ai_send", { id, onActivity: channel });
  },
  /** Searches the bundled recipe library and returns a validated, unsaved hub proposal. */
  buildHub: (request: string) => invoke<HubProposal>("ai_hub_build", { request }),
  /** Saves an accepted hub; sharing it remains a separate user action. */
  acceptHub: (id: string) => invoke<SavedHub>("ai_hub_accept", { id }),
  /** Drops the proposal without saving it. */
  rejectHub: async (id: string): Promise<void> => {
    await invoke("ai_hub_reject", { id });
  },
  /** Saves the proposal as a switch and removes the preview. */
  accept: async (id: string): Promise<void> => {
    await invoke("ai_accept", { id });
  },
  /** Removes the preview and drops the proposal. */
  reject: async (id: string): Promise<void> => {
    await invoke("ai_reject", { id });
  },
  /** Turns the "show what will be sent" step on or off. */
  setPreview: async (enabled: boolean): Promise<void> => {
    await invoke("set_ai_preview", { enabled });
  },
  /** Selects the compact semantic snapshot for subsequent AI requests. */
  setCompactSnapshot: async (enabled: boolean): Promise<void> => {
    await invoke("set_ai_compact_snapshot", { enabled });
  },
  /** Captures the active tab and builds a preview; it sends nothing. */
  preparePageAction: (session: string, goal: string) =>
    invoke<PreparedPageAction>("ai_page_action_prepare", { session, goal }),
  /** Sends the reviewed page snapshot for one validated action proposal. */
  sendPageAction: (id: string) => invoke<PageActionCard>("ai_page_action_send", { id }),
  /** Executes only the proposal currently shown, after the reader taps Approve. */
  approvePageAction: (id: string) =>
    invoke<PreparedPageAction | null>("ai_page_action_approve", { id }),
  /** Discards the current proposal and refreshes the preview for the next step. */
  skipPageAction: (id: string) => invoke<PreparedPageAction | null>("ai_page_action_skip", { id }),
  /** Stops and forgets the in-memory run. */
  stopPageAction: async (id: string): Promise<void> => {
    await invoke("ai_page_action_stop", { id });
  },
};

/** What `recipes_repair_prepare` returns: the exact text `recipes_repair_send` will send. */
export interface PreparedRepair {
  id: string;
  providerName: string;
  model: string | null;
  recipeId: string;
  recipeName: string;
  ruleId: string;
  ruleLabel: string;
  payload: string;
  tokenEstimate: number;
}

export interface DiffLine {
  kind: "same" | "removed" | "added";
  text: string;
}

/** A replacement for one rule, previewed on the page and not saved. */
export interface RepairProposal {
  id: string;
  recipeId: string;
  recipeName: string;
  ruleId: string;
  ruleLabel: string;
  summary: string;
  before: string;
  after: string;
  beforeMatches: number;
  afterMatches: number;
  diff: DiffLine[];
}

/** Repairing one stale rule: nothing is read before `prepare`, sent before `send`, saved before `accept`. */
export const ruleRepair = {
  prepare: (recipeId: string, ruleId: string) =>
    invoke<PreparedRepair>("recipes_repair_prepare", { recipeId, ruleId }),
  send: (id: string) => invoke<RepairProposal>("recipes_repair_send", { id }),
  accept: async (id: string): Promise<void> => {
    await invoke("recipes_repair_accept", { id });
  },
  reject: async (id: string): Promise<void> => {
    await invoke("recipes_repair_reject", { id });
  },
};

/** Saved chats. Rust writes nothing in incognito, so a chat there lives only in the shell. */
export const chats = {
  list: () => invoke<ChatSession[]>("chat_list"),
  save: async (session: ChatSession): Promise<void> => {
    await invoke("chat_save", { session });
  },
  remove: async (id: string): Promise<void> => {
    await invoke("chat_delete", { id });
  },
  clear: async (): Promise<void> => {
    await invoke("chat_clear");
  },
};
