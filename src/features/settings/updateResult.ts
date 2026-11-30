import type { AppUpdate } from "../../shared/ipc";

/** What the Updates section tells the user after a check. */
export type UpdateResult =
  { kind: "none" } | { kind: "current" } | { kind: "app"; version: string };

export function summarizeUpdate(app: AppUpdate | null): UpdateResult {
  return app ? { kind: "app", version: app.version } : { kind: "current" };
}
