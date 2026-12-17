import { useCallback, useEffect, useState } from "react";
import { type Snippet, type SnippetSettings, snippets } from "../../shared/ipc";

/** Snippet settings plus the mutations that reload them; `run` reports failure instead of throwing. */
export function useSnippets() {
  const [settings, setSettings] = useState<SnippetSettings | null>(null);
  const [error, setError] = useState<unknown>(null);

  const refresh = useCallback(
    () =>
      snippets
        .settings()
        .then(setSettings)
        .catch((failure: unknown) => setError(failure)),
    [],
  );

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const run = useCallback(
    async (action: () => Promise<unknown>): Promise<boolean> => {
      setError(null);
      try {
        await action();
        await refresh();
        return true;
      } catch (failure) {
        setError(failure);
        return false;
      }
    },
    [refresh],
  );

  return {
    settings,
    error,
    save: (snippet: Snippet) => run(() => snippets.save(snippet)),
    remove: (id: string) => run(() => snippets.remove(id)),
    setTriggers: (enabled: boolean) => run(() => snippets.setTriggers(enabled)),
    setTriggerSite: (site: string, enabled: boolean | null) =>
      run(() => snippets.setTriggerSite(site, enabled)),
    insert: (url: string, id: string) => snippets.insert(url, id),
  };
}
