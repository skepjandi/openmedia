import { useEffect, useState } from "react";
import { describeError } from "../../i18n/errors";
import type { Translate } from "../../i18n/translate";
import { useT } from "../../i18n/useT";
import { updates, type AppInfo } from "../../shared/ipc";
import { Group, Section, primaryButton, quietButton } from "./ui";
import { summarizeUpdate, type UpdateResult } from "./updateResult";

type Phase = "idle" | "checking" | "installing";

/** Checks for a new desktop version (builds outside the stores) and installs it when asked. */
export function UpdatesSection() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [result, setResult] = useState<UpdateResult>({ kind: "none" });
  const [phase, setPhase] = useState<Phase>("idle");
  const [failure, setFailure] = useState<string | null>(null);
  const t = useT();

  useEffect(() => {
    updates.info().then(setInfo, () => undefined);
  }, []);

  const check = async () => {
    setPhase("checking");
    setFailure(null);
    try {
      setResult(summarizeUpdate(info?.selfUpdate ? await updates.check() : null));
    } catch (error) {
      setFailure(describeError(error, t));
    } finally {
      setPhase("idle");
    }
  };

  const install = async () => {
    setPhase("installing");
    setFailure(null);
    try {
      await updates.install();
    } catch (error) {
      setFailure(describeError(error, t));
      setPhase("idle");
    }
  };

  // Store builds are updated by their store; there is nothing to offer.
  if (info && !info.selfUpdate) return null;

  return (
    <Section title={t("settings.updates")} note={t("settings.updatesNote")}>
      <Group>
        <div className="flex items-center justify-between gap-3 px-4 py-3.5">
          <div className="min-w-0">
            <div className="text-base">
              {t("settings.updatesVersion", { version: info?.version ?? "" })}
            </div>
            <div className="text-sm text-paper/55">{failure ?? message(result, t)}</div>
          </div>
          {result.kind === "app" ? (
            <button
              type="button"
              disabled={phase !== "idle"}
              onClick={() => void install()}
              className={primaryButton}
            >
              {phase === "installing"
                ? t("settings.updatesInstalling")
                : t("settings.updatesInstall")}
            </button>
          ) : (
            <button
              type="button"
              disabled={phase !== "idle" || info === null}
              onClick={() => void check()}
              className={quietButton}
            >
              {phase === "checking" ? t("settings.updatesChecking") : t("settings.updatesCheck")}
            </button>
          )}
        </div>
      </Group>
    </Section>
  );
}

function message(result: UpdateResult, t: Translate): string {
  switch (result.kind) {
    case "app":
      return t("settings.updatesAppAvailable", { version: result.version });
    case "current":
      return t("settings.updatesCurrent");
    case "none":
      return "";
  }
}
