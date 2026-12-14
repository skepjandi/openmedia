import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { selectLocale, selectQuickFavorites, selectTabsOpen, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { QUICK_ACCESS_LIMIT, displayHost, quickAccess } from "../../shared/favorites";
import { usage, type Favorite, type UsageReport } from "../../shared/ipc";
import { FolderIcon, PlusIcon, ReloadIcon } from "../../shared/icons";
import { Screen } from "../../shared/Screen";
import { useIconForUrl } from "../../shared/siteIcons";
import { PlayingBadge } from "../../shared/PlayingBadge";
import { SiteTile } from "../../shared/SiteTile";
import { describeAddress } from "../history/address";
import { formatDuration, localDay } from "../stats/format";
import { Group, GroupLabel, primaryBlockButton, quietButton } from "../settings/ui";
import { findFavoriteSession, type Session } from "../web/sessions";
import { AddToFolderDialog } from "./AddToFolderDialog";
import { FavoriteRows } from "./FavoriteRows";
import { formatMs, searchTabs, secondsTodayFor, tabNumber } from "./tabs";
import type { ClosedTab } from "./closedTabs";

/** How long a press has to stay put before the row lifts and can be dragged. */
const HOLD_MS = 350;
/** How far a press may wander before the hold is given up and the page scrolls instead. */
const HOLD_SLOP_PX = 8;

const NO_HISTORY: string[] = [];
/** How many recent addresses the Tabs screen shows; the History screen has them all. */
const HISTORY_PREVIEW = 8;

/**
 * Every open site, the sites closed since launch, the quick-access sites and recent history in one
 * place, with how each open site performs.
 */
export function TabsSheet() {
  const open = useApp(selectTabsOpen);
  const covered = useApp((s) => s.sheet !== "tabs");
  return open ? <TabsPage covered={covered} /> : null;
}

/** Mounted only while open, so the times it shows are counted from the moment it opened. */
function TabsPage({ covered }: { covered: boolean }) {
  const closeSheet = useApp((s) => s.closeSheet);
  const openSheet = useApp((s) => s.openSheet);
  const incognito = useApp((s) => s.incognito.active);
  const sessions = useApp((s) => s.sessions);
  const activeId = useApp((s) => s.activeId);
  const blankTab = useApp((s) => s.blankTab);
  const dashboardTabs = useApp((s) => s.dashboardTabs);
  const openNewTab = useApp((s) => s.openNewTab);
  const favorites = useApp(selectQuickFavorites);
  const history = useApp((s) => s.state?.history) ?? NO_HISTORY;
  const openSession = useApp((s) => s.openSession);
  const openHistory = useApp((s) => s.openHistory);
  const closeSession = useApp((s) => s.closeSession);
  const resetSession = useApp((s) => s.resetSession);
  const closeOtherSessions = useApp((s) => s.closeOtherSessions);
  const moveSession = useApp((s) => s.moveSession);
  const closedTabs = useApp((s) => s.closedTabs);
  const reopenClosedTab = useApp((s) => s.reopenClosedTab);
  const t = useT();
  const [report, setReport] = useState<UsageReport | null>(null);
  const [now, setNow] = useState(() => Date.now());
  const [drag, setDrag] = useState<{ from: number; to: number } | null>(null);
  const [tabQuery, setTabQuery] = useState("");
  const [filing, setFiling] = useState<Session | null>(null);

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
  const visibleTabs = searchTabs(tabs, tabQuery);

  return (
    <Screen
      title={t("tabs.title")}
      subtitle={t("tabs.subtitle")}
      closeLabel={t("tabs.close")}
      onClose={closeSheet}
      inert={covered}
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
            <>
              <input
                type="search"
                aria-label={t("tabs.search")}
                placeholder={t("tabs.search")}
                value={tabQuery}
                onChange={(event) => {
                  setTabQuery(event.currentTarget.value);
                  setDrag(null);
                }}
                className="mb-3 w-full rounded-xl border border-paper/15 bg-ink/20 px-3 py-2 text-sm text-paper placeholder:text-paper/45"
              />
              {visibleTabs.length === 0 ? (
                <Empty text={t("tabs.noSearchResults")} />
              ) : (
                <Group>
                  {visibleTabs.map((session) => {
                    const index = tabs.indexOf(session);
                    return (
                      <OpenTab
                        key={session.id}
                        session={session}
                        index={index}
                        count={tabQuery ? 0 : tabs.length}
                        dropMark={tabQuery ? null : dropMarkFor(index, drag)}
                        active={session.id === activeId && !blankTab}
                        now={now}
                        secondsToday={secondsTodayFor(report, session.scope)}
                        favorites={favorites}
                        onOpen={() => openSession(session.id)}
                        onClose={() => closeSession(session.id)}
                        onReset={() => resetSession(session.id)}
                        onMove={(toIndex) => moveSession(session.id, toIndex)}
                        onAddToFolder={() => setFiling(session)}
                        onDragTarget={(toIndex) =>
                          setDrag(toIndex === null ? null : { from: index, to: toIndex })
                        }
                      />
                    );
                  })}
                </Group>
              )}
            </>
          )}
          {tabs.length > 1 && (
            <button type="button" onClick={closeOtherSessions} className={`mt-3 ${quietButton}`}>
              {t("tabs.closeOthers")}
            </button>
          )}
          <p className="px-1 pt-2 text-[13px] leading-snug text-paper/50">{t("tabs.closeNote")}</p>
          {dashboardTabs.length > 0 && (
            <div className="mt-4">
              <GroupLabel>{t("collectors.dashboardTabs")}</GroupLabel>
              <Group>
                {dashboardTabs.map((dashboard) => (
                  <div key={dashboard.id} className="flex items-center gap-3 px-3 py-2">
                    <svg
                      aria-hidden="true"
                      viewBox="0 0 20 20"
                      className="size-5 shrink-0 text-accent"
                    >
                      <path
                        d="M2 3h16v14H2zM5 13l3-4 3 2 4-5"
                        fill="none"
                        stroke="currentColor"
                        strokeWidth="1.5"
                      />
                    </svg>
                    <button
                      type="button"
                      className="min-w-0 flex-1 truncate text-left"
                      onClick={() => openSession(dashboard.id)}
                    >
                      {dashboard.name}
                    </button>
                    <button
                      type="button"
                      className={quietButton}
                      aria-label={`${t("tabs.close")}: ${dashboard.name}`}
                      onClick={() => closeSession(dashboard.id)}
                    >
                      {t("tabs.close")}
                    </button>
                  </div>
                ))}
              </Group>
            </div>
          )}
          {tabs.length > 1 && (
            <p className="px-1 pt-2 text-[13px] leading-snug text-paper/50">
              {t("tabs.arrangeNote")}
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
          <div className="mt-3 flex flex-wrap gap-2">
            <button
              type="button"
              onClick={() => openSheet(incognito ? "incognito-folders" : "folders")}
              className={quietButton}
            >
              {t("favorites.folderManage")}
            </button>
            {favorites.length > QUICK_ACCESS_LIMIT && (
              <button type="button" onClick={() => openSheet("favorites")} className={quietButton}>
                {t("favorites.more", { count: favorites.length - QUICK_ACCESS_LIMIT })}
              </button>
            )}
          </div>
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
      {filing && (
        <AddToFolderDialog
          source={{ kind: "page", url: filing.url ?? filing.openedUrl }}
          name={filing.title?.trim() || displayHost(filing.url ?? filing.openedUrl)}
          onClose={() => setFiling(null)}
        />
      )}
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
  onAddToFolder: () => void;
  onDragTarget: (toIndex: number | null) => void;
}

interface Press {
  pointerId: number;
  startX: number;
  startY: number;
  armed: boolean;
  timer: number;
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
  onAddToFolder,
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
  const press = useRef<Press | null>(null);
  const suppressClick = useRef(false);
  const [lifted, setLifted] = useState(false);
  const [offset, setOffset] = useState(0);
  const stats = [
    session.paintMs !== null ? t("tabs.statPaint", { value: formatMs(session.paintMs) }) : null,
    session.loadMs !== null ? t("tabs.statLoad", { value: formatMs(session.loadMs) }) : null,
    secondsToday !== null ? t("tabs.statToday", { value: formatDuration(secondsToday, t) }) : null,
    active ? t("tabs.statShowing") : t("tabs.statIdle", { value: relativeAge(idleMs, locale) }),
  ].filter((part): part is string => part !== null);

  useEffect(() => {
    if (!lifted) return;
    const keepStill = (event: TouchEvent) => event.preventDefault();
    window.addEventListener("touchmove", keepStill, { passive: false });
    return () => window.removeEventListener("touchmove", keepStill);
  }, [lifted]);

  useEffect(
    () => () => {
      if (press.current) window.clearTimeout(press.current.timer);
    },
    [],
  );

  const targetFor = (dy: number) => {
    const height = rowRef.current?.offsetHeight ?? 1;
    return Math.min(Math.max(index + Math.round(dy / height), 0), count - 1);
  };

  const endPress = () => {
    if (press.current) window.clearTimeout(press.current.timer);
    press.current = null;
    setLifted(false);
    setOffset(0);
    onDragTarget(null);
  };

  const onPointerDown = (event: ReactPointerEvent<HTMLButtonElement>) => {
    if (event.button !== 0 || count < 2) return;
    const target = event.currentTarget;
    const pointerId = event.pointerId;
    const timer = window.setTimeout(() => {
      if (!press.current) return;
      press.current.armed = true;
      target.setPointerCapture(pointerId);
      setLifted(true);
    }, HOLD_MS);
    press.current = {
      pointerId,
      startX: event.clientX,
      startY: event.clientY,
      armed: false,
      timer,
    };
  };

  const onPointerMove = (event: ReactPointerEvent<HTMLButtonElement>) => {
    const current = press.current;
    if (!current || event.pointerId !== current.pointerId) return;
    const dy = event.clientY - current.startY;
    if (!current.armed) {
      if (Math.hypot(event.clientX - current.startX, dy) > HOLD_SLOP_PX) {
        window.clearTimeout(current.timer);
        press.current = null;
      }
      return;
    }
    setOffset(dy);
    onDragTarget(targetFor(dy));
  };

  const onPointerUp = (event: ReactPointerEvent<HTMLButtonElement>) => {
    const current = press.current;
    if (!current || event.pointerId !== current.pointerId) return;
    if (current.armed) {
      suppressClick.current = true;
      const to = targetFor(event.clientY - current.startY);
      if (to !== index) onMove(to);
    }
    endPress();
  };

  const onClick = () => {
    if (suppressClick.current) {
      suppressClick.current = false;
      return;
    }
    onOpen();
  };

  return (
    <div
      ref={rowRef}
      data-lifted={lifted ? "true" : undefined}
      style={lifted ? { transform: `translateY(${offset}px) scale(1.02)` } : undefined}
      className={`relative flex items-center transition-[transform,box-shadow] duration-150 ${
        lifted ? "z-10 rounded-xl bg-ink shadow-2xl shadow-black/50" : ""
      } ${dropMark === "before" ? "border-t-2 border-t-paper" : ""} ${
        dropMark === "after" ? "border-b-2 border-b-paper" : ""
      }`}
    >
      <button
        type="button"
        aria-current={active ? "page" : undefined}
        onClick={onClick}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={endPress}
        onContextMenu={(event) => event.preventDefault()}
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
        aria-label={t("folders.addToTitle", { name: title })}
        onClick={onAddToFolder}
        className="grid size-12 shrink-0 place-items-center text-paper/55 active:bg-paper/[0.06]"
      >
        <FolderIcon size={18} />
      </button>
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
