import { useAutoClearActivity } from "./autoClear";
import { lazy, Suspense, useEffect, useState } from "react";
import { getCurrent, onOpenUrl } from "@tauri-apps/plugin-deep-link";
import { AssistantDock } from "../features/ai/AssistantDock";
import { ChatsSheet } from "../features/ai/ChatsSheet";
import { TechPanel } from "../features/techdetect/TechPanel";
import { ColorPickBar } from "../features/colorpick/ColorPickBar";
import { ReferenceBar } from "../features/reference/ReferenceBar";
import { PickerBar } from "../features/picker/PickerBar";
import { CommandPalette } from "../features/keybindings/CommandPalette";
import { FindBar } from "../features/find/FindBar";
import { AuditPanel } from "../features/audit/AuditPanel";
import { BackButton } from "../features/back/BackButton";
import { ConfirmHost } from "../features/confirm/ConfirmHost";
import { Fab } from "../features/fab/Fab";
import { CommandBar } from "../features/sheet/CommandBar";
import { HistorySheet } from "../features/history/HistorySheet";
import { FavoritesSheet } from "../features/tabs/FavoritesSheet";
import { SaveFolderDialog } from "../features/tiling/SaveFolderDialog";
import { TabsSheet } from "../features/tabs/TabsSheet";
import { startUsageTracking } from "../features/stats/tracker";
import { UsageGuard } from "../features/stats/UsageGuard";
import { PageBackdrop } from "../features/web/PageBackdrop";
import { WebLayer } from "../features/web/WebLayer";
import { DesktopTabStrip } from "../features/desktop/DesktopTabStrip";
import { DesktopTitleBar } from "../features/desktop/DesktopTitleBar";
import { handleShortcutRoute, startShortcuts } from "../features/shortcuts/handle";
import { parseShortcutRoute, type ShortcutRoute } from "../features/shortcuts/route";
import { linkedWebUrl, rememberLinks, unopenedLinks } from "./launchLinks";
import { useApplyTheme } from "../shared/theme";
import { ACCESSIBILITY_OFF, useApplyAccessibility } from "../shared/accessibility";
import { videoPanelLabels } from "../shared/videoControls";
import { library } from "../shared/ipc";
import {
  hideSplash,
  hideSplashWhen,
  setSplashHost,
  setSplashStage,
  splashDone,
  type StartupProgress,
} from "./splash";
import { selectLocale, selectPage, selectSettingsOpen, selectSheetShown, useApp } from "./store";
import { useHitRegions } from "./useHitRegions";
import { useAndroidBack } from "../features/back/useAndroidBack";
import { useBackHandler } from "../features/back/useBackHandler";
import { DashboardLayer } from "../features/collectors/DashboardLayer";
import { useDesktopInput } from "../features/desktop/useDesktopInput";
import { localeInfo } from "../i18n/locales";
import { useT } from "../i18n/useT";
import { PaywallSheet } from "../features/paywall/PaywallSheet";
import { useEntitlementStore } from "../features/paywall/store";
import { DownloadToast } from "../features/downloads/DownloadToast";
import { useDownloadEvents } from "../features/downloads/useDownloadEvents";
import { collectors } from "../features/collectors/ipc";
import { parseWidgetRoute, type WidgetRoute } from "../features/collectors/widgetRoute";

