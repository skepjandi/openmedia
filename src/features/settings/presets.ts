import type { MessageKey } from "../../i18n/messages";
import type { ProviderKind } from "../../shared/ipc";

export interface Preset {
  id: string;
  label: string;
  /** Set when the label is not a brand name and has to be translated. */
  labelKey?: MessageKey;
  kind: ProviderKind;
  baseUrl: string;
  placeholder?: string;
}

/** Starting points only. Every field stays editable, and Rust validates what is saved. */
export const PRESETS: Preset[] = [
  { id: "anthropic", label: "Anthropic", kind: "anthropic", baseUrl: "https://api.anthropic.com" },
  { id: "openai", label: "OpenAI", kind: "openAiCompatible", baseUrl: "https://api.openai.com/v1" },
  {
    id: "gemini",
    label: "Google Gemini",
    kind: "openAiCompatible",
    baseUrl: "https://generativelanguage.googleapis.com/v1beta/openai",
  },
  {
    id: "openrouter",
    label: "OpenRouter",
    kind: "openAiCompatible",
    baseUrl: "https://openrouter.ai/api/v1",
  },
  {
    id: "opencode-zen",
    label: "OpenCode Zen",
    kind: "openAiCompatible",
    baseUrl: "https://opencode.ai/inference/openai/v1",
  },
  {
    id: "custom",
    label: "Custom (OpenAI-compatible)",
    labelKey: "ai.presetCustom",
    kind: "openAiCompatible",
    baseUrl: "",
    placeholder: "http://localhost:11434/v1",
  },
];

export const MAX_FAVORITE_NAME = 20;
/** Mirrors `MAX_BOTTOM_MARGIN` in `library.rs`, which is what enforces it. */
export const MAX_BOTTOM_MARGIN = 200;

/** OpenRouter lists a model's free variant under the same id with a `:free` suffix. */
export function isFreeModel(baseUrl: string, model: string): boolean {
  try {
    return new URL(baseUrl).hostname === "openrouter.ai" && model.endsWith(":free");
  } catch {
    return false;
  }
}
