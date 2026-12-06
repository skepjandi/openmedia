import { useCallback, useEffect, useState } from "react";
import { appError } from "../../app/store";
import { useT } from "../../i18n/useT";
import { Spinner } from "../../shared/Spinner";
import { primaryBlockButton, quietBlockButton } from "../settings/ui";
import { share } from "./ipc";
import { errorKey, type ShareFlow } from "./shareFlow";

/** What a share shows once it has started: waiting for GitHub, working, thanks, or what went wrong. */
export function ShareProgress({
  flow,
  account,
  cancel,
  reset,
}: {
  flow: ShareFlow;
  account: { login: string | null };
  cancel: () => void;
  reset: () => void;
}) {
  const t = useT();
  return (
    <>
      {flow.phase === "starting" && <Spinner className="px-1" label={t("share.github.working")} />}
      {flow.phase === "polling" && (
        <div className="flex flex-col items-start gap-4 px-1">
          {flow.status?.state === "working" ? (
            <Spinner label={t("share.github.working")} />
          ) : (
            <>
              <p className="text-base leading-snug">{t("share.github.waiting")}</p>
              <Spinner />
              <button type="button" onClick={cancel} className={quietBlockButton}>
                {t("common.cancel")}
              </button>
            </>
          )}
        </div>
      )}
      {flow.phase === "done" && (
        <ThanksStep
          id={flow.id}
          hasLink={flow.prUrl !== null}
          login={flow.login ?? account.login}
          onDone={reset}
        />
      )}
      {(flow.phase === "failed" || flow.phase === "timeout") && (
        <div className="flex flex-col items-start gap-4 px-1">
          <p role="alert" className="text-base leading-snug">
            {flow.phase === "failed" && flow.errorCode === "invalid" && flow.error
              ? flow.error
              : t(
                  flow.phase === "timeout"
                    ? "share.github.error.timeout"
                    : errorKey(flow.errorCode),
                )}
          </p>
          <button type="button" onClick={reset} className={primaryBlockButton}>
            {t("share.github.tryAgain")}
          </button>
        </div>
      )}
    </>
  );
}

/** The GitHub account this device shares as, kept in Rust. Looked up again after a share ends. */
export function useShareAccount(refreshWhen: boolean) {
  const [login, setLogin] = useState<string | null>(null);

  useEffect(() => {
    let stale = false;
    share
      .account()
      .then((found) => {
        if (!stale) setLogin(found);
      })
      .catch(() => {
        if (!stale) setLogin(null);
      });
    return () => {
      stale = true;
    };
  }, [refreshWhen]);

  const signOut = useCallback(async () => {
    try {
      await share.signOut();
    } finally {
      setLogin(null);
    }
  }, []);

  return { login, signOut };
}

export function AccountRow({ login, onSignOut }: { login: string; onSignOut: () => void }) {
  const t = useT();
  return (
    <div className="flex flex-wrap items-center justify-between gap-2 px-1 text-sm text-paper/70">
      <span>{t("share.github.signedInAs", { login })}</span>
      <button type="button" onClick={onSignOut} className="py-1 font-medium text-accent">
        {t("share.github.signOut")}
      </button>
    </div>
  );
}

function ThanksStep({
  id,
  hasLink,
  login,
  onDone,
}: {
  id: string;
  hasLink: boolean;
  login: string | null;
  onDone: () => void;
}) {
  const t = useT();
  const [openError, setOpenError] = useState<string | null>(null);

  return (
    <div role="status" className="flex flex-col items-stretch gap-4 px-1">
      <p className="text-lg leading-snug font-medium">{t("share.github.thanks")}</p>
      {login && <p className="text-sm text-paper/60">{t("share.github.signedInAs", { login })}</p>}
      {hasLink && (
        <button
          type="button"
          onClick={() => {
            setOpenError(null);
            share.open(id).catch((failure: unknown) => setOpenError(appError(failure)));
          }}
          className="self-start py-1 text-sm font-medium text-accent"
        >
          {t("share.github.see")}
        </button>
      )}
      {openError && <p className="text-sm text-paper/70">{openError}</p>}
      <button type="button" onClick={onDone} className={primaryBlockButton}>
        {t("common.done")}
      </button>
    </div>
  );
}