/** Heavy screens load after the first page shows; most launches never open them. */
const loadSettings = () => import("../features/settings/SettingsScreen");
const loadStats = () => import("../features/stats/StatsSheet");
const loadOnboarding = () => import("../features/onboarding/Onboarding");
const loadRecipes = () => import("../features/settings/RecipesScreen");
const loadLibrary = () => import("../features/library/LibraryScreen");
const loadCollectors = () => import("../features/collectors/CollectorsScreen");
const loadCollectorLibrary = () => import("../features/collectors/CollectorLibraryScreen");
const loadCollectorWidgets = () => import("../features/collectors/WidgetsScreen");
const loadShareRecipe = () => import("../features/library/ShareRecipeScreen");
const loadShareCollector = () => import("../features/collectors/ShareCollectorScreen");
const loadVideoControls = () => import("../features/settings/VideoControlsScreen");
const loadDarkMode = () => import("../features/settings/DarkModeScreen");
const loadGrayscale = () => import("../features/settings/GrayscaleScreen");
const loadAutoplay = () => import("../features/settings/AutoplayScreen");
const loadHoverPreview = () => import("../features/settings/HoverPreviewScreen");
const loadGpc = () => import("../features/settings/GpcScreen");
const loadMyFilters = () => import("../features/settings/MyFiltersScreen");
const loadVocabulary = () => import("../features/vocabulary/VocabularyScreen");
const loadSiteVideoControls = () => import("../features/settings/SiteVideoControlsScreen");
const loadSiteDarkMode = () => import("../features/settings/SiteDarkModeScreen");
const loadImport = () => import("../features/import/ImportScreen");
const loadPasswords = () => import("../features/passwords/PasswordsScreen");
const loadDownloads = () => import("../features/downloads/DownloadsSheet");
const loadIncognitoRecipes = () => import("../features/settings/IncognitoSections");
const loadKeybindings = () => import("../features/keybindings/KeybindingsScreen");
const loadMoreFavorites = () => import("../features/settings/MoreFavoritesScreens");
const ImportScreen = lazy(() => loadImport().then((module) => ({ default: module.ImportScreen })));
const PasswordsScreen = lazy(() =>
  loadPasswords().then((module) => ({ default: module.PasswordsScreen })),
);
const DownloadsSheet = lazy(() =>
  loadDownloads().then((module) => ({ default: module.DownloadsSheet })),
);
const MoreFavoritesScreen = lazy(() =>
  loadMoreFavorites().then((module) => ({ default: module.MoreFavoritesScreen })),
);
const FoldersScreen = lazy(() =>
  import("../features/settings/FoldersScreen").then((module) => ({
    default: module.FoldersScreen,
  })),
);
const IncognitoFoldersScreen = lazy(() =>
  import("../features/settings/FoldersScreen").then((module) => ({
    default: module.IncognitoFoldersScreen,
  })),
);
const IncognitoMoreFavoritesScreen = lazy(() =>
  loadMoreFavorites().then((module) => ({ default: module.IncognitoMoreFavoritesScreen })),
);
const LibraryScreen = lazy(() =>
  loadLibrary().then((module) => ({ default: module.LibraryScreen })),
);
const ShareCollectorScreen = lazy(() =>
  loadShareCollector().then((module) => ({ default: module.ShareCollectorScreen })),
);
const ShareRecipeScreen = lazy(() =>
  loadShareRecipe().then((module) => ({ default: module.ShareRecipeScreen })),
);
const VideoControlsScreen = lazy(() =>
  loadVideoControls().then((module) => ({ default: module.VideoControlsScreen })),
);
const DarkModeScreen = lazy(() =>
  loadDarkMode().then((module) => ({ default: module.DarkModeScreen })),
);
const SiteVideoControlsScreen = lazy(() =>
  loadSiteVideoControls().then((module) => ({ default: module.SiteVideoControlsScreen })),
);
const GrayscaleScreen = lazy(() =>
  loadGrayscale().then((module) => ({ default: module.GrayscaleScreen })),
);
const AutoplayScreen = lazy(() =>
  loadAutoplay().then((module) => ({ default: module.AutoplayScreen })),
);
const HoverPreviewScreen = lazy(() =>
  loadHoverPreview().then((module) => ({ default: module.HoverPreviewScreen })),
);
const GpcScreen = lazy(() => loadGpc().then((module) => ({ default: module.GpcScreen })));
const MyFiltersScreen = lazy(() =>
  loadMyFilters().then((module) => ({ default: module.MyFiltersScreen })),
);
const VocabularyScreen = lazy(() =>
  loadVocabulary().then((module) => ({ default: module.VocabularyScreen })),
);

