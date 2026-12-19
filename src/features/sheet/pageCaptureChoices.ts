import type { CaptureCapabilities, CaptureMode } from "../../shared/ipc";

export function pageCaptureChoices(
  capabilities: CaptureCapabilities | null,
  incognito: boolean,
): CaptureMode[] {
  if (incognito || !capabilities) return [];
  const choices: CaptureMode[] = [];
  if (capabilities.visible) choices.push("visible");
  if (capabilities.fullPage) choices.push("fullPage");
  return choices;
}
