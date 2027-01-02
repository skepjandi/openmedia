import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type PointerEvent,
  type ReactNode,
  type WheelEvent,
} from "react";
import {
  selectPage,
  selectQuickFavorites,
  selectQuickFolders,
  useApp,
  type DroppedPage,
} from "../../app/store";
import { playingByFavorite, unreadByFavorite } from "../web/unreadWatch";
import { sessionForFavorite, type Session } from "../web/sessions";
import { PlayingBadge } from "../../shared/PlayingBadge";
import { FolderPopup, type FolderMember } from "./FolderPopup";
import { orderedTabs } from "../tabs/tabs";
import { useT } from "../../i18n/useT";
import {
  QUICK_ACCESS_LIMIT,
  displayHost,
  folderIcon,
  folderKey,
  groupByFolder,
  quickAccess,
} from "../../shared/favorites";
import { siteView, type Favorite } from "../../shared/ipc";
import { withoutHiddenTools } from "./hiddenTools";
import { swallowRestOfTap } from "./restOfTap";
import { onTapClick } from "./tapClick";
import { ringTabs } from "./ringTabs";
import { DARK_MODE_DEFAULT, darkActiveFor } from "../../shared/darkMode";
import { siteOf } from "../../shared/site";
import { iconForUrl, useIconCache } from "../../shared/siteIcons";
import { VIDEO_CONTROLS_DEFAULT, effectiveVideo } from "../../shared/videoControls";
import { useInsets, useViewport } from "../../shared/viewport";
import {
  FAB_SIZE,
  BOOKMARK_SIZE,
  DIAL_RADIUS,
  FAVORITE_SIZE,
  HISTORY_SIZE,
  HOLD_SCALE,
  COLOR_PICKER_SIZE,
  REFERENCE_SIZE,
  DOWNLOADS_SIZE,
  CONTROLS_SIZE,
  DARK_MODE_SIZE,
  INCOGNITO_SIZE,
  PEEK_HEIGHT,
  PEEK_WIDTH,
  PROFILES_SIZE,
  SETTINGS_SIZE,
  STATS_SIZE,
  TABS_SIZE,
  TECH_DETECTOR_SIZE,
  COLLECTORS_SIZE,
  TOOL_STEP,
  TOUCHABLE_OPACITY,
  clampDragPosition,
  clampRotation,
  dialSlots,
  dialTargetAt,
  dialTurn,
  dialWindow,
  fabCenter,
  peekCenterY,
  pushedOffEdge,
  snapRotation,
  snapToolScroll,
  snapToEdge,
  toolArrows,
  toolScrollRange,
  toolPlan,
  toolLine,
  toolSlots,
  type DialItem,
  type DialSlot,
  type FanTarget,
  type Point,
} from "./geometry";
import {
  CARRY_HOLD_MS,
  DRAG_SLOP,
  HOLD_MS,
  carryHold,
  strayedFromPress,
  reduceGesture,
  type CarryHold,
  type GestureEffect,
  type GestureEvent,
  type GestureState,
} from "./gesture";
import { loadPosition, savePosition, type FabPosition } from "./position";
import { BiometricIcon } from "../incognito/BiometricIcon";
import {
  BookmarkIcon,
  BookmarkPlusIcon,
  ChevronLeftIcon,
  ChevronRightIcon,
  ColorPickerIcon,
  ReferenceIcon,
  DownloadIcon,
  CloseIcon,
  ReloadIcon,
  TechIcon,
  CollectorsIcon,
  HistoryIcon,
  IncognitoIcon,
  MoonIcon,
  SlidersIcon,
  StatsIcon,
  TabsIcon,
  VideoControlsIcon,
} from "../../shared/icons";
import { Glyph, isGlyph } from "../../shared/glyphs";
import { ProfileAvatar } from "../profiles/ProfileAvatar";
import { selectActiveProfile, shownProfile } from "../profiles/profiles";
import { useBackHandler } from "../back/useBackHandler";
import { useModalFocus } from "../../shared/useModalFocus";
import { isIos } from "../../shared/platform";
import logoMark from "../../assets/logo-mark.svg";
import { useDownloadsStore } from "../downloads/store";
import { setVideoPanel } from "../settings/videoPanel";
import { selectFabHidden, useKeybindings } from "../keybindings/store";
import { beginTileDrag } from "../tiling/dragStore";
import { useDesktopTabStripActive } from "../desktop/tabLayout";

const idle: GestureState = { phase: "idle" };

const monogram = (name: string) => name.trim().charAt(0).toUpperCase() || "·";

/** Closer to the button than this, a finger's angle round it is too jumpy to turn the dial with. */
const MIN_TURN_RADIUS = 40;
/** Minimum time between wheel notches, so a trackpad flick turns the dial a stop or two. */
const WHEEL_GAP_MS = 120;

/** The ring's sections, in the order they appear going round it. */
const QUICK = 0;
const OPEN = 1;
const REST = 2;
/** A finger this near the line of a column (sideways, in px) turns that column, not the ring. */
const COLUMN_BAND = 30;

/** What a finger turns: the ring of favorites, or the line of tool buttons. */
type Lane = "ring" | "tools";

function UnreadBadge({ count }: { count: number }) {
  return (
    <span
      aria-hidden="true"
      className="pointer-events-none absolute -end-1 -top-1 grid h-5 min-w-5 place-items-center rounded-full border-2 border-ink bg-accent px-1 text-[10px] leading-none font-semibold text-white"
    >
      {count > 99 ? "99+" : count}
    </span>
  );
}

/** A site that is running, as a dock shows it: a small dot under its icon. */
function OpenDot() {
  return (
    <span
      aria-hidden="true"
      className="pointer-events-none absolute -bottom-1.5 left-1/2 size-1.5 -translate-x-1/2 rounded-full bg-white shadow-[0_0_4px_rgb(0_0_0/0.6)]"
    />
  );
}

interface FanStyle extends CSSProperties {
  "--x": string;
  "--y": string;
  "--cx": string;
  "--cy": string;
  "--o": number;
  "--i": number;
  "--n": number;
}

/** What the dial lists for favorites: one on its own, or a folder standing for several. */
type FavoriteItem =
  | { kind: "slot"; index: number; live: boolean }
  | {
      kind: "folder";
      name: string;
      members: { favorite: Favorite; index: number }[];
      live: boolean;
    };

/** A button that is shown on the dial, whatever it does. */
interface Entry {
  /** Where it sits: on the ring of favorites, or in one of the two columns. */
  lane: Lane;
  target: FanTarget;
  size: number;
  section: number;
  label: string;
  content: ReactNode;
  /** The button is a switch that is on; it turns solid. */
  active?: boolean;
  pressed?: boolean;
  busy?: boolean;
  /** Ring-style highlight on hover (sites) rather than an accent border (tools). */
  site?: boolean;
  className?: string;
  /** Press and hold does something else; the ring shows it charging. Null for a plain button. */
  charging?: boolean;
}

/** What dragging a button out of the dial carries to the page. */
interface Carry {
  page: DroppedPage;
  label: string;
  icon?: string;
}

