import { describe, expect, it } from "vitest";
import type { PreparedRepair, RepairProposal } from "../ai/ipc";
import type { RuleHealthStatus } from "../../shared/ipc";
import {
  canRepair,
  idleRepair,
  pendingRepairId,
  repairReducer,
  visibleWarnings,
  type RepairEvent,
} from "./ruleRepair";

const prepared: PreparedRepair = {
  id: "job-1",
  providerName: "Provider",
  model: null,
  recipeId: "custom.example",
  recipeName: "Example",
  ruleId: "promo",
  ruleLabel: "Promo",
  payload: "SYSTEM MESSAGE",
  tokenEstimate: 900,
};

const proposal: RepairProposal = {
  id: "job-1",
  recipeId: "custom.example",
  recipeName: "Example",
  ruleId: "promo",
  ruleLabel: "Promo",
  summary: "New class",
  before: ".old",
  after: ".new",
  beforeMatches: 0,
  afterMatches: 2,
  diff: [],
};

const status = (over: Partial<RuleHealthStatus>): RuleHealthStatus => ({
  ruleId: "promo",
  ruleLabel: "Promo",
  scope: "https://example.com/*",
  scopeIndex: 0,
  zeroes: 3,
  stale: true,
  dismissed: false,
  disabled: false,
  ...over,
});

const run = (events: RepairEvent[]) => events.reduce(repairReducer, idleRepair);

describe("stale rule warnings", () => {
  it("shows only stale rules that are not dismissed", () => {
    const shown = visibleWarnings([
      status({ ruleId: "a" }),
      status({ ruleId: "b", stale: false, zeroes: 2 }),
      status({ ruleId: "c", dismissed: true }),
    ]);
    expect(shown.map((s) => s.ruleId)).toEqual(["a"]);
  });

  it("keeps a dismissed warning visible while its rule is turned off, so it can be turned back on", () => {
    expect(visibleWarnings([status({ dismissed: true, disabled: true })])).toHaveLength(1);
  });

  it("offers repair only for recipes the person made", () => {
    expect(canRepair("custom.example")).toBe(true);
    expect(canRepair("market.official.youtube")).toBe(false);
  });
});

describe("repair flow", () => {
  it("reads nothing, sends nothing and saves nothing until each step is chosen", () => {
    expect(run([{ type: "send" }]).step).toBe("idle");
    expect(run([{ type: "ask" }, { type: "send" }]).step).toBe("preparing");
    expect(run([{ type: "ask" }, { type: "prepared", prepared }]).step).toBe("preview");
    expect(run([{ type: "ask" }, { type: "prepared", prepared }, { type: "accept" }]).step).toBe(
      "preview",
    );
    const sending = run([{ type: "ask" }, { type: "prepared", prepared }, { type: "send" }]);
    expect(sending.step).toBe("sending");
    expect(repairReducer(sending, { type: "accept" }).step).toBe("sending");
  });

  it("goes through the proposal to saved only on accept", () => {
    const events: RepairEvent[] = [
      { type: "ask" },
      { type: "prepared", prepared },
      { type: "send" },
      { type: "proposed", proposal },
    ];
    const reviewing = run(events);
    expect(reviewing).toEqual({ step: "proposal", proposal });
    expect(run([...events, { type: "accept" }]).step).toBe("saving");
    expect(run([...events, { type: "accept" }, { type: "saved" }]).step).toBe("idle");
  });

  it("leaving at any step goes back to idle and a failure can be retried", () => {
    expect(run([{ type: "ask" }, { type: "leave" }]).step).toBe("idle");
    const failed = run([{ type: "ask" }, { type: "failed", message: "no" }]);
    expect(failed).toEqual({ step: "failed", message: "no" });
    expect(repairReducer(failed, { type: "ask" }).step).toBe("preparing");
  });

  it("names the job that must be rejected so the page preview is removed", () => {
    expect(pendingRepairId(idleRepair)).toBeNull();
    expect(pendingRepairId({ step: "preview", prepared })).toBe("job-1");
    expect(pendingRepairId({ step: "proposal", proposal })).toBe("job-1");
    expect(pendingRepairId({ step: "failed", message: "x" })).toBeNull();
  });
});
