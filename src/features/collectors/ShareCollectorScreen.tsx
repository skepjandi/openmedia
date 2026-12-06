import { useEffect, useState } from "react";
import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { Screen } from "../../shared/Screen";
import { Picker } from "../settings/Picker";
import { AccountRow, ShareProgress, useShareAccount } from "../library/ShareParts";
import { useShare } from "../library/shareFlow";
import { primaryBlockButton } from "../settings/ui";
import { collectors } from "./ipc";
import type { CollectorItem } from "./types";

/** The guided "share a collector with everyone" page, opened from Settings. */
export function ShareCollectorScreen() {
  const open = useApp((s) => s.sheet === "share-collector");
  return open ? <ShareCollectorBody /> : null;
}

function ShareCollectorBody() {
  const closeSheet = useApp((s) => s.closeSheet);
  const t = useT();

  return (
    <Screen
      title={t("shareCollector.title")}
      closeLabel={t("common.back")}
      onClose={closeSheet}
      back
    >
      <CollectorShareFlow />
    </Screen>
  );
}

function CollectorShareFlow() {
  const t = useT();
  const { flow, begin, cancel, reset } = useShare();
  const account = useShareAccount(flow.phase === "done");
  const [own, setOwn] = useState<CollectorItem[] | null>(null);
  const startId = useApp((s) => s.shareCollectorId);
  const [collectorId, setCollectorId] = useState("");
  const [preview, setPreview] = useState<{ id: string; json: string } | null>(null);
  const [error, setError] = useState("");
  const definition = preview?.id === collectorId ? preview.json : null;

  useEffect(() => {
    let stale = false;
    collectors
      .list()
      .then((items) => {
        if (stale) return;
        const local = items.filter((item) => item.origin === "local");
        setOwn(local);
        setCollectorId(
          (current) => current || (local.find((item) => item.id === startId) ?? local[0])?.id || "",
        );
      })
      .catch((failure: unknown) => !stale && setError(String(failure)));
    return () => {
      stale = true;
    };
  }, [startId]);

  useEffect(() => {
    if (collectorId === "") return;
    let stale = false;
    collectors
      .sharePreview(collectorId)
      .then((json) => {
        if (stale) return;
        setError("");
        setPreview({ id: collectorId, json });
      })
      .catch((failure: unknown) => !stale && setError(String(failure)));
    return () => {
      stale = true;
    };
  }, [collectorId]);

  if (own === null) return error ? <ErrorLine message={error} /> : null;
  if (own.length === 0) {
    return <p className="px-1 text-sm text-paper/55">{t("shareCollector.none")}</p>;
  }

  const form = flow.phase === "idle" || flow.phase === "refused";

  return (
    <section className="mx-auto flex w-full max-w-xl flex-col gap-5">
      {form && (
        <>
          <div className="flex flex-col gap-2 text-sm font-medium text-paper/80">
            {t("shareCollector.pick")}
            <Picker
              label={t("shareCollector.pick")}
              value={collectorId}
              options={own.map((item) => ({ value: item.id, label: item.name }))}
              onChange={setCollectorId}
            />
          </div>
          {definition && (
            <div className="flex flex-col gap-2 text-sm font-medium text-paper/80">
              {t("shareCollector.definition")}
              <pre className="max-h-56 overflow-auto rounded-xl border border-hair bg-paper/[0.05] p-3 text-xs font-normal whitespace-pre-wrap">
                {definition}
              </pre>
            </div>
          )}
          {error && <ErrorLine message={error} />}
          {flow.phase === "refused" && <ErrorLine message={flow.message} />}
          <button
            type="button"
            disabled={definition === null}
            onClick={() => definition !== null && begin(() => collectors.shareStart(definition))}
            className={primaryBlockButton}
          >
            {t(account.login ? "share.github.send" : "share.github.continue")}
          </button>
          {account.login && (
            <AccountRow login={account.login} onSignOut={() => void account.signOut()} />
          )}
          <ul className="flex flex-col gap-2 rounded-2xl border border-hair bg-paper/[0.035] p-4 text-[13px] leading-relaxed text-paper/60">
            {!account.login && (
              <li className="border-s-2 border-accent/60 ps-3">{t("share.github.needAccount")}</li>
            )}
            <li className="border-s-2 border-accent/60 ps-3">{t("collectors.shareDisclosure")}</li>
            <li className="border-s-2 border-accent/60 ps-3">{t("share.github.afterReview")}</li>
          </ul>
        </>
      )}
      <ShareProgress flow={flow} account={account} cancel={cancel} reset={reset} />
    </section>
  );
}

function ErrorLine({ message }: { message: string }) {
  return (
    <p role="alert" className="px-1 text-sm text-paper/70">
      {message}
    </p>
  );
}