/** How far a press on a button moves before it can be a drag out of the dial. */
const CARRY_SLOP = 20;
/** The most a movement may stray from straight out of the dial and still be a drag out. */
const CARRY_COSINE = 0.5;

/**
 * Whether a finger that went down at `from` is now heading away from the dial's center, rather
 * than round it (which turns the dial) or back in.
 */
function headsOutward(from: Point, to: Point, center: Point, origin: Point): boolean {
  const moved = { x: to.x - from.x, y: to.y - from.y };
  const away = { x: center.x - origin.x, y: center.y - origin.y };
  const length = Math.hypot(moved.x, moved.y) * Math.hypot(away.x, away.y);
  if (Math.hypot(moved.x, moved.y) <= CARRY_SLOP || length === 0) return false;
  return (moved.x * away.x + moved.y * away.y) / length >= CARRY_COSINE;
}

const targetKey = (target: FanTarget) =>
  target.kind === "favorite"
    ? `favorite:${target.index}`
    : target.kind === "tab"
      ? `tab:${target.sessionId}`
      : target.kind === "folder"
        ? `folder:${folderKey(target.name) ?? target.name}`
        : target.kind;

const sameTarget = (a: FanTarget | null, b: FanTarget) =>
  a !== null && targetKey(a) === targetKey(b);

interface Hold {
  start: () => void;
  stop: () => void;
  /** True once the hold has fired; the click that follows the lift is then swallowed. */
  consumeHeld: () => boolean;
}

interface DialButtonProps {
  entry: Entry;
  slot: DialSlot;
  index: number;
  count: number;
  /** Where the floating button is: closed, every item sits on it. */
  origin: Point;
  fanOpen: boolean;
  hovered: boolean;
  turn: "drag" | "snap" | null;
  holdOf: (kind: FanTarget["kind"]) => Hold | null;
  onSpinStart: (event: PointerEvent<HTMLElement>, lane: Lane) => void;
  onSpinMove: (event: PointerEvent<HTMLElement>) => void;
  onSpinEnd: () => boolean;
  onWheel: (event: WheelEvent) => void;
  onActivate: (target: FanTarget, hold: Hold | null) => void;
  /** What a drag out of this button carries; null for a button that cannot be dragged. */
  carry: Carry | null;
  onCarry: (event: PointerEvent<HTMLElement>, carry: Carry) => void;
  /** The hold of a finger that slid onto this button from the floating button, for the same look. */
  slidHold: CarryHold;
  /** The dial was opened from the keyboard: its first button takes focus. */
  focusOnOpen: { current: boolean };
}

/** One button on the dial. It sits at its stop, follows a finger turning the dial, and fades out of the arc. */
function DialButton({
  entry,
  slot,
  index,
  count,
  origin,
  fanOpen,
  hovered,
  turn,
  holdOf,
  onSpinStart,
  onSpinMove,
  onSpinEnd,
  onWheel,
  onActivate,
  carry,
  onCarry,
  slidHold,
  focusOnOpen,
}: DialButtonProps) {
  const hold = holdOf(entry.target.kind);
  const press = useRef<{ point: Point; at: number; strayed: boolean } | null>(null);
  const armTimer = useRef(0);
  const [pressHold, setPressHold] = useState<CarryHold>("idle");
  const carryState = slidHold !== "idle" ? slidHold : pressHold;
  const endPress = () => {
    clearTimeout(armTimer.current);
    press.current = null;
    setPressHold("idle");
  };
  useEffect(() => () => clearTimeout(armTimer.current), []);
  const itemRef = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (fanOpen && index === 0 && focusOnOpen.current) itemRef.current?.focus();
  }, [fanOpen, index, focusOnOpen]);
  const faded = slot.opacity < TOUCHABLE_OPACITY;
  const style: FanStyle = {
    "--x": `${slot.center.x}px`,
    "--y": `${slot.center.y}px`,
    "--cx": `${origin.x}px`,
    "--cy": `${origin.y}px`,
    "--o": slot.opacity,
    "--i": Math.min(index, 8),
    "--n": Math.min(count, 9),
    width: entry.size,
    height: entry.size,
    margin: -entry.size / 2,
    touchAction: "none",
  };
  return (
    <button
      type="button"
      ref={itemRef}
      data-open={fanOpen}
      data-faded={faded}
      // A tool slid off the line is gone, not just unseen: the arrows bring it back.
      aria-hidden={(entry.lane === "tools" && faded) || undefined}
      data-turn={turn ?? undefined}
      data-active={entry.active}
      data-hold={hold ? (entry.charging ? "charging" : "idle") : undefined}
      data-carry={carry && carryState !== "idle" ? carryState : undefined}
      aria-label={entry.label}
      aria-pressed={entry.pressed}
      aria-busy={entry.busy}
      disabled={entry.busy}
      tabIndex={fanOpen && !faded ? 0 : -1}
      onPointerDown={(event) => {
        onSpinStart(event, entry.lane);
        hold?.start();
        if (!carry) return;
        press.current = {
          point: { x: event.clientX, y: event.clientY },
          at: Date.now(),
          strayed: false,
        };
        setPressHold(carryHold(0, false));
        clearTimeout(armTimer.current);
        armTimer.current = window.setTimeout(() => {
          const current = press.current;
          if (current && !current.strayed) setPressHold("armed");
        }, CARRY_HOLD_MS);
      }}
      onPointerMove={(event) => {
        const current = press.current;
        if (carry && current) {
          const here = { x: event.clientX, y: event.clientY };
          const held = carryHold(Date.now() - current.at, current.strayed);
          if (
            held === "charging" &&
            strayedFromPress(Math.hypot(here.x - current.point.x, here.y - current.point.y))
          ) {
            current.strayed = true;
            clearTimeout(armTimer.current);
            setPressHold("idle");
          } else if (held === "armed" && headsOutward(current.point, here, slot.center, origin)) {
            endPress();
            onCarry(event, carry);
            return;
          }
        }
        onSpinMove(event);
      }}
      onPointerUp={() => {
        endPress();
        hold?.stop();
        onSpinEnd();
      }}
      onPointerLeave={() => {
        endPress();
        hold?.stop();
      }}
      onPointerCancel={() => {
        endPress();
        hold?.stop();
        onSpinEnd();
      }}
      onWheel={onWheel}
      onContextMenu={(event) => event.preventDefault()}
      onClick={() => onActivate(entry.target, hold)}
      style={style}
      className={`fan-item fab-glass fixed z-20 grid place-items-center rounded-full ${
        hovered ? (entry.site ? "ring-2 ring-accent" : "border-accent!") : ""
      } ${hovered && !entry.site && !entry.active ? "text-(color:--color-accent)" : ""} ${entry.className ?? "text-white"}`}
    >
      {entry.content}
      {(hold || carry) && (
        <svg className="fab-ring" viewBox="0 0 64 64" aria-hidden="true">
          <circle cx="32" cy="32" r="31" pathLength="1" />
        </svg>
      )}
    </button>
  );
}

/**
 * The floating button. Tap: assistant. Drag: move, then snap to the nearer edge. Hold: open the
 * dial, a half circle of buttons round it: quick access first, then the sites that are open
 * (favorites and other tabs), then the favorites that are not. Slide onto one and lift, or lift
 * and tap. Turn the dial by dragging round the button, like a rotary phone, or with the wheel.
 */
