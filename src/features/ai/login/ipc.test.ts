import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

import { aiLogin } from "./ipc";

beforeEach(() => {
  invoke.mockReset();
});

describe("aiLogin.oauthLogin", () => {
  it("sends the provider id and the wire name Rust deserialises", async () => {
    invoke.mockResolvedValue(undefined);

    await aiLogin.oauthLogin("8f0c2b7e-0000-4000-8000-000000000001", "huggingFace");

    expect(invoke).toHaveBeenCalledWith("ai_oauth_login", {
      id: "8f0c2b7e-0000-4000-8000-000000000001",
      provider: "huggingFace",
    });
  });
});

describe("aiLogin ChatGPT commands", () => {
  it("reads the sign-in status Rust returns", async () => {
    invoke.mockResolvedValue({ available: true, signedIn: true, email: "user@example.com" });

    await expect(aiLogin.chatGptStatus()).resolves.toEqual({
      available: true,
      signedIn: true,
      email: "user@example.com",
    });
    expect(invoke).toHaveBeenCalledWith("ai_chatgpt_status");
  });

  it("starts sign-in and sign-out through their Rust commands", async () => {
    invoke.mockResolvedValue(undefined);

    await aiLogin.chatGptSignIn();
    await aiLogin.chatGptSignOut();

    expect(invoke).toHaveBeenNthCalledWith(1, "ai_chatgpt_sign_in", undefined);
    expect(invoke).toHaveBeenNthCalledWith(2, "ai_chatgpt_sign_out", undefined);
  });
});
