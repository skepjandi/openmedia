import { useEffect } from "react";
import { downloads } from "../../shared/ipc";
import { useDownloadsStore } from "./store";

/** Keeps the shell's list in step with the manager for as long as the app runs. */
export function useDownloadEvents(): void {
  useEffect(() => {
    const { load, apply, reportSaveError } = useDownloadsStore.getState();
    const listening = [downloads.onChanged(apply), downloads.onSaveFailed(reportSaveError)];
    void load().catch(() => undefined);
    return () => {
      for (const pending of listening) void pending.then((unlisten) => unlisten());
    };
  }, []);
}
