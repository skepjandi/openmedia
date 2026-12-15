import type { PreparedRepair, RepairProposal } from "../ai/ipc";
import type { RuleHealthStatus } from "../../shared/ipc";

/** The stale warnings worth showing: not dismissed, or on a rule the person turned off. */
export function visibleWarnings(health: RuleHealthStatus[]): RuleHealthStatus[] {
  return health.filter((status) => status.stale && (!status.dismissed || status.disabled));
}

/** Only a recipe the person made can take a repair; an installed one is never edited. */
export const canRepair = (recipeId: string) => recipeId.startsWith("custom.");

/**
 * Where a repair is. Nothing is read from the page before `prepare`, nothing is sent before
 * `send`, and nothing is saved before `accept`; leaving at any step leaves the recipe as it was.
 */
export type RepairState =
  | { step: "idle" }
  | { step: "preparing" }
  | { step: "preview"; prepared: PreparedRepair }
  | { step: "sending"; prepared: PreparedRepair }
  | { step: "proposal"; proposal: RepairProposal }
  | { step: "saving"; proposal: RepairProposal }
  | { step: "failed"; message: string };

export type RepairEvent =
  | { type: "ask" }
  | { type: "prepared"; prepared: PreparedRepair }
  | { type: "send" }
  | { type: "proposed"; proposal: RepairProposal }
  | { type: "accept" }
  | { type: "saved" }
  | { type: "leave" }
  | { type: "failed"; message: string };

export const idleRepair: RepairState = { step: "idle" };

export function repairReducer(state: RepairState, event: RepairEvent): RepairState {
  switch (event.type) {
    case "ask":
      return state.step === "idle" || state.step === "failed" ? { step: "preparing" } : state;
    case "prepared":
      return state.step === "preparing" ? { step: "preview", prepared: event.prepared } : state;
    case "send":
      return state.step === "preview" ? { step: "sending", prepared: state.prepared } : state;
    case "proposed":
      return state.step === "sending" ? { step: "proposal", proposal: event.proposal } : state;
    case "accept":
      return state.step === "proposal" ? { step: "saving", proposal: state.proposal } : state;
    case "saved":
      return state.step === "saving" ? idleRepair : state;
    case "failed":
      return { step: "failed", message: event.message };
    case "leave":
      return idleRepair;
  }
}

/** The request or proposal the person has to reject to leave, so the page preview is removed. */
export function pendingRepairId(state: RepairState): string | null {
  switch (state.step) {
    case "preview":
    case "sending":
      return state.prepared.id;
    case "proposal":
    case "saving":
      return state.proposal.id;
    default:
      return null;
  }
}