const SiteDarkModeScreen = lazy(() =>
  loadSiteDarkMode().then((module) => ({ default: module.SiteDarkModeScreen })),
);
const KeybindingsScreen = lazy(() =>
  loadKeybindings().then((module) => ({ default: module.KeybindingsScreen })),
);
const ProfilesScreen = lazy(() =>
  import("../features/profiles/ProfilesScreen").then((module) => ({
    default: module.ProfilesScreen,
  })),
);
const SettingsScreen = lazy(() =>
  loadSettings().then((module) => ({ default: module.SettingsScreen })),
);
const StatsSheet = lazy(() => loadStats().then((module) => ({ default: module.StatsSheet })));
const RecipesScreen = lazy(() =>
  loadRecipes().then((module) => ({ default: module.RecipesScreen })),
);
const CollectorsScreen = lazy(() =>
  loadCollectors().then((module) => ({ default: module.CollectorsScreen })),
);
const CollectorLibraryScreen = lazy(() =>
  loadCollectorLibrary().then((module) => ({ default: module.CollectorLibraryScreen })),
);
const CollectorWidgetsScreen = lazy(() =>
  loadCollectorWidgets().then((module) => ({ default: module.WidgetsScreen })),
);
const IncognitoRecipesScreen = lazy(() =>
  loadIncognitoRecipes().then((module) => ({ default: module.IncognitoRecipesScreen })),
);
const Onboarding = lazy(() => loadOnboarding().then((module) => ({ default: module.Onboarding })));

/**
 * What the splash is waiting for: the shell is up, and the site the app opened at launch is
 * really on screen. The site has to have painted, not merely started loading.
 */
function splashProgress(): StartupProgress {
  const store = useApp.getState();
  const page = selectPage(store);
  return {
    shellReady: true,
    // An address that is not loading has nothing to wait for, and its cover or question must show.
    page: page?.unopened ? null : page,
    failed: store.error !== null,
  };
}

