import { useEffect, useRef, useState } from "react";
import { selectLocale, selectQuickFavorites, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { QUICK_ACCESS_LIMIT, displayHost, quickAccess } from "../../shared/favorites";
import { usage, type Favorite, type UsageReport } from "../../shared/ipc";
import { PlusIcon, ReloadIcon } from "../../shared/icons";
import { Screen } from "../../shared/Screen";
import { useIconForUrl } from "../../shared/siteIcons";
import { PlayingBadge } from "../../shared/PlayingBadge";
import { SiteTile } from "../../shared/SiteTile";
import { describeAddress } from "../history/address";
import { formatDuration, localDay } from "../stats/format";
import { Group, GroupLabel, primaryBlockButton, quietButton } from "../settings/ui";
import { findFavoriteSession, type Session } from "../web/sessions";
import { FavoriteRows } from "./FavoriteRows";
import { tabDropKey, useGroupInto } from "./groupDrop";
import { dropKeyAt, useDropHover, useHoldDrag, useIsDropTarget } from "./holdDrag";
import { formatMs, secondsTodayFor, tabNumber } from "./tabs";
import type { ClosedTab } from "./closedTabs";

/** How much of a row's height, around its middle, files a dropped site with it instead of reordering. */
const GROUP_ZONE = 0.5;

const NO_HISTORY: string[] = [];
/** How many recent addresses the Tabs screen shows; the History screen has them all. */
const HISTORY_PREVIEW = 8;

/**
 * Every open site, the sites closed since launch, the quick-access sites and recent history in one
 * place, with how each open site performs.
 */
export function TabsSheet() {
  const open = useApp((s) => s.sheet === "tabs");
  return open ? <TabsPage /> : null;
}

/** Mounted only while open, so the times it shows are counted from the moment it opened. */
function TabsPage() {
  const closeSheet = useApp((s) => s.closeSheet);
  const openSheet = useApp((s) => s.openSheet);
  const sessions = useApp((s) => s.sessions);
  const activeId = useApp((s) => s.activeId);
  const blankTab = useApp((s) => s.blankTab);
  const openNewTab = useApp((s) => s.openNewTab);
  const favorites = useApp(selectQuickFavorites);
  const history = useApp((s) => s.state?.history) ?? NO_HISTORY;
  const openSession = useApp((s) => s.openSession);
  const openHistory = useApp((s) => s.openHistory);
  const closeSession = useApp((s) => s.closeSession);
  const resetSession = useApp((s) => s.resetSession);
  const closeOtherSessions = useApp((s) => s.closeOtherSessions);
  const moveSession = useApp((s) => s.moveSession);
  const groupInto = useGroupInto();
  const closedTabs = useApp((s) => s.closedTabs);
  const reopenClosedTab = useApp((s) => s.reopenClosedTab);
  const t = useT();
  const [report, setReport] = useState<UsageReport | null>(null);
  const [now, setNow] = useState(() => Date.now());
  const [drag, setDrag] = useState<{ from: number; to: number } | null>(null);

  useEffect(() => {
    let cancelled = false;
    usage
      .report(localDay(new Date()), 1)
      .then((next) => {
        if (cancelled) return;
        setReport(next);
        setNow(Date.now());
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, []);

  const tabs = sessions;

  return (
    <Screen
      title={t("tabs.title")}
      subtitle={t("tabs.subtitle")}
      closeLabel={t("tabs.close")}
      onClose={closeSheet}
    >
      <div className="flex flex-col gap-6">
        <section>
          <GroupLabel>{t("tabs.open")}</GroupLabel>
          <button type="button" onClick={openNewTab} className={`mb-3 ${primaryBlockButton}`}>
            <PlusIcon />
            {t("tabs.newTab")}
          </button>
          {tabs.length === 0 ? (
            <Empty text={t("tabs.openEmpty")} />
          ) : (
            <Group>
              {tabs.map((session, index) => (
                <OpenTab
                  key={session.id}
                  session={session}
                  index={index}
                  count={tabs.length}
                  dropMark={dropMarkFor(index, drag)}
                  active={session.id === activeId && !blankTab}
                  now={now}
                  secondsToday={secondsTodayFor(report, session.scope)}
                  favorites={favorites}
                  onOpen={() => openSession(session.id)}
                  onClose={() => closeSession(session.id)}
                  onReset={() => resetSession(session.id)}
                  onMove={(toIndex) => moveSession(session.id, toIndex)}
                  onGroup={(targetKey) => {
                    const url = session.url ?? session.openedUrl;
                    void groupInto({ kind: "page", url }, targetKey);
                  }}
                  onDragTarget={(toIndex) =>
                    setDrag(toIndex === null ? null : { from: index, to: toIndex })
                  }
                />
              ))}
            </Group>
          )}
          {tabs.length > 1 && (
            <button type="button" onClick={closeOtherSessions} className={`mt-3 ${quietButton}`}>
              {t("tabs.closeOthers")}
            </button>
          )}
          <p className="px-1 pt-2 text-[13px] leading-snug text-paper/50">{t("tabs.closeNote")}</p>
          {tabs.length > 1 && (
            <p className="px-1 pt-2 text-[13px] leading-snug text-paper/50">
              {t("tabs.arrangeNote")} {t("tabs.groupNote")}
            </p>
          )}
        </section>

        <section>
          <GroupLabel>{t("tabs.recentlyClosed")}</GroupLabel>
          {closedTabs.length === 0 ? (
            <Empty text={t("tabs.closedEmpty")} />
          ) : (
            <Group>
              {closedTabs.map((tab) => (
                <ClosedRow
                  key={tab.id}
                  tab={tab}
                  now={now}
                  favorites={favorites}
                  onOpen={() => reopenClosedTab(tab.id)}
                />
              ))}
            </Group>
          )}
        </section>

        <section>
          <GroupLabel>{t("tabs.quickAccess")}</GroupLabel>
          {favorites.length === 0 ? (
            <Empty text={t("favorites.quickEmpty")} />
          ) : (
            <FavoriteRows
              favorites={favorites}
              shown={quickAccess(favorites).map((_, index) => index)}
            />
          )}
          {favorites.length > 1 && (
            <p className="px-1 pt-2 text-[13px] leading-snug text-paper/50">
              {t("favorites.groupNote")}
            </p>
          )}
          {favorites.length > QUICK_ACCESS_LIMIT && (
            <button
              type="button"
              onClick={() => openSheet("favorites")}
              className={`mt-3 ${quietButton}`}
            >
              {t("favorites.more", { count: favorites.length - QUICK_ACCESS_LIMIT })}
            </button>
          )}
        </section>

        <section>
          <GroupLabel>{t("tabs.history")}</GroupLabel>
          {history.length === 0 ? (
            <Empty text={t("history.empty")} />
          ) : (
            <>
              <Group>
                {history.slice(0, HISTORY_PREVIEW).map((url) => (
                  <HistoryRow
                    key={url}
                    url={url}
                    favorites={favorites}
                    sessions={sessions}
                    onOpen={() => openHistory(url)}
                  />
                ))}
              </Group>
              {history.length > HISTORY_PREVIEW && (
                <button
                  type="button"
                  onClick={() => openSheet("history")}
                  className={`mt-3 ${quietButton}`}
                >
                  {t("tabs.allHistory", { count: history.length })}
                </button>
              )}
            </>
          )}
        </section>
      </div>
    </Screen>
  );
}

function ClosedRow({
  tab,
  now,
  favorites,
  onOpen,
}: {
  tab: ClosedTab;
  now: number;
  favorites: readonly Favorite[];
  onOpen: () => void;
}) {
  const t = useT();
  const locale = useApp(selectLocale);
  const host = displayHost(tab.url);
  const icon = useIconForUrl(tab.url, favorites);
  const title = tab.title ?? host;
  return (
    <button
      type="button"
      aria-label={t("tabs.reopen", { name: title })}
      onClick={onOpen}
      className="flex w-full items-center gap-3 px-4 py-3 text-start active:bg-paper/[0.06]"
    >
      <SiteTile name={host} icon={icon} />
      <span className="min-w-0 flex-1">
        <span className="block truncate text-base font-medium">{title}</span>
        <span className="block truncate text-sm text-paper/55">
          {host} · {t("tabs.closedAgo", { value: relativeAge(now - tab.closedAt, locale) })}
        </span>
      </span>
      <span className="shrink-0 text-sm text-accent">{t("tabs.reopenShort")}</span>
    </button>
  );
}

function Empty({ text }: { text: string }) {
  return (
    <p className="rounded-2xl border border-dashed border-hair px-4 py-5 text-sm text-paper/55">
      {text}
    </p>
  );
}

/** Where the drop line sits on a row while another row is dragged over the list. */
function dropMarkFor(
  index: number,
  drag: { from: number; to: number } | null,
): "before" | "after" | null {
  if (drag === null || index !== drag.to || drag.to === drag.from) return null;
  return drag.to < drag.from ? "before" : "after";
}

interface OpenTabProps {
  session: Session;
  index: number;
  count: number;
  dropMark: "before" | "after" | null;
  active: boolean;
  now: number;
  secondsToday: number | null;
  favorites: readonly Favorite[];
  onOpen: () => void;
  onClose: () => void;
  onReset: () => void;
  onMove: (toIndex: number) => void;
  onGroup: (targetKey: string) => void;
  onDragTarget: (toIndex: number | null) => void;
}

function OpenTab({
  session,
  index,
  count,
  dropMark,
  active,
  now,
  secondsToday,
  favorites,
  onOpen,
  onClose,
  onReset,
  onMove,
  onGroup,
  onDragTarget,
}: OpenTabProps) {
  const t = useT();
  const locale = useApp(selectLocale);
  const address = session.url ?? session.openedUrl;
  const host = displayHost(address);
  const icon = useIconForUrl(address, favorites);
  const title = session.title?.trim() || host;
  const idleMs = now - session.lastUsed;
  const number = tabNumber(index);
  const rowRef = useRef<HTMLDivElement>(null);
  const dropKey = tabDropKey(session.id);
  const dropTarget = useIsDropTarget(dropKey);
  const stats = [
    session.paintMs !== null ? t("tabs.statPaint", { value: formatMs(session.paintMs) }) : null,
    session.loadMs !== null ? t("tabs.statLoad", { value: formatMs(session.loadMs) }) : null,
    secondsToday !== null ? t("tabs.statToday", { value: formatDuration(secondsToday, t) }) : null,
    active ? t("tabs.statShowing") : t("tabs.statIdle", { value: relativeAge(idleMs, locale) }),
  ].filter((part): part is string => part !== null);

  const targetFor = (dy: number) => {
    const height = rowRef.current?.offsetHeight ?? 1;
    return Math.min(Math.max(index + Math.round(dy / height), 0), count - 1);
  };

  const { lifted, offset, guardClick, handlers } = useHoldDrag({
    enabled: true,
    onDrag: (point, start) => {
      const group = dropKeyAt(point.x, point.y, dropKey, GROUP_ZONE);
      useDropHover.getState().setOver(group);
      onDragTarget(group === null && count > 1 ? targetFor(point.y - start.y) : null);
    },
    onDrop: (point, start) => {
      const group = dropKeyAt(point.x, point.y, dropKey, GROUP_ZONE);
      if (group !== null) {
        onGroup(group);
        return;
      }
      const to = targetFor(point.y - start.y);
      if (count > 1 && to !== index) onMove(to);
    },
    onEnd: () => {
      useDropHover.getState().setOver(null);
      onDragTarget(null);
    },
  });

  return (
    <div
      ref={rowRef}
      data-drop-key={dropKey}
      data-lifted={lifted ? "true" : undefined}
      style={lifted ? { transform: `translateY(${offset}px) scale(1.02)` } : undefined}
      className={`relative flex items-center transition-[transform,box-shadow] duration-150 ${
        lifted ? "z-10 rounded-xl bg-ink shadow-2xl shadow-black/50" : ""
      } ${dropTarget ? "rounded-xl bg-accent/15 ring-2 ring-inset ring-accent" : ""} ${dropMark === "before" ? "border-t-2 border-t-paper" : ""} ${
        dropMark === "after" ? "border-b-2 border-b-paper" : ""
      }`}
    >
      <button
        type="button"
        aria-current={active ? "page" : undefined}
        onClick={guardClick(onOpen)}
        {...handlers}
        className="flex min-w-0 flex-1 select-none items-center gap-3 px-4 py-3 text-start aria-[current=page]:bg-paper/[0.08] active:bg-paper/[0.06]"
      >
        <span
          role={number === null ? undefined : "img"}
          aria-label={number === null ? undefined : t("tabs.number", { value: number })}
          className={`grid size-5 shrink-0 place-items-center rounded-md text-[11px] font-semibold tabular-nums ${
            number === null ? "" : "bg-paper/10 text-paper/70"
          }`}
        >
          {number}
        </span>
        <span className="relative shrink-0">
          <SiteTile name={host} icon={icon} />
          {session.playing && <PlayingBadge label={t("media.playing")} />}
        </span>
        <span className="min-w-0 flex-1">
          <span className="block truncate text-base font-medium">{title}</span>
          <span className="block truncate text-sm text-paper/55">{host}</span>
          <span className="mt-0.5 block text-[13px] leading-snug text-paper/50 tabular-nums">
            {session.loading ? t("tabs.loading") : stats.join(" · ")}
          </span>
        </span>
      </button>
      {count > 1 && (
        <span className="flex shrink-0 flex-col">
          <button
            type="button"
            aria-label={t("tabs.moveUp", { name: title })}
            disabled={index === 0}
            onClick={() => onMove(index - 1)}
            className="grid h-6 w-9 place-items-center text-paper/55 active:bg-paper/[0.06] disabled:opacity-30"
          >
            <MoveIcon up />
          </button>
          <button
            type="button"
            aria-label={t("tabs.moveDown", { name: title })}
            disabled={index === count - 1}
            onClick={() => onMove(index + 1)}
            className="grid h-6 w-9 place-items-center text-paper/55 active:bg-paper/[0.06] disabled:opacity-30"
          >
            <MoveIcon up={false} />
          </button>
        </span>
      )}
      <button
        type="button"
        aria-label={t("tabs.resetOne", { name: title })}
        onClick={onReset}
        className="grid size-12 shrink-0 place-items-center text-paper/55 active:bg-paper/[0.06]"
      >
        <ReloadIcon />
      </button>
      <button
        type="button"
        aria-label={t("tabs.closeOne", { name: title })}
        onClick={onClose}
        className="grid size-12 shrink-0 place-items-center text-paper/55 active:bg-paper/[0.06]"
      >
        <TabsCloseIcon />
      </button>
    </div>
  );
}

function MoveIcon({ up }: { up: boolean }) {
  return (
    <svg
      viewBox="0 0 24 24"
      width="16"
      height="16"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={up ? "M6 15l6-6 6 6" : "M6 9l6 6 6-6"} />
    </svg>
  );
}

function HistoryRow({
  url,
  favorites,
  sessions,
  onOpen,
}: {
  url: string;
  favorites: readonly Favorite[];
  sessions: Session[];
  onOpen: () => void;
}) {
  const t = useT();
  const { host, rest } = describeAddress(url);
  const icon = useIconForUrl(url, favorites);
  const live = findFavoriteSession(sessions, url) !== undefined;
  return (
    <button
      type="button"
      onClick={onOpen}
      className="flex w-full items-center gap-3 px-4 py-3 text-start active:bg-paper/[0.06]"
    >
      <SiteTile name={host} icon={icon} />
      <span className="min-w-0 flex-1">
        <span className="block truncate text-base font-medium">{host}</span>
        {rest && <span className="block truncate text-sm text-paper/50 tabular-nums">{rest}</span>}
      </span>
      {live && <span className="shrink-0 text-sm text-accent">{t("tabs.isOpen")}</span>}
    </button>
  );
}

function TabsCloseIcon() {
  return (
    <svg
      viewBox="0 0 24 24"
      width="18"
      height="18"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      aria-hidden="true"
    >
      <path d="M6 6l12 12M18 6L6 18" />
    </svg>
  );
}

/** `3 minutes ago` in the app's language. */
function relativeAge(ms: number, locale: string): string {
  const formatter = new Intl.RelativeTimeFormat(locale, { numeric: "auto", style: "short" });
  const minutes = Math.round(Math.max(0, ms) / 60_000);
  if (minutes < 1) return formatter.format(0, "minute");
  if (minutes < 60) return formatter.format(-minutes, "minute");
  return formatter.format(-Math.round(minutes / 60), "hour");
}
