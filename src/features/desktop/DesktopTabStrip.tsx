import { selectQuickFavorites, useApp } from "../../app/store";
import type { Favorite } from "../../shared/ipc";
import { useT } from "../../i18n/useT";
import { displayHost, isFavoriteSite } from "../../shared/favorites";
import { PlayingBadge } from "../../shared/PlayingBadge";
import { PlusIcon } from "../../shared/icons";
import { useIconForUrl } from "../../shared/siteIcons";
import { findFavoriteSession, type Session } from "../web/sessions";
import { useDesktopTabStripActive, TAB_BAR_SIZE, TAB_SIDEBAR_SIZE } from "./tabLayout";
import { TITLE_BAR_SIZE, titleBarActive } from "./titleBar";
import { unreadCount } from "../../shared/unread";
import logoMark from "../../assets/logo-mark.svg";
import { useKeybindings } from "../keybindings/store";
function FavoritePill({
  favorite,
  favorites,
  live,
  active,
  unread,
  onOpen,
}: {
  favorite: Favorite;
  favorites: readonly Favorite[];
  live: Session | undefined;
  active: boolean;
  unread: number;
  onOpen: () => void;
}) {
  const icon = useIconForUrl(favorite.url, favorites);
  const name = favorite.name || displayHost(favorite.url);
  return (
    <button
      type="button"
      title={name}
      aria-label={name}
      aria-current={active ? "page" : undefined}
      onClick={onOpen}
      className="relative grid size-7 shrink-0 place-items-center rounded-xl text-sm font-semibold hover:bg-paper/10 aria-[current=page]:bg-accent/25"
    >
      {icon ? (
        <img src={icon} alt="" draggable={false} className="size-5 rounded-md object-contain" />
      ) : (
        name.slice(0, 1).toUpperCase()
      )}
      {live?.playing && <PlayingBadge />}
      {live && <span className="absolute bottom-0.5 size-1 rounded-full bg-accent" />}
      {unread > 0 && (
        <span className="absolute -end-1 -top-1 min-w-4 rounded-full bg-accent px-1 text-center text-[10px] leading-4 text-on-accent">
          {unread}
        </span>
      )}
    </button>
  );
}

function OpenSitePill({
  session,
  favorites,
  active,
  side,
  onOpen,
  onClose,
  onMove,
}: {
  session: Session;
  favorites: readonly Favorite[];
  active: boolean;
  side: boolean;
  onOpen: () => void;
  onClose: () => void;
  onMove: (id: string, target: string) => void;
}) {
  const t = useT();
  const url = session.url ?? session.openedUrl;
  const icon = useIconForUrl(url, favorites);
  const title = session.title?.trim() || displayHost(url);
  return (
    <div
      draggable
      onDragStart={(event) => event.dataTransfer.setData("text/openmedia-session", session.id)}
      onDragOver={(event) => event.preventDefault()}
      onDrop={(event) => {
        event.preventDefault();
        const id = event.dataTransfer.getData("text/openmedia-session");
        if (id && id !== session.id) onMove(id, session.id);
      }}
      className={`group relative flex min-w-0 shrink-0 items-center rounded-xl hover:bg-paper/10 ${
        side ? "size-7 justify-center" : "max-w-56"
      } ${active ? "bg-paper/[0.12]" : ""}`}
    >
      <button
        type="button"
        title={title}
        aria-label={title}
        aria-current={active ? "page" : undefined}
        onClick={onOpen}
        onAuxClick={(event) => {
          if (event.button === 1) onClose();
        }}
        className={`flex min-w-0 items-center rounded-xl text-start text-xs aria-[current=page]:text-accent ${
          side ? "size-7 justify-center" : "flex-1 gap-2 px-2 py-1.5"
        }`}
      >
        <span className="relative grid size-5 shrink-0 place-items-center rounded bg-paper/10 text-[10px] font-semibold">
          {icon ? (
            <img src={icon} alt="" className="size-4 rounded-sm object-contain" />
          ) : (
            title.slice(0, 1).toUpperCase()
          )}
          {session.playing && <PlayingBadge />}
        </span>
        {!side && <span className="min-w-0 truncate">{title}</span>}
      </button>
      <button
        type="button"
        aria-label={`${t("tabs.close")} ${title}`}
        onClick={onClose}
        className={
          side
            ? "absolute -end-1 -top-1 hidden size-4 place-items-center rounded-full bg-ink text-[10px] leading-none text-paper/70 hover:text-paper group-focus-within:grid group-hover:grid"
            : "grid size-5 shrink-0 place-items-center rounded-full text-paper/50 hover:bg-paper/10 hover:text-paper"
        }
      >
        ×
      </button>
    </div>
  );
}

