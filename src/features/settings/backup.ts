import { invoke } from "@tauri-apps/api/core";

export type BackupCategory = "library" | "recipes" | "collectors";
export type ConflictAction = "replace" | "keepBoth" | "skip" | "abort";

export interface BackupPreview {
  categories: BackupCategory[];
  librarySettingsConflict: boolean;
  recipeConflicts: string[];
  collectorConflicts: string[];
}

export interface ConflictResolution {
  category: BackupCategory;
  id: string;
  action: ConflictAction;
}

export const exportBackup = (categories: BackupCategory[]) =>
  invoke<string>("data_backup_export", { categories });

export const previewBackup = (text: string) =>
  invoke<BackupPreview>("data_backup_preview", { text });

export const restoreBackup = async (text: string, resolutions: ConflictResolution[]) => {
  await invoke("data_backup_restore", { text, resolutions });
};