function FloatingButton() {
  const compactFab = useKeybindings((s) => s.compactFab);
  const favorites = useApp(selectQuickFavorites);
  const folders = useApp(selectQuickFolders);
  const incognito = useApp((s) => s.incognito);
  const enterIncognito = useApp((s) => s.enterIncognito);
  const exitIncognito = useApp((s) => s.exitIncognito);
  const sheet = useApp((s) => s.sheet);
  const videoGeneral = useApp((s) => s.state?.videoControls ?? VIDEO_CONTROLS_DEFAULT);
  const videoSites = useApp((s) => s.state?.videoSites);
  const setSiteVideoControls = useApp((s) => s.setSiteVideoControls);
  const darkMode = useApp((s) => s.state?.darkMode ?? DARK_MODE_DEFAULT);
  const darkSites = useApp((s) => s.state?.darkSites);
  const savedFavorites = useApp((s) => s.state?.favorites);
  const page = useApp(selectPage);
  const pageUrl = page?.url ?? page?.openedUrl;
  const pageLoading = page?.loading ?? false;
  const pageSite = pageUrl ? siteOf(pageUrl) : null;
  const siteVideo = pageSite ? videoSites?.[pageSite] : undefined;
  const controlsOn = effectiveVideo(videoGeneral, siteVideo).panel;
  const darkOn = darkActiveFor(darkMode, darkSites ?? {}, pageSite);
  const setDarkMode = useApp((s) => s.setDarkMode);
  const setSiteDarkMode = useApp((s) => s.setSiteDarkMode);
  const openSiteSheet = useApp((s) => s.openSiteSheet);
  const colorPickerOn = useApp((s) => s.state?.colorPicker ?? false);
  const referenceOverlayOn = useApp((s) => s.state?.referenceOverlay ?? false);
  const techDetectorOn = useApp((s) => s.state?.techDetector ?? false);
  const collectorsOn = useApp((s) => s.state?.collectorsButton ?? false);
  const reloadButtonOn = useApp((s) => s.state?.reloadButton ?? false);
  const downloadsOn = useDownloadsStore((s) => s.settings?.button ?? true);
  const downloadsBadge = useDownloadsStore((s) => s.active + s.unseen);
  const startTechDetect = useApp((s) => s.startTechDetect);
  const startColorPick = useApp((s) => s.startColorPick);
  const pickReference = useApp((s) => s.pickReference);
  const openSheet = useApp((s) => s.openSheet);
  const openFavorite = useApp((s) => s.openFavorite);
  const openSession = useApp((s) => s.openSession);
  const bookmarks = useApp((s) => s.state?.bookmarks.items);
  const bookmarkedUrls = useMemo(
    () => new Set((bookmarks ?? []).map((bookmark) => bookmark.url)),
    [bookmarks],
  );
  const hasPage = useApp((s) => s.activeId !== null);
  const bookmarkButtonOn = useApp((s) => s.state?.bookmarkButton ?? false);
  const fanHidden = useApp((s) => s.state?.fanHidden);
  const saveBookmark = useApp((s) => s.saveBookmark);
  const removeBookmark = useApp((s) => s.removeBookmark);
  const [confirmRemove, setConfirmRemove] = useState(false);
  const openSettingsAt = useApp((s) => s.openSettingsAt);
  const onboardingOpen = useApp((s) => s.onboardingOpen);
  const setFabEdge = useApp((s) => s.setFabEdge);
  const activeProfile = useApp(selectActiveProfile);
  // Icons of sites that are open arrive after the fact; redraw when one does.
  useIconCache((cache) => cache.icons);
  const t = useT();
  const viewport = useViewport();
  const insets = useInsets();

  const [position, setPosition] = useState<FabPosition>(loadPosition);
  const [gesture, setGesture] = useState<GestureState>(idle);
  const [controlsCharging, setControlsCharging] = useState(false);
  const stopControlsHold = () => {
    clearTimeout(controlsHold.current);
    setControlsCharging(false);
  };
  const gestureRef = useRef<GestureState>(idle);
  const holdTimer = useRef(0);
  const pressedAt = useRef(0);
  const ignorePress = useRef(false);
  const controlsHold = useRef(0);
  const controlsHeld = useRef(false);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const openedFromKeyboard = useRef(false);
  const [darkCharging, setDarkCharging] = useState(false);
  const stopDarkHold = () => {
    clearTimeout(darkHold.current);
    setDarkCharging(false);
  };
  const darkHold = useRef(0);
  const [bookmarkCharging, setBookmarkCharging] = useState(false);
  const stopBookmarkHold = () => {
    clearTimeout(bookmarkHold.current);
    setBookmarkCharging(false);
  };
  const bookmarkHold = useRef(0);
  const bookmarkHeld = useRef(false);
  const darkHeld = useRef(false);
  /** How far the dial is turned, in item steps, and whether a finger is turning it now. */
  const [rotation, setRotation] = useState(0);
  const [toolScroll, setToolScroll] = useState(0);
  const [turn, setTurn] = useState<"drag" | "snap" | null>(null);
  const spin = useRef<{ lane: Lane; start: Point; value: number; moved: boolean } | null>(null);
  const spunClick = useRef(false);
  const lastWheel = useRef(0);
  /** The folder whose favorites are showing in a popup. */
  const [folderName, setFolderName] = useState<string | null>(null);

  const sessions = useApp((s) => s.sessions);
  const activeId = useApp((s) => s.activeId);
  const sites = useApp((s) => s.sites);
  const unread = useMemo(
    () => unreadByFavorite(sessions, quickAccess(favorites), activeId, sites),
    [sessions, favorites, activeId, sites],
  );
  const playing = useMemo(
    () => playingByFavorite(sessions, quickAccess(favorites), sites),
    [sessions, favorites, sites],
  );
  const labelled = (label: string, isPlaying: boolean | undefined) =>
    isPlaying ? `${label}. ${t("media.playing")}` : label;
  const anyUnread = unread.some((count) => count > 0);
  const resting = fabCenter(position.edge, position.yRatio * viewport.height, viewport, insets);

  // The ring lists quick access first (loose favorites, and folders as one item each), then the open sites that are not quick access, then every other
  // favorite. A folder is listed once, where its first favorite is, and holds every favorite filed
  // in it.
  const usable = Math.min(favorites.length, QUICK_ACCESS_LIMIT);
  const { quickItems, openTabs, restItems } = useMemo(() => {
    const taken = new Set<string>();
    const sessionOf = (favorite: Favorite) => {
      const session = sessionForFavorite(
        sessions,
        favorite.url,
        sites,
        favorite.separateSignIn ? favorite.id : undefined,
      );
      if (session) taken.add(session.id);
      return session !== undefined;
    };
    const itemOf = (entry: ReturnType<typeof groupByFolder<Favorite>>[number]): FavoriteItem =>
      entry.kind === "favorite"
        ? { kind: "slot", index: entry.index, live: sessionOf(entry.favorite) }
        : {
            kind: "folder",
            name: entry.name,
            members: entry.members,
            live: entry.members.map((member) => sessionOf(member.favorite)).some(Boolean),
          };
    const range = (from: number, to: number) =>
      Array.from({ length: Math.max(0, to - from) }, (_, k) => from + k);
    const quick = groupByFolder(favorites, range(0, usable)).map(itemOf);
    const listed = new Set(
      quick.flatMap((item) => (item.kind === "folder" ? [folderKey(item.name)] : [])),
    );
    const favoriteIds = new Set(
      favorites.flatMap((favorite) => {
        const session = sessionForFavorite(
          sessions,
          favorite.url,
          sites,
          favorite.separateSignIn ? favorite.id : undefined,
        );
        return session ? [session.id] : [];
      }),
    );
    const open = ringTabs(orderedTabs(sessions, activeId), taken, favoriteIds, bookmarkedUrls);
    // A favorite past quick access that is open is already among the open sites.
    const openIds = new Set(open.map((session) => session.id));
    const rest = groupByFolder(favorites, range(usable, favorites.length))
      .filter((entry) =>
        entry.kind === "folder"
          ? !listed.has(folderKey(entry.name))
          : !(() => {
              const session = sessionForFavorite(
                sessions,
                entry.favorite.url,
                sites,
                entry.favorite.separateSignIn ? entry.favorite.id : undefined,
              );
              return session !== undefined && openIds.has(session.id);
            })(),
      )
      .map(itemOf);
    return { quickItems: quick, openTabs: open, restItems: rest };
  }, [favorites, usable, sessions, sites, activeId, bookmarkedUrls]);

  const center: Point =
    gesture.phase === "dragging"
      ? document.documentElement.dataset.linux === "true"
        ? clampDragPosition(gesture.position, viewport)
        : gesture.position
      : resting;
  const fanOpen = gesture.phase === "fan";
  const hover = gesture.phase === "fan" ? gesture.hover : null;

  const desktop = useApp((s) => s.desktop);
  const fabSize = desktop && compactFab ? 44 : FAB_SIZE;
  const openFolder = useApp((s) => s.openFolder);
  /** The favorite, folder or open page a dial button stands for, which can be dragged onto the page. */
  const carryOf = (target: FanTarget): Carry | null => {
    if (!desktop) return null;
    if (target.kind === "folder")
      return { page: { kind: "folder", name: target.name }, label: target.name };
    if (target.kind === "tab") {
      const session = sessions.find((entry) => entry.id === target.sessionId);
      if (!session) return null;
      const url = session.url ?? session.openedUrl;
      return {
        page: { kind: "session", id: session.id },
        label: session.title?.trim() || displayHost(url),
        icon: iconForUrl(url, favorites),
      };
    }
    if (target.kind !== "favorite") return null;
    const favorite = favorites[target.index];
    return favorite
      ? { page: { kind: "favorite", favorite }, label: favorite.name, icon: favorite.icon }
      : null;
  };
  /**
   * The last favorite or tab the finger slid over, and since when it has rested there: sliding on
   * out of the dial carries it only once it was held for `CARRY_HOLD_MS`.
   */
  const lastHover = useRef<{ target: FanTarget; since: number } | null>(null);
  /** The hovered button whose hold has completed, for the lifted look. */
  const [liftedHover, setLiftedHover] = useState<string | null>(null);
  const hoverKey = hover && carryOf(hover) ? targetKey(hover) : null;
  useEffect(() => {
    if (hoverKey === null) return;
    const timer = window.setTimeout(() => setLiftedHover(hoverKey), CARRY_HOLD_MS);
    return () => {
      clearTimeout(timer);
      setLiftedHover(null);
    };
  }, [hoverKey]);

  const select = (target: FanTarget) => {
    if (target.kind === "settings") openSheet("settings");
    else if (target.kind === "profiles") openSheet("profiles");
    else if (target.kind === "history") openSheet("history");
    else if (target.kind === "tabs") openSheet("tabs");
    else if (target.kind === "stats") openSheet("stats");
    else if (target.kind === "incognito")
      void (incognito.active ? exitIncognito() : enterIncognito());
    else if (target.kind === "colorPicker") void startColorPick();
    else if (target.kind === "referenceOverlay") void pickReference();
    else if (target.kind === "techDetector") void startTechDetect();
    else if (target.kind === "collectors") openSheet("collectors");
    else if (target.kind === "downloads") openSheet("downloads");
    else if (target.kind === "bookmark") {
      if (canBookmark && bookmarked) setConfirmRemove(true);
      else if (canBookmark) void saveBookmark();
    } else if (target.kind === "reload") {
      if (pageLoading) void siteView.stop();
      else void siteView.reload();
    } else if (target.kind === "tab") openSession(target.sessionId);
    else if (target.kind === "folder") setFolderName(target.name);
    else if (target.kind === "darkMode") {
      if (pageSite) {
        void setSiteDarkMode(pageSite, { ...darkSites?.[pageSite], mode: darkOn ? "off" : "on" });
      } else void setDarkMode({ enabled: !darkOn });
    } else if (target.kind === "controls") {
      if (pageSite) void setSiteVideoControls(pageSite, { ...siteVideo, panel: !controlsOn });
      else setVideoPanel(!controlsOn);
    } else {
      const favorite = favorites[target.index];
      if (favorite) openFavorite(favorite);
    }
  };

  const favoriteEntry = (index: number, section: number, open: boolean): Entry => {
    const favorite = favorites[index];
    const name = favorite?.name ?? "";
    return {
      lane: "ring",
      target: { kind: "favorite", index },
      size: FAVORITE_SIZE,
      section,
      label: labelled(
        unread[index] > 0
          ? `${t("fab.openFavorite", { name })}. ${t("notify.newActivity")}`
          : t("fab.openFavorite", { name }),
        playing[index],
      ),
      site: true,
      className: "text-lg font-medium text-white",
      content: (
        <>
          {favorite?.icon ? (
            <img src={favorite.icon} alt="" draggable={false} className="size-7 rounded-md" />
          ) : (
            monogram(favorite.name)
          )}
          {(unread[index] ?? 0) > 0 && <UnreadBadge count={unread[index]} />}
          {playing[index] && <PlayingBadge />}
          {open && <OpenDot />}
        </>
      ),
    };
  };

  const folderEntry = (item: Extract<FavoriteItem, { kind: "folder" }>, section: number): Entry => {
    const unreadCount = item.members.reduce((sum, member) => sum + (unread[member.index] ?? 0), 0);
    const folderPlaying = item.members.some((member) => playing[member.index]);
    const icon = folderIcon(folders, item.name);
    return {
      lane: "ring",
      target: { kind: "folder", name: item.name },
      size: FAVORITE_SIZE,
      section,
      label: labelled(
        unreadCount > 0
          ? `${t("favorites.folderOpen", { name: item.name })}. ${t("notify.newActivity")}`
          : t("favorites.folderOpen", { name: item.name }),
        folderPlaying,
      ),
      site: true,
      className: "text-white",
      content: (
        <>
          {isGlyph(icon) ? (
            <Glyph name={icon} size={24} />
          ) : (
            <span className="fan-folder grid grid-cols-2 gap-0.5">
              {item.members.slice(0, 4).map(({ favorite }) =>
                favorite.icon ? (
                  <img
                    key={favorite.id}
                    src={favorite.icon}
                    alt=""
                    draggable={false}
                    className="size-[18px] rounded-[5px]"
                  />
                ) : (
                  <span
                    key={favorite.id}
                    className="grid size-[18px] place-items-center rounded-[5px] bg-white/25 text-[10px] leading-none font-semibold"
                  >
                    {monogram(favorite.name)}
                  </span>
                ),
              )}
            </span>
          )}
          {unreadCount > 0 && <UnreadBadge count={unreadCount} />}
          {folderPlaying && <PlayingBadge />}
          {item.live && <OpenDot />}
        </>
      ),
    };
  };

  const itemEntry = (item: FavoriteItem, section: number): Entry =>
    item.kind === "slot"
      ? favoriteEntry(item.index, section, item.live)
      : folderEntry(item, section);

  const tabEntry = (session: Session): Entry => {
    const url = session.url ?? session.openedUrl;
    const name = session.title?.trim() || displayHost(url);
    const icon = iconForUrl(url, favorites);
    return {
      lane: "ring",
      target: { kind: "tab", sessionId: session.id },
      size: FAVORITE_SIZE,
      section: OPEN,
      label: labelled(t("fab.openFavorite", { name }), session.playing),
      site: true,
      className: "text-lg font-medium text-white",
      content: (
        <>
          {icon ? (
            <img src={icon} alt="" draggable={false} className="size-7 rounded-md" />
          ) : (
            monogram(displayHost(url))
          )}
          {session.playing && <PlayingBadge />}
          <OpenDot />
        </>
      ),
    };
  };

  const tool = (
    kind:
      | "history"
      | "tabs"
      | "stats"
      | "profiles"
      | "settings"
      | "colorPicker"
      | "referenceOverlay"
      | "techDetector"
      | "collectors"
      | "downloads"
      | "reload"
      | "bookmark",
    size: number,
    label: string,
    content: ReactNode,
  ): Entry => ({ lane: "tools", target: { kind }, size, section: QUICK, label, content });

  // Tap saves the page being shown; hold opens Settings > Sites, where the bookmark is managed.
  // Free for everyone. On a site that is already a favorite, while incognito, or with no page
  // open there is nothing to save: the button stays, for the hold only. Settings can remove it.
  const canBookmark =
    !incognito.active &&
    hasPage &&
    !(pageSite && (savedFavorites ?? []).some((favorite) => siteOf(favorite.url) === pageSite));
  const bookmarked = canBookmark && !!pageUrl && bookmarkedUrls.has(pageUrl);
  const bookmarkTool: Entry = {
    ...tool(
      "bookmark",
      BOOKMARK_SIZE,
      canBookmark ? t("fab.saveBookmark") : t("bookmark.title"),
      canBookmark && !bookmarked ? <BookmarkPlusIcon /> : <BookmarkIcon filled={bookmarked} />,
    ),
    charging: bookmarkCharging,
  };

  // Top to bottom, as the page column reads; a column running upward from the button lists the
  // other way round. Settings is not in it: it has its own place on the line.
  const pageTop: Entry[] = withoutHiddenTools(
    [
      tool("stats", STATS_SIZE, t("fab.usage"), <StatsIcon />),
      tool("tabs", TABS_SIZE, t("fab.tabs"), <TabsIcon />),
      ...(bookmarkButtonOn ? [bookmarkTool] : []),
      tool("history", HISTORY_SIZE, t("fab.history"), <HistoryIcon />),
      tool(
        "profiles",
        PROFILES_SIZE,
        activeProfile
          ? t("fab.profilesActive", { name: shownProfile(activeProfile, t).name })
          : t("fab.profiles"),
        <ProfileAvatar profile={activeProfile} size={20} />,
      ),
    ],
    fanHidden,
  );
  const switchTools: Entry[] = withoutHiddenTools(
    [
      {
        lane: "tools",
        target: { kind: "incognito" },
        size: INCOGNITO_SIZE,
        section: QUICK,
        label: t(incognito.active ? "fab.leaveIncognito" : "fab.incognito"),
        active: incognito.active,
        pressed: incognito.active,
        busy: incognito.busy,
        className: `${incognito.active ? "" : "text-white"} ${incognito.busy ? "animate-pulse" : ""}`,
        content: (
          <>
            <IncognitoIcon active={incognito.active} />
            {!incognito.active && (
              <span className="absolute -end-1.5 -top-1.5 z-10 grid size-5 place-items-center rounded-full border border-white/70 bg-black/80 text-white">
                <BiometricIcon size={12} />
              </span>
            )}
          </>
        ),
      },
      {
        lane: "tools",
        target: { kind: "controls" },
        size: CONTROLS_SIZE,
        section: QUICK,
        label: t("fab.videoControls"),
        active: controlsOn,
        pressed: controlsOn,
        content: <VideoControlsIcon on={controlsOn} />,
        charging: controlsCharging,
      },
      {
        lane: "tools",
        target: { kind: "darkMode" },
        size: DARK_MODE_SIZE,
        section: QUICK,
        label: t(pageSite ? "fab.darkModeSite" : "fab.darkMode"),
        active: darkOn,
        pressed: darkOn,
        content: <MoonIcon on={darkOn} />,
        charging: darkCharging,
      },
      ...(colorPickerOn
        ? [tool("colorPicker", COLOR_PICKER_SIZE, t("fab.colorPicker"), <ColorPickerIcon />)]
        : []),
      ...(techDetectorOn
        ? [tool("techDetector", TECH_DETECTOR_SIZE, t("fab.techDetector"), <TechIcon />)]
        : []),
      ...(desktop && referenceOverlayOn
        ? [tool("referenceOverlay", REFERENCE_SIZE, t("fab.referenceOverlay"), <ReferenceIcon />)]
        : []),
      ...(reloadButtonOn && pageUrl
        ? [
            tool(
              "reload",
              CONTROLS_SIZE,
              t(pageLoading ? "web.stop" : "commandBar.reload"),
              pageLoading ? <CloseIcon /> : <ReloadIcon />,
            ),
          ]
        : []),
      ...(downloadsOn
        ? [
            tool(
              "downloads",
              DOWNLOADS_SIZE,
              t("fab.downloads"),
              <>
                <DownloadIcon />
                {downloadsBadge > 0 && (
                  <span
                    aria-hidden="true"
                    className="absolute -end-1 -top-1 grid min-w-4 place-items-center rounded-full bg-accent px-1 text-[10px] leading-4 font-semibold text-on-accent"
                  >
                    {downloadsBadge}
                  </span>
                )}
              </>,
            ),
          ]
        : []),
    ],
    fanHidden,
  );
  const ringEntries: Entry[] = [
    ...quickItems.map((item) => itemEntry(item, QUICK)),
    ...openTabs.map(tabEntry),
    ...restItems.map((item) => itemEntry(item, REST)),
  ];

  const dialItems: DialItem[] = ringEntries.map(({ target, size, section }) => ({
    target,
    size,
    section,
  }));
  const arc = dialWindow(resting, position.edge, viewport, insets);
  const turned = clampRotation(rotation, dialItems, arc);
  const ringSlots = dialSlots(resting, position.edge, viewport, insets, dialItems, turned);
  // One vertical line through the button. Top to bottom, the page buttons are below it and the
  // switches above (or the other way round, where there is more room above), as before.
  const plan = toolPlan(resting, viewport, insets);
  const collectorsTop: Entry[] = withoutHiddenTools(
    collectorsOn
      ? [tool("collectors", COLLECTORS_SIZE, t("fab.collectors"), <CollectorsIcon />)]
      : [],
    fanHidden,
  );
  const { above, below } = toolLine(plan, {
    collectors: collectorsTop,
    switches: switchTools,
    page: pageTop,
  });
  const lineItems = [...above, ...below];
  const settingsTool = tool("settings", SETTINGS_SIZE, t("fab.settings"), <SlidersIcon />);
  const scrollRange = toolScrollRange(
    resting,
    viewport,
    insets,
    lineItems.length,
    above.length,
    plan,
  );
  const scrolled = Math.min(Math.max(toolScroll, scrollRange.min), scrollRange.max);
  const lineSlots = toolSlots(resting, viewport, insets, lineItems, above.length, plan, scrolled);
  const settingsSlot: DialSlot = {
    target: settingsTool.target,
    size: settingsTool.size,
    center: { x: resting.x, y: resting.y + plan.settings },
    opacity: 1,
  };
  const entries = [...ringEntries, ...above, settingsTool, ...below];
  const slots = [
    ...ringSlots,
    ...lineSlots.slice(0, above.length),
    settingsSlot,
    ...lineSlots.slice(above.length),
  ];
  const arrows = fanOpen ? toolArrows(resting, viewport, insets, lineSlots, plan) : [];

  const folderMembers: FolderMember[] =
    folderName === null
      ? []
      : (
          groupByFolder(favorites).flatMap((entry) =>
            entry.kind === "folder" && folderKey(entry.name) === folderKey(folderName)
              ? [entry.members]
              : [],
          )[0] ?? []
        ).map(({ favorite, index }) => ({
          favorite,
          index,
          live:
            sessionForFavorite(
              sessions,
              favorite.url,
              sites,
              favorite.separateSignIn ? favorite.id : undefined,
            ) !== undefined,
          playing: playing[index] ?? false,
          unread: unread[index] ?? 0,
        }));

  const moveTo = (stored: FabPosition) => {
    setPosition(stored);
    savePosition(stored);
    setFabEdge(stored.edge);
  };

  const apply = (effect: GestureEffect) => {
    switch (effect.type) {
      case "tap": {
        const open = () => openSheet("assistant");
        if (isIos() && triggerRef.current) onTapClick(triggerRef.current, open);
        else open();
        break;
      }
      case "snap": {
        const pushed = pushedOffEdge(effect.drop, viewport);
        const next = pushed
          ? { edge: pushed, y: peekCenterY(effect.drop.y, viewport, insets) }
          : snapToEdge(effect.drop, viewport, insets);
        moveTo({ edge: next.edge, yRatio: next.y / viewport.height, hidden: pushed !== null });
        break;
      }
      case "select":
        select(effect.target);
        break;
      case "openFan":
        setRotation(0);
        setToolScroll(0);
        setTurn(null);
        break;
      case "closeFan":
        break;
    }
  };

  const dispatch = (event: GestureEvent) => {
    const step = reduceGesture(gestureRef.current, event);
    gestureRef.current = step.state;
    setGesture(step.state);
    step.effects.forEach(apply);
  };
  useBackHandler(fanOpen, () => dispatch({ type: "dismiss" }));
  useBackHandler(confirmRemove, () => setConfirmRemove(false));
  useEffect(() => {
    if (fanOpen || !openedFromKeyboard.current) return;
    openedFromKeyboard.current = false;
    triggerRef.current?.focus();
  }, [fanOpen]);

  const pointOf = (event: PointerEvent | WheelEvent): Point => ({
    x: event.clientX,
    y: event.clientY,
  });
  const hitAt = (point: Point) =>
    gestureRef.current.phase === "fan" ? dialTargetAt(point, slots) : null;

  // Turning the dial: a finger dragging round the button moves the items with it.
  /** What a finger at `point` turns: the line when it is on it, else the ring. */
  const laneAt = (point: Point): Lane =>
    Math.abs(point.x - resting.x) <= COLUMN_BAND && Math.abs(point.y - resting.y) >= MIN_TURN_RADIUS
      ? "tools"
      : "ring";
  const valueOf = (lane: Lane) => (lane === "ring" ? turned : scrolled);
  const beginSpin = (event: PointerEvent<HTMLElement>, lane?: Lane) => {
    const start = pointOf(event);
    const chosen = lane ?? laneAt(start);
    spin.current =
      Math.hypot(start.x - resting.x, start.y - resting.y) < MIN_TURN_RADIUS
        ? null
        : { lane: chosen, start, value: valueOf(chosen), moved: false };
    try {
      event.currentTarget.setPointerCapture(event.pointerId);
    } catch {
      // capture is best-effort: the pointer may already be gone
    }
  };
  const moveSpin = (event: PointerEvent<HTMLElement>) => {
    const current = spin.current;
    if (!current) return;
    const point = pointOf(event);
    if (!current.moved) {
      if (Math.hypot(point.x - current.start.x, point.y - current.start.y) <= DRAG_SLOP) return;
      current.moved = true;
      stopControlsHold();
      stopDarkHold();
      stopBookmarkHold();
      setTurn("drag");
    }
    if (current.lane === "tools") {
      // The buttons follow the finger along the line.
      const slid = (point.y - current.start.y) / TOOL_STEP;
      setToolScroll(Math.min(Math.max(current.value + slid, scrollRange.min), scrollRange.max));
      return;
    }
    if (Math.hypot(point.x - resting.x, point.y - resting.y) < MIN_TURN_RADIUS) return;
    setRotation(
      clampRotation(
        current.value + dialTurn(resting, position.edge, current.start, point),
        dialItems,
        arc,
      ),
    );
  };
  /** Lets go of the dial or a column. True when it was moved, so the lift is not also a tap. */
  const endSpin = () => {
    const current = spin.current;
    spin.current = null;
    if (!current?.moved) return false;
    spunClick.current = true;
    window.setTimeout(() => (spunClick.current = false), 60);
    setTurn("snap");
    if (current.lane === "ring") setRotation(snapRotation(turned, dialItems, arc));
    else setToolScroll(snapToolScroll(scrolled, scrollRange));
    return true;
  };
  const onWheel = (event: WheelEvent) => {
    if (
      !fanOpen ||
      Math.abs(event.deltaY) < 4 ||
      event.timeStamp - lastWheel.current < WHEEL_GAP_MS
    )
      return;
    lastWheel.current = event.timeStamp;
    setTurn("snap");
    const lane = laneAt(pointOf(event));
    if (lane === "ring") {
      setRotation(snapRotation(turned + Math.sign(event.deltaY), dialItems, arc));
      return;
    }
    setToolScroll(snapToolScroll(scrolled + Math.sign(event.deltaY), scrollRange));
  };

  const onPointerDown = (event: PointerEvent<HTMLButtonElement>) => {
    try {
      event.currentTarget.setPointerCapture(event.pointerId);
    } catch {
      // capture is best-effort: the pointer may already be gone
    }
    if (gestureRef.current.phase === "fan") {
      ignorePress.current = true;
      dispatch({ type: "dismiss" });
      return;
    }
    dispatch({ type: "down", point: pointOf(event) });
    pressedAt.current = event.timeStamp;
    holdTimer.current = window.setTimeout(() => dispatch({ type: "holdElapsed" }), HOLD_MS);
  };

  /** A button of the dial is dragged out of it: the page it stands for goes with the pointer. */
  const startCarry = (event: PointerEvent<HTMLElement>, carry: Carry) => {
    spin.current = null;
    setTurn(null);
    beginTileDrag(event, carry.page, carry.label, carry.icon);
    dispatch({ type: "dismiss" });
  };

  const onPointerMove = (event: PointerEvent<HTMLButtonElement>) => {
    if (ignorePress.current) return;
    const point = pointOf(event);
    if (gestureRef.current.phase === "dragging") clearTimeout(holdTimer.current);
    if (gestureRef.current.phase !== "fan") lastHover.current = null;
    const hit = hitAt(point);
    if (hit && !sameTarget(lastHover.current?.target ?? null, hit))
      lastHover.current = { target: hit, since: event.timeStamp };
    // A finger that slid onto a favorite, rested there, and on past the dial takes it with it.
    const held = lastHover.current;
    if (
      gestureRef.current.phase === "fan" &&
      !hit &&
      held &&
      carryHold(event.timeStamp - held.since, false) === "armed" &&
      Math.hypot(point.x - resting.x, point.y - resting.y) > DIAL_RADIUS + FAVORITE_SIZE
    ) {
      const carry = carryOf(held.target);
      if (carry) {
        lastHover.current = null;
        startCarry(event, carry);
        return;
      }
    }
    dispatch({ type: "move", point, hit });
  };

  const onPointerUp = (event: PointerEvent<HTMLButtonElement>) => {
    clearTimeout(holdTimer.current);
    if (event.pointerType !== "mouse") swallowRestOfTap(event.currentTarget);
    if (ignorePress.current) {
      ignorePress.current = false;
      return;
    }
    // A busy app (one that just started) runs the timer late, after the finger is up: the touch's own
    // times still tell a hold from a tap.
    if (gestureRef.current.phase === "pressing" && event.timeStamp - pressedAt.current >= HOLD_MS)
      dispatch({ type: "holdElapsed" });
    const point = pointOf(event);
    dispatch({ type: "up", point, hit: hitAt(point) });
  };

  const onPointerCancel = () => {
    clearTimeout(holdTimer.current);
    ignorePress.current = false;
    dispatch({ type: "dismiss" });
  };

  // A collector dashboard keeps the button: it opens that dashboard's chat.
  const onDashboard = sheet === "collector-dashboard";
  const hidden = (sheet !== "none" && !onDashboard) || onboardingOpen;
  const tucked = position.hidden;
  // Not on screen either way, so out of reach of Tab and screen readers too.
  const away = hidden || tucked;
  const pushing =
    gesture.phase === "dragging" && pushedOffEdge(gesture.position, viewport) !== null;
  const tuckShift = position.edge === "left" ? -FAB_SIZE : FAB_SIZE;
  const PeekIcon = position.edge === "left" ? ChevronRightIcon : ChevronLeftIcon;
  const holdState = gesture.phase === "pressing" ? "charging" : fanOpen ? "open" : "idle";
  const enlarged = gesture.phase === "pressing" || fanOpen;

  /** What pressing and holding a button does, for the three that have it. */
  const holdOf = (kind: FanTarget["kind"]) => {
    if (kind === "controls") {
      return {
        start: () => {
          controlsHeld.current = false;
          setControlsCharging(true);
          controlsHold.current = window.setTimeout(() => {
            controlsHeld.current = true;
            setControlsCharging(false);
            openSheet("video-controls");
            dispatch({ type: "dismiss" });
          }, HOLD_MS);
        },
        stop: stopControlsHold,
        consumeHeld: () => {
          const was = controlsHeld.current;
          controlsHeld.current = false;
          return was;
        },
      };
    }
    if (kind === "darkMode") {
      return {
        start: () => {
          darkHeld.current = false;
          setDarkCharging(true);
          darkHold.current = window.setTimeout(() => {
            darkHeld.current = true;
            setDarkCharging(false);
            const own = pageSite ? quickAccess(savedFavorites ?? []) : [];
            const match = own.find((favorite) => siteOf(favorite.url) === pageSite);
            if (pageSite && match && !incognito.active)
              openSiteSheet("site-dark-mode", pageSite, match.name);
            else openSheet("dark-mode");
            dispatch({ type: "dismiss" });
          }, HOLD_MS);
        },
        stop: stopDarkHold,
        consumeHeld: () => {
          const was = darkHeld.current;
          darkHeld.current = false;
          return was;
        },
      };
    }
    if (kind === "bookmark") {
      return {
        start: () => {
          bookmarkHeld.current = false;
          setBookmarkCharging(true);
          bookmarkHold.current = window.setTimeout(() => {
            bookmarkHeld.current = true;
            setBookmarkCharging(false);
            openSettingsAt("sites");
            dispatch({ type: "dismiss" });
          }, HOLD_MS);
        },
        stop: stopBookmarkHold,
        consumeHeld: () => {
          const was = bookmarkHeld.current;
          bookmarkHeld.current = false;
          return was;
        },
      };
    }
    return null;
  };

  /** A lift on a button: selects it, unless the finger had just turned the dial or held it. */
  const activate = (target: FanTarget, hold: Hold | null) => {
    if (spunClick.current) {
      spunClick.current = false;
      return;
    }
    if (hold?.consumeHeld()) return;
    select(target);
    dispatch({ type: "dismiss" });
  };

  return (
    // A dashboard page is a full-screen layer; the button and its dial sit above it as one unit.
    <div className="relative" style={onDashboard ? { zIndex: 55 } : undefined}>
      <div
        data-hit={fanOpen ? "" : undefined}
        onPointerDown={(event) => beginSpin(event)}
        onPointerMove={moveSpin}
        onPointerUp={() => {
          if (!endSpin()) dispatch({ type: "dismiss" });
        }}
        onPointerCancel={() => void endSpin()}
        onWheel={onWheel}
        style={{ touchAction: "none" }}
        className={`fan-scrim fixed inset-0 bg-black/45 transition-opacity duration-200 ${
          fanOpen ? "opacity-100" : "pointer-events-none opacity-0"
        }`}
      />

      {entries.map((entry, index) => (
        <DialButton
          key={targetKey(entry.target)}
          entry={entry}
          slot={slots[index]}
          index={index}
          count={entries.length}
          origin={center}
          fanOpen={fanOpen}
          focusOnOpen={openedFromKeyboard}
          hovered={sameTarget(hover, entry.target)}
          turn={turn}
          holdOf={holdOf}
          onSpinStart={beginSpin}
          onSpinMove={moveSpin}
          onSpinEnd={endSpin}
          onWheel={onWheel}
          onActivate={activate}
          carry={carryOf(entry.target)}
          onCarry={startCarry}
          slidHold={
            liftedHover === targetKey(entry.target) && sameTarget(hover, entry.target)
              ? "armed"
              : "idle"
          }
        />
      ))}

      {arrows.map((arrow) => (
        <button
          key={arrow.side}
          type="button"
          data-hit=""
          aria-label={t(arrow.side === "up" ? "fab.moreAbove" : "fab.moreBelow")}
          onClick={() => {
            setTurn("snap");
            setToolScroll(snapToolScroll(scrolled + arrow.step, scrollRange));
          }}
          onWheel={onWheel}
          style={{ left: arrow.center.x, top: arrow.center.y }}
          className="fixed z-20 grid h-[22px] w-11 -translate-x-1/2 -translate-y-1/2 place-items-center text-white drop-shadow"
        >
          <span className={arrow.side === "up" ? "-rotate-90" : "rotate-90"}>
            <ChevronRightIcon size={18} />
          </span>
        </button>
      ))}

      {folderName !== null && folderMembers.length > 0 && !hidden && (
        <FolderPopup
          name={folderName}
          icon={folderIcon(folders, folderName)}
          members={folderMembers}
          onClose={() => setFolderName(null)}
          onOpenAll={
            desktop
              ? () => {
                  openFolder(folderName);
                  setFolderName(null);
                }
              : undefined
          }
          onCarry={
            desktop
              ? (member, event) => {
                  setFolderName(null);
                  beginTileDrag(
                    event,
                    { kind: "favorite", favorite: member.favorite },
                    member.favorite.name,
                    member.favorite.icon,
                  );
                }
              : undefined
          }
          onPick={(member) => {
            setFolderName(null);
            openFavorite(member.favorite);
          }}
        />
      )}

      {tucked && !hidden && (
        <button
          type="button"
          data-hit=""
          aria-label={t("fab.show")}
          onClick={() => moveTo({ ...position, hidden: false })}
          style={{
            top: peekCenterY(position.yRatio * viewport.height, viewport, insets) - PEEK_HEIGHT / 2,
            width: PEEK_WIDTH,
            height: PEEK_HEIGHT,
          }}
          className={`fab-peek fab-glass fixed z-30 grid place-items-center text-white ${
            position.edge === "left"
              ? "left-[var(--safe-left)] rounded-r-full"
              : "right-[var(--safe-right)] rounded-l-full"
          }`}
          data-edge={position.edge}
        >
          <PeekIcon size={18} />
        </button>
      )}

      <button
        type="button"
        data-hit={away ? undefined : "fab"}
        data-hold={holdState}
        tabIndex={away ? -1 : undefined}
        aria-hidden={away || undefined}
        aria-label={t("fab.assistant")}
        aria-expanded={fanOpen}
        onKeyDown={(event) => {
          if (event.key === "Escape") {
            if (!fanOpen) return;
            event.preventDefault();
            dispatch({ type: "dismiss" });
            return;
          }
          if (event.key !== "Enter" && event.key !== " ") return;
          event.preventDefault();
          if (fanOpen) dispatch({ type: "dismiss" });
          else if (gestureRef.current.phase === "idle") {
            openedFromKeyboard.current = true;
            dispatch({ type: "keyOpen" });
          }
        }}
        ref={triggerRef}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerCancel}
        onContextMenu={(event) => event.preventDefault()}
        style={{
          width: fabSize,
          height: fabSize,
          transform: `translate(${center.x - fabSize / 2 + (tucked ? tuckShift : 0)}px, ${center.y - fabSize / 2}px)${
            enlarged ? ` scale(${HOLD_SCALE})` : ""
          }`,
          opacity: pushing ? 0.45 : tucked ? 0 : undefined,
          transition:
            gesture.phase === "dragging"
              ? "none"
              : "transform 320ms var(--ease-spring), opacity 200ms",
          touchAction: "none",
        }}
        className={`fab fixed top-0 left-0 z-30 grid place-items-center rounded-full ${away ? "pointer-events-none" : ""} ${hidden ? "opacity-0" : ""}`}
      >
        <img
          src={logoMark}
          alt=""
          draggable={false}
          style={compactFab && desktop ? { width: 28, height: 28 } : undefined}
          className="fab-logo size-10"
        />
        {anyUnread && !fanOpen && (
          <span
            aria-hidden="true"
            className="pointer-events-none absolute -end-0.5 -top-0.5 z-10 size-3.5 rounded-full border-2 border-ink bg-accent"
          />
        )}
        {incognito.active && (
          <span
            aria-hidden="true"
            className="incognito-badge absolute -bottom-1 -end-1 z-10 grid size-6 place-items-center rounded-full border border-white/70 bg-black/80 text-white"
          >
            <IncognitoIcon active size={14} />
          </span>
        )}
        <svg className="fab-ring" viewBox="0 0 64 64" aria-hidden="true">
          <circle cx="32" cy="32" r="31" pathLength="1" />
        </svg>
      </button>
      {confirmRemove && (
        <RemoveConfirm
          onCancel={() => setConfirmRemove(false)}
          onConfirm={() => {
            setConfirmRemove(false);
            if (pageUrl) void removeBookmark(pageUrl);
          }}
        />
      )}
    </div>
  );
}

