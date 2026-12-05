import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface CollectorField { name: string; label: string; unit: string | null; sensitive: boolean }
export interface CollectorSample { field: string; at: number; value: number | string }
export interface Collector {
  id: string; name: string; summary: string; homepage: string | null; version: string;
  origin: "official" | "community" | "local"; source: "http" | "page"; hosts: string[];
  everyMinutes: number; hasScript: boolean; fields: CollectorField[]; enabled: boolean;
  lastRun: number | null; failures: number; paused: boolean; lastError: string | null;
  showOnPage: boolean; latest: CollectorSample[]; available: boolean;
}
export interface HistorySample { at: number; value: number | string }
export const collectors = {
  list: () => invoke<Collector[]>("collectors_list"),
  setEnabled: (id: string, enabled: boolean) => invoke<void>("collectors_set_enabled", { id, enabled }),
  resume: (id: string) => invoke<void>("collectors_resume", { id }),
  run: (id: string) => invoke<void>("collectors_run", { id }),
  tick: () => invoke<string[]>("collectors_tick"),
  history: (id: string, field: string, limit: number) => invoke<HistorySample[]>("collectors_history", { id, field, limit }),
  clearHistory: (id: string) => invoke<void>("collectors_clear_history", { id }),
  removeLocal: (id: string) => invoke<void>("collectors_remove_local", { id }),
  onChanged: (handler: (ids: string[]) => void): Promise<UnlistenFn> => listen<string[]>("collectors:changed", event => handler(event.payload)),
};
