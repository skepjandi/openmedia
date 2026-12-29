import { useCallback, useEffect, useState } from "react";
import { appError } from "../../../app/store";
import { useT } from "../../../i18n/useT";
import { quietButton } from "../../settings/ui";
import { SignInButton } from "./SignInButton";
import { aiLogin, type ChatGptStatus } from "./ipc";

interface ChatGptSignInProps {
  onChanged: () => Promise<void>;
}

/** Signs in with the user's ChatGPT plan. Renders nothing where the platform has not approved the sign-in. */
export function ChatGptSignIn({ onChanged }: ChatGptSignInProps) {
  const t = useT();
  const [status, setStatus] = useState<ChatGptStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(
    () => aiLogin.chatGptStatus().then(setStatus, (e: unknown) => setError(appError(e))),
    [],
  );

  useEffect(() => {
    void load();
  }, [load]);

  const run = async (action: () => Promise<void>) => {
    setBusy(true);
    setError(null);
    try {
      await action();
      await load();
      await onChanged();
    } catch (e) {
      setError(appError(e));
    } finally {
      setBusy(false);
    }
  };

  if (!status?.available) return null;

  return (
    <div className="flex flex-col gap-2 px-4 py-3">
      <p className="text-[13px] leading-snug text-paper/60">{t("ai.chatGptNote")}</p>
      {status.signedIn ? (
        <div className="flex items-center gap-3">
          <span className="text-[14px]">
            {t("ai.chatGptSignedIn")}
            {status.email ? ` · ${status.email}` : ""}
          </span>
          <button
            type="button"
            className={quietButton}
            disabled={busy}
            onClick={() => void run(aiLogin.chatGptSignOut)}
          >
            {t("ai.chatGptSignOut")}
          </button>
        </div>
      ) : (
        <SignInButton name="ChatGPT" busy={busy} onSignIn={() => void run(aiLogin.chatGptSignIn)} />
      )}
      {error && (
        <p role="alert" className="text-[13px] text-red-400">
          {error}
        </p>
      )}
    </div>
  );
}