export function App() {
  const load = useApp((s) => s.load);
  const loadSecondary = useApp((s) => s.loadSecondary);
  const error = useApp((s) => s.error);
  const sheet = useApp((s) => s.sheet);
  const settingsOpen = useApp(selectSettingsOpen);
  const collectorsShown = useApp(selectSheetShown("collectors"));
  const collectorLibraryShown = useApp(selectSheetShown("collector-library"));
  const libraryShown = useApp(selectSheetShown("library"));
  const onboardingOpen = useApp((s) => s.onboardingOpen);
  const reportError = useApp((s) => s.reportError);
  const closeSheet = useApp((s) => s.closeSheet);
  const theme = useApp((s) => s.state?.theme ?? "system");
  const locale = useApp(selectLocale);
  const incognito = useApp((s) => s.incognito.active);
  const t = useT();
  const accessibility = useApp((s) => s.state?.accessibility ?? ACCESSIBILITY_OFF);
  const [idle, setIdle] = useState(false);
  useApplyTheme(theme);
  useApplyAccessibility(accessibility);
  useHitRegions();
  useAndroidBack();
  useDesktopInput();
  useBackHandler(sheet !== "none", closeSheet);
  useEffect(() => {
    void useEntitlementStore.getState().initialize();
    return useEntitlementStore.subscribe((state, previous) => {
      if (previous.status === "pro" && state.status !== "pro" && useApp.getState().incognito.active)
        void useApp.getState().exitIncognito();
    });
  }, []);

  useEffect(() => {
    const root = document.documentElement;
    root.lang = locale;
    root.dir = localeInfo(locale).dir;
  }, [locale]);

  useEffect(() => {
    void library
      .setVideoPanelLabels(videoPanelLabels(t, locale))
      .catch((error: unknown) => console.error("the video panel names were not set", error));
  }, [t, locale]);

  useEffect(() => {
    document.documentElement.dataset.incognito = String(incognito);
  }, [incognito]);

  useEffect(() => startUsageTracking(), []);
  useAutoClearActivity();
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout>;
    const tick = () => {
      clearTimeout(timer);
      timer = setTimeout(() => void collectors.tick().catch(() => undefined), 400);
    };
    void collectors.tick().catch(() => undefined);
    document.addEventListener("visibilitychange", tick);
    window.addEventListener("focus", tick);
    return () => {
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", tick);
      window.removeEventListener("focus", tick);
    };
  }, []);

  useDownloadEvents();

  useEffect(() => {
    let disposed = false;
    let appReady = false;
    let initialResolved = false;
    let pendingUrls: string[] = [];
    let pendingWidgetRoutes: (WidgetRoute | null)[] = [];
    let pendingShortcutRoutes: ShortcutRoute[] = [];
    let stopShortcutSync: (() => void) | undefined;
    let stopListening: (() => void) | undefined;
    const openWidgetRoute = async (route: WidgetRoute | null) => {
      const store = useApp.getState();
      if (localStorage.getItem("openmedia.widgetTapTargets") === "false") {
        store.openSheet("collector-widgets");
        return;
      }
      let collectorName: string | undefined;
      try {
        if (!route) throw new Error("invalid widget route");
        if (route.kind === "local") {
          const widgets = await collectors.widgetsLocalList();
          if (!widgets.some((widget) => widget.id === route.widgetId))
            throw new Error("unknown local widget");
        } else {
          const available = await collectors.list();
          const collector = available.find((item) => item.id === route.collectorId);
          if (!collector) throw new Error("unknown collector");
          collectorName = collector.name;
          if (route.kind === "page") {
            const page = await collectors.dashboardPage(
              { kind: "collector", id: route.collectorId },
              route.pageId,
            );
            if (page.page.id !== route.pageId) throw new Error("unknown collector page");
          } else if (route.kind === "item") {
            await collectors.itemDetail({ kind: "collector", id: route.collectorId }, route.itemId);
          }
        }
        store.openWidgetTarget(route, collectorName);
      } catch {
        store.openSheet("collector-widgets");
      }
    };
    const flushPendingUrls = () => {
      if (disposed || !appReady || !initialResolved) return;
      for (const url of pendingUrls) useApp.getState().openAddress(url);
      pendingUrls = [];
      for (const route of pendingWidgetRoutes) void openWidgetRoute(route);
      pendingWidgetRoutes = [];
      for (const route of pendingShortcutRoutes) void handleShortcutRoute(route);
      pendingShortcutRoutes = [];
    };
    const receiveUrls = (urls: string[]) => {
      if (disposed) return;
      rememberLinks(urls);
      for (const value of urls) {
        let url: URL;
        try {
          url = new URL(value);
        } catch {
          continue;
        }
        const widgetLink = url.protocol === "openmedia:" && url.hostname === "widget";
        if (widgetLink) {
          const route = parseWidgetRoute(value);
          if (!appReady || !initialResolved) pendingWidgetRoutes.push(route);
          else void openWidgetRoute(route);
          continue;
        }
        const shortcutRoute = parseShortcutRoute(value);
        if (shortcutRoute) {
          if (!appReady || !initialResolved) pendingShortcutRoutes.push(shortcutRoute);
          else void handleShortcutRoute(shortcutRoute);
          continue;
        }
        const externalUrl = linkedWebUrl(value);
        if (!externalUrl) continue;
        if (!appReady || !initialResolved) {
          if (!pendingUrls.includes(externalUrl)) pendingUrls.push(externalUrl);
        } else {
          useApp.getState().openAddress(externalUrl);
        }
      }
      flushPendingUrls();
    };
    void onOpenUrl(receiveUrls)
      .then((unlisten) => {
        if (disposed) unlisten();
        else stopListening = unlisten;
      })
      .catch(() => undefined)
      .then(() => getCurrent())
      .then((urls) => {
        if (urls) receiveUrls(unopenedLinks(urls));
      })
      .catch(() => undefined)
      .finally(() => {
        initialResolved = true;
        flushPendingUrls();
      });

    void load()
      .then(
        () => {
          appReady = true;
          flushPendingUrls();
          setSplashStage("shell");
          setSplashHost(selectPage(useApp.getState())?.openedUrl ?? null);
          return hideSplashWhen(() => splashDone(splashProgress()), useApp.subscribe);
        },
        () => {
          appReady = true;
          flushPendingUrls();
          return hideSplash(false);
        },
      )
      .then(() => {
        loadSecondary();
        if (!disposed) stopShortcutSync = startShortcuts();
        void Promise.all([
          loadSettings(),
          loadStats(),
          loadRecipes(),
          loadLibrary(),
          loadCollectorLibrary(),
          loadIncognitoRecipes(),
        ]);
        setIdle(true);
      });
    return () => {
      disposed = true;
      stopListening?.();
      stopShortcutSync?.();
    };
  }, [load, loadSecondary]);

  return (
    <>
      <PageBackdrop />
      <WebLayer />
      <DesktopTitleBar />
      <DesktopTabStrip />
      <UsageGuard />
      <Fab />
      <ConfirmHost />
      <BackButton />
      <ColorPickBar />
      <ReferenceBar />
      <PickerBar />
      <FindBar />
      <AuditPanel />
      <TechPanel />
      <DownloadToast />
      <CommandBar />
      <CommandPalette />
      <SaveFolderDialog />
      <AssistantDock />
      {/* Tabs mounts before the pages it opens, so they stack above it and a back swipe uncovers it. */}
      <TabsSheet />
      <HistorySheet />
      <ChatsSheet />
      <FavoritesSheet />
      {/* One boundary per screen: a page still loading must not hide Settings beneath it, or the site shows through. */}
      <Suspense fallback={null}>{(idle || settingsOpen) && <SettingsScreen />}</Suspense>
      <Suspense fallback={null}>{(idle || sheet === "recipes") && <RecipesScreen />}</Suspense>
      <Suspense fallback={null}>{collectorsShown && <CollectorsScreen />}</Suspense>
      <Suspense fallback={null}>{collectorLibraryShown && <CollectorLibraryScreen />}</Suspense>
      <DashboardLayer asPage />
      <Suspense fallback={null}>
        {sheet === "collector-widgets" && <CollectorWidgetsScreen />}
      </Suspense>
      <Suspense fallback={null}>
        {sheet === "incognito-recipes" && <IncognitoRecipesScreen />}
      </Suspense>
      <Suspense fallback={null}>{sheet === "more-favorites" && <MoreFavoritesScreen />}</Suspense>
      <Suspense fallback={null}>
        {sheet === "incognito-more-favorites" && <IncognitoMoreFavoritesScreen />}
      </Suspense>
      <Suspense fallback={null}>{sheet === "folders" && <FoldersScreen />}</Suspense>
      <Suspense fallback={null}>
        {sheet === "incognito-folders" && <IncognitoFoldersScreen />}
      </Suspense>
      <Suspense fallback={null}>{sheet === "downloads" && <DownloadsSheet />}</Suspense>
      <Suspense fallback={null}>{sheet === "import" && <ImportScreen />}</Suspense>
      <Suspense fallback={null}>{sheet === "passwords" && <PasswordsScreen />}</Suspense>
      <Suspense fallback={null}>{libraryShown && <LibraryScreen />}</Suspense>
      <Suspense fallback={null}>{sheet === "share-recipe" && <ShareRecipeScreen />}</Suspense>
      <Suspense fallback={null}>{sheet === "share-collector" && <ShareCollectorScreen />}</Suspense>
      <Suspense fallback={null}>{sheet === "video-controls" && <VideoControlsScreen />}</Suspense>
      <Suspense fallback={null}>{sheet === "dark-mode" && <DarkModeScreen />}</Suspense>
      <Suspense fallback={null}>{sheet === "grayscale" && <GrayscaleScreen />}</Suspense>
      <Suspense fallback={null}>{sheet === "autoplay" && <AutoplayScreen />}</Suspense>
      <Suspense fallback={null}>{sheet === "hover-preview" && <HoverPreviewScreen />}</Suspense>
      <Suspense fallback={null}>{sheet === "gpc" && <GpcScreen />}</Suspense>
      <Suspense fallback={null}>
        {sheet === "my-filters" && <MyFiltersScreen />}
        {sheet === "vocabulary" && <VocabularyScreen />}
      </Suspense>
      <Suspense fallback={null}>{sheet === "site-video" && <SiteVideoControlsScreen />}</Suspense>
      <Suspense fallback={null}>{sheet === "site-dark-mode" && <SiteDarkModeScreen />}</Suspense>
      <Suspense fallback={null}>{sheet === "keybindings" && <KeybindingsScreen />}</Suspense>
      <Suspense fallback={null}>{sheet === "profiles" && <ProfilesScreen />}</Suspense>
      <Suspense fallback={null}>{(idle || sheet === "stats") && <StatsSheet />}</Suspense>
      <Suspense fallback={null}>{onboardingOpen && <Onboarding />}</Suspense>
      {sheet === "paywall" && <PaywallSheet />}
      {error && !settingsOpen && (
        <button
          type="button"
          data-hit=""
          onClick={() => reportError(null)}
          className="glass fixed inset-x-safe bottom-[calc(var(--safe-bottom)+12px)] z-20 rounded-2xl px-4 py-3 text-start text-sm text-accent"
        >
          {error}
          <span className="mt-1 block text-xs text-paper/50">{t("app.dismiss")}</span>
        </button>
      )}
    </>
  );
}