/** Desktop-only navigation; the page rectangle is reserved by WebLayer. */
export function DesktopTabStrip() {
  const desktop = useApp((s) => s.desktop);
  const layout = useKeybindings((s) => s.tabLayout);
  const available = useDesktopTabStripActive(desktop, layout);
  const favorites = useApp(selectQuickFavorites);
  const sessions = useApp((s) => s.sessions);
  const activeId = useApp((s) => s.activeId);
  const blankTab = useApp((s) => s.blankTab);
  const openFavorite = useApp((s) => s.openFavorite);
  const openSession = useApp((s) => s.openSession);
  const closeSession = useApp((s) => s.closeSession);
  const openNewTab = useApp((s) => s.openNewTab);
  const openSheet = useApp((s) => s.openSheet);
  const t = useT();
  if (!available || layout === "off") return null;

  const side = layout === "side";
  const below = titleBarActive() ? TITLE_BAR_SIZE : 0;
  const style = side
    ? { width: TAB_SIDEBAR_SIZE, top: below, bottom: 0 }
    : { height: TAB_BAR_SIZE, width: "100vw", top: below };
  const shownSessions = sessions.filter((session) => {
    const url = session.url ?? session.openedUrl;
    return !isFavoriteSite(favorites, url);
  });

  return (
    <nav
      aria-label={t("tabs.title")}
      data-hit=""
      data-desktop-tab-strip={layout}
      className={`fixed z-20 flex gap-1 bg-ink p-1 text-paper shadow-lg ${
        side
          ? "left-0 flex-col border-r border-paper/10"
          : "inset-x-0 items-center border-b border-paper/10"
      }`}
      style={style}
    >
      <div
        role="group"
        aria-label={t("favorites.title")}
        className={`flex min-h-0 gap-0.5 rounded-xl bg-paper/[0.07] p-0.5 ${side ? "max-h-1/3 flex-col items-center overflow-y-auto" : "min-w-0 items-center overflow-x-auto"}`}
      >
        {favorites.map((favorite) => {
          const live = findFavoriteSession(
            sessions,
            favorite.url,
            null,
            favorite.separateSignIn ? favorite.id : undefined,
          );
          return (
            <FavoritePill
              key={favorite.id}
              favorite={favorite}
              live={live}
              favorites={favorites}
              active={live?.id === activeId && !blankTab}
              unread={live && live.id !== activeId && !favorite.lock ? unreadCount(live.title) : 0}
              onOpen={() => openFavorite(favorite)}
            />
          );
        })}
      </div>
      <div
        role="group"
        aria-label={t("tabs.open")}
        className={`flex min-h-0 min-w-0 gap-0.5 rounded-xl bg-paper/[0.07] p-0.5 ${side ? "flex-1 flex-col items-center overflow-y-auto" : "flex-1 items-center overflow-x-auto"}`}
      >
        {shownSessions.map((session) => (
          <OpenSitePill
            key={session.id}
            session={session}
            favorites={favorites}
            active={session.id === activeId && !blankTab}
            side={side}
            onOpen={() => openSession(session.id)}
            onClose={() => closeSession(session.id)}
            onMove={(id, target) => {
              const to = sessions.findIndex((entry) => entry.id === target);
              if (sessions.some((entry) => entry.id === id) && to >= 0)
                useApp.getState().moveSession(id, to);
            }}
          />
        ))}
        <button
          type="button"
          title={t("tabs.newTab")}
          aria-label={t("tabs.newTab")}
          onClick={openNewTab}
          className="grid size-7 shrink-0 place-items-center rounded-xl text-paper/70 hover:bg-paper/10 hover:text-paper"
        >
          <PlusIcon />
        </button>
      </div>
      <button
        type="button"
        aria-label={t("settings.title")}
        title={t("settings.title")}
        onClick={() => openSheet("settings")}
        className="grid size-7 shrink-0 place-items-center self-center rounded-lg text-2xl leading-none text-paper/70 hover:bg-paper/10 hover:text-paper"
      >
        ⚙
      </button>
      <button
        type="button"
        aria-label={t("commandBar.addressLabel")}
        title={t("commandBar.addressLabel")}
        onClick={() => openSheet("assistant")}
        className="grid size-7 shrink-0 place-items-center self-center rounded-lg hover:bg-paper/10"
      >
        <img src={logoMark} alt="" draggable={false} className="size-5" />
      </button>
    </nav>
  );
}
