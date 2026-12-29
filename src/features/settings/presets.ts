/** The provider list comes from Rust (`ai_presets`). Custom is the shell's own entry: any OpenAI-compatible endpoint. */
export const CUSTOM_PRESET = {
  id: "custom",
  labelKey: "ai.presetCustom",
  placeholder: "http://localhost:11434/v1",
} as const;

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
