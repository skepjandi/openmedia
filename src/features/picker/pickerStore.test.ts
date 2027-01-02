import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import { useApp } from "../../app/store";
import type { PickReading } from "../../shared/ipc";
import { usePicker } from "./pickerStore";

const selected = (selector: string): Extract<PickReading, { status: "selected" }> => ({
  status: "selected",
  selector,
  tag: "div",
  excerpt: "Sign up",
  matches: 2,
  broad: false,
  canWiden: true,
  canNarrow: false,
  account: null,
});

const account = {
  recipeId: "video.example.org",
  ruleId: "accounts",
  key: "/@ann",
  label: "Ann",
  matches: 3,
};

beforeEach(() => {
  invoke.mockReset();
  invoke.mockResolvedValue(undefined);
  usePicker.getState().end();
  useApp.setState({ error: null, sheet: "none" });
  invoke.mockClear();
});

describe("element picker store", () => {
  it("asks the page for nothing until a pick is started, and starts with a waiting layer", async () => {
    expect(invoke).not.toHaveBeenCalled();
    invoke.mockResolvedValueOnce({ status: "waiting" });
    await usePicker.getState().start();
    expect(invoke).toHaveBeenCalledWith("picker_start");
    expect(usePicker.getState().reading).toEqual({ status: "waiting" });
  });

  it("shows a failure to start and leaves nothing open", async () => {
    invoke.mockRejectedValueOnce("The active tab could not be read.");
    await usePicker.getState().start();
    expect(usePicker.getState().reading).toBeNull();
    expect(useApp.getState().error).toContain("active tab");
  });

  it("keeps the preview only for the choice that was previewed", async () => {
    await usePicker.getState().start();
    usePicker.getState().apply(selected("#a"));
    await usePicker.getState().togglePreview();
    expect(invoke).toHaveBeenLastCalledWith("picker_preview", { enabled: true });
    expect(usePicker.getState().previewing).toBe(true);
    usePicker.getState().apply(selected("#a"));
    expect(usePicker.getState().previewing).toBe(true);
    usePicker.getState().apply(selected("#b"));
    expect(usePicker.getState().previewing).toBe(false);
  });

  it("closes when the layer is gone, as after a navigation", async () => {
    await usePicker.getState().start();
    usePicker.getState().apply(selected("#a"));
    usePicker.getState().apply({ status: "idle" });
    expect(usePicker.getState()).toMatchObject({ reading: null, added: null, previewing: false });
  });

  it("adds the rule the reader saw, then offers to undo it", async () => {
    await usePicker.getState().start();
    usePicker.getState().apply(selected("#newsletter"));
    invoke.mockResolvedValueOnce({
      recipeId: "custom.example.org",
      optionId: "hide-sign-up",
      label: "Hide “Sign up”",
    });
    await usePicker.getState().accept();
    expect(invoke).toHaveBeenCalledWith("picker_accept", { selector: "#newsletter" });
    expect(usePicker.getState().added?.recipeId).toBe("custom.example.org");
    expect(usePicker.getState().reading).toBeNull();
    // A late poll cannot reopen or change a pick that was added.
    usePicker.getState().apply(selected("#other"));
    expect(usePicker.getState().reading).toBeNull();
    await usePicker.getState().undo();
    expect(invoke).toHaveBeenCalledWith("picker_undo", undefined);
    expect(usePicker.getState()).toMatchObject({ reading: null, added: null });
  });

  it("cannot add anything that is not a vetted choice", async () => {
    await usePicker.getState().start();
    usePicker.getState().apply({
      status: "unusable",
      reason: "tooBroad",
      tag: "body",
      excerpt: "",
      canWiden: false,
      canNarrow: true,
      account: null,
    });
    invoke.mockClear();
    await usePicker.getState().accept();
    expect(invoke).not.toHaveBeenCalled();
  });

  it("cancelling takes the layer down and ignores answers still on their way", async () => {
    let finish: (reading: PickReading) => void = () => {};
    await usePicker.getState().start();
    usePicker.getState().apply(selected("#a"));
    invoke.mockImplementationOnce(() => new Promise((resolve) => (finish = resolve)));
    const widening = usePicker.getState().widen();
    usePicker.getState().end();
    expect(invoke).toHaveBeenCalledWith("picker_cancel", undefined);
    finish(selected("#b"));
    await widening;
    expect(usePicker.getState().reading).toBeNull();
  });

  it("shows the refusal when the choice changed before it was added", async () => {
    await usePicker.getState().start();
    usePicker.getState().apply(selected("#a"));
    invoke.mockRejectedValueOnce("invalid recipe: the selection changed");
    await usePicker.getState().accept();
    expect(usePicker.getState().added).toBeNull();
    expect(useApp.getState().error).toBeTruthy();
  });

  it("keeps the choice under the paywall when the rule needs Pro", async () => {
    await usePicker.getState().start();
    usePicker.getState().apply(selected("#a"));
    invoke.mockRejectedValueOnce("pro-required");
    await usePicker.getState().accept();
    expect(useApp.getState().sheet).toBe("paywall");
    expect(useApp.getState().error).toBeNull();
    expect(invoke).not.toHaveBeenCalledWith("picker_cancel", undefined);
    useApp.getState().closeSheet();
    expect(usePicker.getState()).toMatchObject({ reading: selected("#a"), busy: false });
  });

  it("reloads the sites after a rule is added and after it is undone", async () => {
    const reloads = () => invoke.mock.calls.filter(([name]) => name === "get_sites").length;
    await usePicker.getState().start();
    usePicker.getState().apply(selected("#a"));
    invoke.mockResolvedValueOnce({ recipeId: "custom.example.org", optionId: "a", label: "A" });
    await usePicker.getState().accept();
    expect(reloads()).toBe(1);
    await usePicker.getState().undo();
    expect(reloads()).toBe(2);
  });

  it("hides the account the page offered, then says what was hidden", async () => {
    await usePicker.getState().start();
    usePicker.getState().apply({ ...selected("#a"), account });
    await usePicker.getState().blockAccount();
    expect(invoke).toHaveBeenLastCalledWith("picker_block_account", {
      recipeId: "video.example.org",
      ruleId: "accounts",
      key: "/@ann",
    });
    expect(usePicker.getState()).toMatchObject({ reading: null, blocked: account });
    // A late poll cannot reopen the layer after the account was hidden.
    usePicker.getState().apply({ ...selected("#a"), account });
    expect(usePicker.getState().reading).toBeNull();
  });

  it("hides an account even when its element cannot become a rule", async () => {
    await usePicker.getState().start();
    usePicker.getState().apply({
      status: "unusable",
      reason: "noStableSelector",
      tag: "a",
      excerpt: "Ann",
      canWiden: true,
      canNarrow: false,
      account,
    });
    await usePicker.getState().blockAccount();
    expect(invoke).toHaveBeenLastCalledWith("picker_block_account", expect.any(Object));
    expect(usePicker.getState().blocked).toEqual(account);
  });

  it("does nothing when the page offered no account", async () => {
    await usePicker.getState().start();
    usePicker.getState().apply(selected("#a"));
    invoke.mockClear();
    await usePicker.getState().blockAccount();
    expect(invoke).not.toHaveBeenCalled();
    expect(usePicker.getState().blocked).toBeNull();
  });

  it("keeps the choice open and reports it when the account cannot be hidden", async () => {
    await usePicker.getState().start();
    usePicker.getState().apply({ ...selected("#a"), account });
    invoke.mockRejectedValueOnce("a block list holds at most 500 accounts");
    await usePicker.getState().blockAccount();
    expect(usePicker.getState().blocked).toBeNull();
    expect(useApp.getState().error).toContain("500");
  });
});