function RemoveConfirm({ onCancel, onConfirm }: { onCancel: () => void; onConfirm: () => void }) {
  const t = useT();
  const overlay = useRef<HTMLDivElement>(null);
  useModalFocus(overlay);
  return (
    <div
      ref={overlay}
      data-hit=""
      onPointerDown={onCancel}
      className="fixed inset-0 z-[90] bg-black/40"
    >
      <div
        role="alertdialog"
        aria-modal="true"
        aria-label={t("bookmark.removeConfirm")}
        onPointerDown={(event) => event.stopPropagation()}
        className="glass absolute inset-x-safe top-[18vh] mx-auto flex max-w-md flex-col gap-4 rounded-2xl p-5 text-paper shadow-2xl"
      >
        <p className="text-base font-semibold">{t("bookmark.removeConfirm")}</p>
        <div className="flex justify-end gap-2">
          <button
            type="button"
            onClick={onCancel}
            className="min-h-11 rounded-full border border-hair px-4 py-2 text-sm font-medium text-paper/85"
          >
            {t("common.cancel")}
          </button>
          <button
            type="button"
            onClick={onConfirm}
            className="min-h-11 rounded-full bg-danger/15 px-5 py-2 text-sm font-semibold text-danger"
          >
            {t("common.remove")}
          </button>
        </div>
      </div>
    </div>
  );
}

/**
 * The floating button stays available on desktop unless the reader has hidden it or an eligible
 * desktop tab strip replaces it.
 */
export function Fab() {
  const desktop = useApp((s) => s.desktop);
  const tabLayout = useKeybindings((s) => s.tabLayout);
  const stripActive = useDesktopTabStripActive(desktop, tabLayout);
  const hidden = useKeybindings(selectFabHidden);
  if (desktop && (hidden || stripActive)) return null;
  return <FloatingButton />;
}
