import { invoke } from "@tauri-apps/api/core";
import type { ProviderKind } from "../../../shared/ipc";

/** The providers that sign in through a browser; their credential is issued by the provider. */
export type LoginProvider = "openRouter" | "huggingFace";

/** One starting point from Rust's `presets.rs`. Every field stays editable on the provider. */
export interface AiPreset {
  id: string;
  name: string;
  kind: ProviderKind;
  baseUrl: string;
  login: LoginProvider | null;
}

export interface ChatGptStatus {
  available: boolean;
  signedIn: boolean;
  email: string | null;
}

async function command(name: string, args?: Record<string, unknown>): Promise<void> {
  await invoke(name, args);
}

export const aiLogin = {
  presets: () => invoke<AiPreset[]>("ai_presets"),
  oauthLogin: (id: string, provider: LoginProvider) => command("ai_oauth_login", { id, provider }),
  chatGptStatus: () => invoke<ChatGptStatus>("ai_chatgpt_status"),
  chatGptSignIn: () => command("ai_chatgpt_sign_in"),
  chatGptSignOut: () => command("ai_chatgpt_sign_out"),
};
