import { useCallback, useEffect, useRef, useState } from "react";
import { appError, selectLocale, selectSheetShown, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { Screen } from "../../shared/Screen";
import { BottomSheet } from "../settings/Picker";
import {
  Group,
  LinkRow,
  Section,
  dangerButton,
  primaryBlockButton,
  quietButton,
} from "../settings/ui";
import { RequestCard } from "../settings/IssueSections";
import { collectors } from "./ipc";
import { CollectorIcon } from "./CollectorIcon";
import type { CollectorItem } from "./types";
import { collectorStatus, relativeTime } from "./logic";
import { StatusDot } from "./ui/StatusDot";

export function CollectorsScreen() {
  const open = useApp(selectSheetShown("collectors"));
  const covered = useApp((state) => state.sheet !== "collectors");
  const closeSheet = useApp((state) => state.closeSheet);
  const openSheet = useApp((state) => state.openSheet);
  const openDashboardTab = useApp((state) => state.openDashboardTab);
  const openCollectorChat = useApp((state) => state.openCollectorChat);
  const locale = useApp(selectLocale);
  const t = useT();
  const [items, setItems] = useState<CollectorItem[]>([]);
  const [error, setError] = useState("");
  const [removing, setRemoving] = useState<CollectorItem | null>(null);
  const menuList = useRef<HTMLDivElement>(null);
  const [progress, setProgress] = useState<
    Record<string, { requests: number; maxRequests: number; records: number }>
  >({});
  const refresh = useCallback(
    () =>
      collectors
        .list()
        .then(setItems)
        .catch((reason: unknown) => setError(appError(reason))),
    [],
  );
  useEffect(() => {
    if (!open) return;
    void refresh();
    const changed = collectors.onChanged(() => void refresh());
    const running = collectors.onProgress((event) =>
      setProgress((current) => ({ ...current, [event.id]: event })),
    );
    return () => {
      void changed.then((stop) => stop());
      void running.then((stop) => stop());
    };
  }, [open, refresh]);
  if (!open) return null;

  async function toggle(item: CollectorItem, enabled: boolean) {
    try {
      setError("");
      await collectors.setEnabled(item.id, enabled);
      await refresh();
    } catch (reason) {
      setError(appError(reason));
    }
  }

  const added = items.filter((item) => item.added);
  const row = (item: CollectorItem) => {
    const status = collectorStatus(item);
    const tone =
      status === "ok"
        ? "good"
        : status === "running"
          ? "running"
          : status === "partial"
            ? "partial"
            : status === "broken" || status === "failed"
              ? "broken"
              : "off";
    const label =
      status === "running"
        ? t("collectors.statusRunning", {
            requests: progress[item.id]?.requests ?? 0,
            maxRequests: progress[item.id]?.maxRequests ?? item.maxRequests,
          })
        : status === "partial"
          ? t("collectors.statusPartial")
          : status === "broken" || status === "failed"
            ? t("collectors.statusBroken")
            : status === "off"
              ? t("collectors.statusOff")
              : t("collectors.statusOk");
    const errorLine = status === "broken" || status === "failed" ? item.lastError : null;
    const relative = relativeTime(item.lastRun).replace(/(\d)([smhd])\b/, "$1 $2");
    return (
      <div key={item.id} className="py-1">
        <div className="flex min-h-[72px] items-center gap-2">
          <button
            type="button"
            onClick={() => openDashboardTab(item.id, item.name)}
            className="flex min-h-[72px] min-w-0 flex-1 items-center gap-3 px-4 py-2 text-start hover:bg-paper/[.04] focus-visible:outline focus-visible:outline-2 focus-visible:outline-accent"
          >
            <CollectorIcon name={item.name} homepage={item.homepage} hosts={item.hosts} />
            <span className="flex min-w-0 flex-1 flex-col justify-center">
              <span className="max-w-full truncate font-medium">{item.name}</span>
              <StatusDot tone={tone} className="mt-1 text-sm text-paper/80">
                {label}
              </StatusDot>
              <span className="mt-0.5 truncate text-xs text-paper/70">
                {t("collectors.itemCount", {
                  count: new Intl.NumberFormat(locale).format(item.itemCount),
                })}{" "}
                · {t("collectors.itemUpdated", { time: relative })}
              </span>
            </span>
          </button>
          <button
            type="button"
            role="switch"
            aria-checked={item.enabled}
            aria-label={
              item.enabled ? t("collectors.pause") : t("collectors.enabled", { name: item.name })
            }
            onClick={() => void toggle(item, !item.enabled)}
            className="me-4 grid h-11 w-14 shrink-0 place-items-center rounded-full focus-visible:outline focus-visible:outline-2 focus-visible:outline-accent"
          >
            <span
              aria-hidden="true"
              className={`relative h-7 w-12 rounded-full transition-colors ${item.enabled ? "bg-accent" : "bg-paper/20"}`}
            >
              <span
                className={`absolute top-0.5 size-6 rounded-full transition-all ${item.enabled ? "start-[22px] bg-on-accent" : "start-0.5 bg-paper/70"}`}
              />
            </span>
          </button>
        </div>
        <div className="flex items-center justify-between gap-3 px-4 pb-2">
          {errorLine ? (
            <p className="min-w-0 flex-1 truncate text-xs text-danger">{errorLine}</p>
          ) : (
            <span className="flex-1" />
          )}
          {item.paused && (
            <button
              type="button"
              className={`${quietButton} min-h-11 shrink-0`}
              onClick={() =>
                void collectors
                  .resume(item.id)
                  .then(refresh)
                  .catch((reason: unknown) => setError(appError(reason)))
              }
            >
              {t("collectors.resume")}
            </button>
          )}
          <button
            type="button"
            className="min-h-11 shrink-0 px-2 text-sm text-paper/65 hover:text-paper"
            onClick={() => setRemoving(item)}
          >
            {t("collectors.remove")}
          </button>
        </div>
      </div>
    );
  };

  return (
    <Screen
      title={t("collectors.title")}
      closeLabel={t("common.back")}
      onClose={closeSheet}
      back
      inert={covered}
    >
      <div className="space-y-6">
        <button className={primaryBlockButton} onClick={() => openCollectorChat()}>
          {t("collectors.createAssistant")}
        </button>
        {error && (
          <p role="alert" className="rounded-xl border border-danger/40 p-3 text-sm text-danger">
            {error}
          </p>
        )}
        <Group>
          <LinkRow
            title={t("collectors.library.title")}
            note={t("collectors.library.summary")}
            onClick={() => openSheet("collector-library")}
          />
          <LinkRow
            title={t("collectors.widgets")}
            note={t("collectors.widgetsSavedData")}
            onClick={() => openSheet("collector-widgets")}
          />
        </Group>
        {added.length === 0 ? (
          <section className="rounded-2xl border border-hair p-5">
            <h2 className="text-lg font-semibold">{t("collectors.noCollectors")}</h2>
            <p className="mt-2 text-sm text-paper/75">{t("collectors.emptyCopy")}</p>
          </section>
        ) : (
          <>
            {added.some((item) => item.enabled) && (
              <Section title={t("collectors.sectionOn")}>
                <Group>{added.filter((item) => item.enabled).map(row)}</Group>
              </Section>
            )}
            {added.some((item) => !item.enabled) && (
              <Section title={t("collectors.sectionOff")}>
                <Group>{added.filter((item) => !item.enabled).map(row)}</Group>
              </Section>
            )}
          </>
        )}
        <RequestCard kind="collector" />
      </div>
      {removing && (
        <BottomSheet
          label={t(
            removing.origin === "local" ? "collectors.removeConfirm" : "collectors.removeFromPage",
            { name: removing.name },
          )}
          onClose={() => setRemoving(null)}
          list={menuList}
        >
          <div className="flex flex-col gap-2 px-5 pt-2 pb-[calc(var(--safe-bottom)+20px)]">
            <button
              type="button"
              className={`${dangerButton} min-h-11`}
              onClick={() => {
                const target = removing;
                setRemoving(null);
                void collectors
                  .remove(target.id)
                  .then(refresh)
                  .catch((reason: unknown) => setError(appError(reason)));
              }}
            >
              {t("collectors.remove")}
            </button>
            <button
              type="button"
              className={`${quietButton} min-h-11`}
              onClick={() => setRemoving(null)}
            >
              {t("common.cancel")}
            </button>
          </div>
        </BottomSheet>
      )}
    </Screen>
  );
}
