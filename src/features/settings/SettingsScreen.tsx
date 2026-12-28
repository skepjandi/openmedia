import { useEffect, useState } from "react";
import { selectSettingsOpen, useApp } from "../../app/store";
import { confirmAction } from "../confirm/confirmAction";
import { LOCALES_BY_NAME } from "../../i18n/locales";
import type { MessageKey } from "../../i18n/messages";
import { describeError } from "../../i18n/errors";
import { useT } from "../../i18n/useT";
import { useChat } from "../ai/chatStore";
import { INPUT_MODES } from "../ai/route";
import { ProRow } from "../paywall/ProRow";
import { useEntitlementStore } from "../paywall/store";
import { useDownloadsStore } from "../downloads/store";
import { Screen } from "../../shared/Screen";
import { useBackHandler } from "../back/useBackHandler";
import {
  type CustomSearchEngine,
  type FanButtonKey,
  type InputMode,
  type SearchEngine,
  type StartPage,
  type Theme,
  library,
} from "../../shared/ipc";
import { PlusIcon } from "../../shared/icons";
import {
  DEFAULT_SEARCH_ENGINE,
  SEARCH_ENGINES,
  searchEngineName,
} from "../../shared/searchEngines";
import { isAndroid } from "../../shared/platform";
import { AccessibilitySection } from "./AccessibilitySection";
import { AppIconSection } from "./AppIconSection";
import { KeybindingsLink } from "../keybindings/KeybindingsScreen";
import { DarkModeLink } from "./DarkModeScreen";
import { GrayscaleLink } from "./GrayscaleScreen";
import { AutoplayLink } from "./AutoplayScreen";
import { HoverPreviewLink } from "./HoverPreviewScreen";
import { GpcLink } from "./GpcScreen";
import { MyFiltersLink } from "./MyFiltersScreen";
import { VocabularyLink } from "../vocabulary/VocabularyScreen";
import { VideoControlsLink } from "./VideoControlsScreen";
import { AiSection } from "./AiSection";
import { BookmarkSection } from "./BookmarkSection";
import { FavoritesSection } from "./FavoritesSection";
import { RecipeGroup, CollectorGroup } from "./SitesGroups";
import { IncognitoFavoritesSection, IncognitoRecipesLink } from "./IncognitoSections";
import { Switch } from "./Switch";
import { ReportIssueSection, RequestFeatureSection } from "./IssueSections";
import { UpdatesSection } from "./UpdatesSection";
import { Picker } from "./Picker";
import { NavRow } from "./SiteParts";
import { FloatingButtonSection } from "./FloatingButtonSection";
import { SettingsIndex, SettingsNav, categoryLabel, type SettingsCategory } from "./SettingsNav";
import { Group, GroupLabel, Section, dangerButton, field, primaryButton, quietButton } from "./ui";
import { BackupSection } from "./BackupSection";
import { AutoClearRow } from "./AutoClearSection";
import { SnippetsSection } from "../snippets/SnippetsSection";
import { moveRovingFocus, rovingStop } from "../../shared/roving";
import { SHEET_TOOL_LIMIT, inlineSheetTools } from "../../shared/sheetTools";
import { SheetToolChoices } from "../sheet/SheetToolChoices";
import { toggleSelection } from "../onboarding/selection";

export function SettingsScreen() {
  const open = useApp(selectSettingsOpen);
  const onSettingsPage = useApp((s) => s.sheet === "settings");
  const desktop = useApp((s) => s.desktop);
  const incognitoChildOpen = useApp(
    (s) =>
      s.sheet === "incognito-recipes" ||
      s.sheet === "incognito-more-favorites" ||
      s.sheet === "incognito-folders",
  );
  const closeSheet = useApp((s) => s.closeSheet);
  // Desktop always shows one part; a phone starts on the list of parts, which is `null`.
  const [picked, setPicked] = useState<SettingsCategory | null>(null);
  const [wasOpen, setWasOpen] = useState(open);
  const settingsStart = useApp((s) => s.settingsStart);
  const clearSettingsStart = useApp((s) => s.clearSettingsStart);
  // A start asked for from outside (the fan's bookmark button) counts as picked until the user
  // chooses or goes back, or Settings closes.
  useEffect(() => {
    if (!open) clearSettingsStart();
  }, [open, clearSettingsStart]);
  const pick = (next: SettingsCategory | null) => {
    setPicked(next);
    clearSettingsStart();
  };
  const t = useT();
  if (open !== wasOpen) {
    setWasOpen(open);
    if (!open && !desktop) setPicked(null);
  }
  const category = desktop ? (picked ?? settingsStart ?? "general") : (picked ?? settingsStart);
  const backToList = () => pick(null);
  useBackHandler(open && onSettingsPage && !desktop && category !== null, backToList);
  if (!open) return null;

  if (desktop) {
    const shown = category ?? "general";
    return (
      <Screen
        title={t("settings.title")}
        closeLabel={t("settings.close")}
        onClose={closeSheet}
        inert={!onSettingsPage}
        sidebar={<SettingsNav value={shown} onChange={pick} />}
      >
        <div className="flex flex-col gap-10">
          <CategoryPanel category={shown} incognitoChildOpen={incognitoChildOpen} />
        </div>
      </Screen>
    );
  }

  // The list stays under an open part, so the back swipe drags the part off a page, not off the site.
  return (
    <>
      <Screen
        title={t("settings.title")}
        closeLabel={t("settings.close")}
        onClose={closeSheet}
        inert={category !== null || !onSettingsPage}
      >
        <SettingsIndex onOpen={pick} />
      </Screen>
      {category !== null && (
        <Screen
          title={t(categoryLabel(category))}
          closeLabel={t("common.back")}
          onClose={backToList}
          inert={!onSettingsPage}
          back
        >
          <div className="flex flex-col gap-6">
            <CategoryPanel category={category} incognitoChildOpen={incognitoChildOpen} />
          </div>
        </Screen>
      )}
    </>
  );
}

/** The blocks of one part of Settings. */
function CategoryPanel({
  category,
  incognitoChildOpen,
}: {
  category: SettingsCategory;
  incognitoChildOpen: boolean;
}) {
  switch (category) {
    case "general":
      return (
        <>
          <ProRow />
          <ProfilesLink />
          <AppearanceSection />
          <AppIconSection />
          <LanguageSection />
        </>
      );
    case "browsing":
      return (
        <>
          <BrowsingSection />
          <Group>
            <DarkModeLink />
            <GrayscaleLink />
          </Group>
          <Group>
            <VideoControlsLink />
            <AutoplayLink />
            <HoverPreviewLink />
          </Group>
          <Group>
            <MyFiltersLink />
            <GpcLink />
          </Group>
          <Group>
            <DownloadsLink />
            <VocabularyLink />
            <ImportLinks />
          </Group>
          <CommandSheetSection />
        </>
      );
    case "controls":
      return (
        <>
          <FloatingButtonSection />
          <FanButtonSwitches />
          <KeybindingsLink />
          <AccessibilitySection />
          <SnippetsSection />
        </>
      );
    case "sites":
      return (
        <>
          <FavoritesSection />
          <BookmarkSection />
          <RecipeGroup />
          <CollectorGroup />
        </>
      );
    case "incognito":
      return (
        <>
          <IncognitoFavoritesSection key={incognitoChildOpen ? "incognito-child" : "settings"} />
          <IncognitoRecipesLink />
        </>
      );
    case "assistant":
      return <AiSection />;
    case "data":
      return (
        <>
          <UpdatesSection />
          <DataSection />
          <ReportIssueSection />
          <RequestFeatureSection />
        </>
      );
  }
}

const FAN_BUTTON_LABELS: Record<FanButtonKey, MessageKey> = {
  stats: "fab.usage",
  tabs: "fab.tabs",
  history: "fab.history",
  profiles: "fab.profiles",
  controls: "settings.videoControls",
  darkMode: "settings.darkMode",
};

const FAN_BUTTON_NOTES: Record<FanButtonKey, MessageKey> = {
  stats: "settings.fanUsageNote",
  tabs: "settings.fanTabsNote",
  history: "settings.fanHistoryNote",
  profiles: "settings.fanProfilesNote",
  controls: "settings.fanControlsNote",
  darkMode: "settings.fanDarkModeNote",
};

const BROWSING_KEYS: FanButtonKey[] = ["stats", "tabs", "history", "profiles"];
const PAGE_KEYS: FanButtonKey[] = ["controls", "darkMode"];

/**
 * Turns the buttons on the floating button's fan on or off. The color picker and technology detector are off until chosen; the others are on. Settings and Incognito are not here: they always stay.
 */
function FanButtonSwitches() {
  const colorPicker = useApp((s) => s.state?.colorPicker ?? false);
  const techDetector = useApp((s) => s.state?.techDetector ?? false);
  const collectorsButton = useApp((s) => s.state?.collectorsButton ?? false);
  const setCollectorsButton = useApp((s) => s.setCollectorsButton);
  const bookmarkButton = useApp((s) => s.state?.bookmarkButton ?? false);
  const setBookmarkButton = useApp((s) => s.setBookmarkButton);
  const setColorPicker = useApp((s) => s.setColorPicker);
  const desktop = useApp((s) => s.desktop);
  const referenceOverlay = useApp((s) => s.state?.referenceOverlay ?? false);
  const setReferenceOverlay = useApp((s) => s.setReferenceOverlay);
  const setTechDetector = useApp((s) => s.setTechDetector);
  const fanHidden = useApp((s) => s.state?.fanHidden);
  const setFanButtonHidden = useApp((s) => s.setFanButtonHidden);
  const reloadButton = useApp((s) => s.state?.reloadButton ?? false);
  const setReloadButton = useApp((s) => s.setReloadButton);
  const downloads = useDownloadsStore((s) => s.settings);
  const saveDownloads = useDownloadsStore((s) => s.saveSettings);
  const [downloadError, setDownloadError] = useState<string | null>(null);
  const t = useT();
  const fanSwitch = (key: FanButtonKey) => (
    <Switch
      key={key}
      label={t(FAN_BUTTON_LABELS[key])}
      description={t(FAN_BUTTON_NOTES[key])}
      checked={!fanHidden?.includes(key)}
      onChange={(on) => void setFanButtonHidden(key, !on)}
    />
  );
  return (
    <Section
      title={t("settings.fanButtons")}
      note={t("settings.fanButtonsNote")}
      collapseId="settings.fanButtons"
      defaultOpen={false}
    >
      <GroupLabel note={t("settings.fanBrowsingNote")}>{t("settings.fanBrowsing")}</GroupLabel>
      <Group>
        {BROWSING_KEYS.map(fanSwitch)}
        <Switch
          label={t("bookmark.title")}
          description={t("settings.fanBookmarksNote")}
          checked={bookmarkButton}
          onChange={(on) => void setBookmarkButton(on)}
        />
        <Switch
          label={t("downloads.settingsButton")}
          description={t("downloads.settingsButtonNote")}
          checked={downloads?.button ?? true}
          disabled={!downloads}
          onChange={(on) => {
            if (!downloads) return;
            setDownloadError(null);
            void saveDownloads({ ...downloads, button: on }).catch((error: unknown) =>
              setDownloadError(describeError(error, t)),
            );
          }}
        />
        <Switch
          label={t("settings.fanReload")}
          description={t("settings.fanReloadNote")}
          checked={reloadButton}
          onChange={(on) => void setReloadButton(on)}
        />
      </Group>
      <div className="h-5" />
      <GroupLabel note={t("settings.fanPageNote")}>{t("settings.fanPage")}</GroupLabel>
      <Group>
        {PAGE_KEYS.map(fanSwitch)}
        <Switch
          label={t("settings.colorPicker")}
          description={t("settings.colorPickerNote")}
          checked={colorPicker}
          onChange={(on) => void setColorPicker(on)}
        />
        {desktop && (
          <Switch
            label={t("settings.referenceOverlay")}
            description={t("settings.referenceOverlayNote")}
            checked={referenceOverlay}
            onChange={(on) => void setReferenceOverlay(on)}
          />
        )}
        <Switch
          label={t("settings.techDetector")}
          description={t("settings.techDetectorNote")}
          checked={techDetector}
          onChange={(on) => void setTechDetector(on)}
        />
        <Switch
          label={t("settings.collectorsButton")}
          description={t("settings.collectorsButtonNote")}
          checked={collectorsButton}
          onChange={(on) => void setCollectorsButton(on)}
        />
      </Group>
      {downloadError && (
        <p role="alert" className="px-4 py-2 text-sm text-danger">
          {downloadError}
        </p>
      )}
    </Section>
  );
}

/** The row that opens the profiles: who is in use, and the others to switch to. */
function ProfilesLink() {
  const openSheet = useApp((s) => s.openSheet);
  const t = useT();

  return (
    <Group>
      <NavRow
        title={t("settings.profiles")}
        note={t("settings.profilesNote")}
        onClick={() => openSheet("profiles")}
      />
    </Group>
  );
}

/** The rows that open the import page and the saved passwords. */
function ImportLinks() {
  const openSheet = useApp((s) => s.openSheet);
  const t = useT();

  return (
    <>
      <NavRow
        title={t("settings.import")}
        note={t("settings.importNote")}
        onClick={() => openSheet("import")}
      />
      <NavRow
        title={t("settings.passwords")}
        note={t("settings.passwordsNote")}
        onClick={() => openSheet("passwords")}
      />
    </>
  );
}

/** The row that opens the downloads page: the list, the page's media, the folder, the names and the rules. */
function DownloadsLink() {
  const openSheet = useApp((s) => s.openSheet);
  const t = useT();

  return (
    <NavRow
      title={t("settings.downloads")}
      note={t("settings.downloadsNote")}
      onClick={() => openSheet("downloads")}
    />
  );
}

const THEMES: { value: Theme; label: MessageKey }[] = [
  { value: "system", label: "settings.themeSystem" },
  { value: "light", label: "settings.themeLight" },
  { value: "dark", label: "settings.themeDark" },
];

const PREVIEW_COLORS = {
  light: { page: "#f4f7fc", line: "rgb(11 18 32 / 0.18)" },
  dark: { page: "#070b14", line: "rgb(238 243 250 / 0.22)" },
} as const;

/** A tiny page in one theme's colors; the "system" one is cut along the diagonal between the two. */
function ThemePreview({ theme }: { theme: Theme }) {
  const draw = (colors: (typeof PREVIEW_COLORS)[keyof typeof PREVIEW_COLORS]) => (
    <span
      className="absolute inset-0 flex flex-col gap-1.5 p-2.5"
      style={{ background: colors.page }}
    >
      <span className="h-1.5 w-1/2 rounded-full" style={{ background: colors.line }} />
      <span className="h-1.5 w-3/4 rounded-full" style={{ background: colors.line }} />
      <span className="mt-auto size-3 self-end rounded-full bg-accent" />
    </span>
  );
  return (
    <span
      aria-hidden="true"
      className="relative block h-16 overflow-hidden rounded-lg border border-hair"
    >
      {draw(theme === "dark" ? PREVIEW_COLORS.dark : PREVIEW_COLORS.light)}
      {theme === "system" && (
        <span
          className="absolute inset-0"
          style={{ clipPath: "polygon(100% 0, 100% 100%, 0 100%)" }}
        >
          {draw(PREVIEW_COLORS.dark)}
        </span>
      )}
    </span>
  );
}

function AppearanceSection() {
  const theme = useApp((s) => s.state?.theme ?? "system");
  const setTheme = useApp((s) => s.setTheme);
  const t = useT();

  return (
    <Section title={t("settings.appearance")} note={t("settings.appearanceNote")}>
      <div
        role="radiogroup"
        aria-label={t("settings.themeLabel")}
        onKeyDown={(event) => moveRovingFocus(event, "radio")}
        className="grid grid-cols-3 gap-3"
      >
        {THEMES.map((option, index) => {
          const chosen = theme === option.value;
          return (
            <button
              key={option.value}
              type="button"
              role="radio"
              aria-checked={chosen}
              tabIndex={rovingStop(
                index,
                THEMES.findIndex((item) => item.value === theme),
              )}
              onClick={() => void setTheme(option.value)}
              className={`flex flex-col gap-2 rounded-2xl border p-2 text-sm font-medium transition-colors desktop:rounded-xl ${
                chosen
                  ? "border-accent bg-accent/10 text-paper"
                  : "border-hair bg-paper/[0.04] text-paper/75 hover:bg-paper/[0.07]"
              }`}
            >
              <ThemePreview theme={option.value} />
              <span className="px-1 pb-0.5 text-center">{t(option.label)}</span>
            </button>
          );
        })}
      </div>
    </Section>
  );
}

/** The language of the app's text. An empty choice means the device's own language. */
function LanguageSection() {
  const locale = useApp((s) => s.state?.locale ?? null);
  const setLocale = useApp((s) => s.setLocale);
  const t = useT();

  return (
    <Section title={t("settings.language")} note={t("settings.languageNote")}>
      <Group>
        <div className="flex flex-col gap-2 px-4 py-3.5">
          <div className="text-xs text-paper/60">{t("settings.languageLabel")}</div>
          <Picker
            label={t("settings.languageLabel")}
            value={locale ?? ""}
            options={[
              { value: "", label: t("settings.languageSystem") },
              ...LOCALES_BY_NAME.map((entry) => ({ value: entry.tag, label: entry.nativeName })),
            ]}
            onChange={(next) => void setLocale(next || null)}
          />
        </div>
      </Group>
    </Section>
  );
}

function BrowsingSection() {
  const adBlock = useApp((s) => s.state?.adBlock ?? true);
  const cookieNotices = useApp((s) => s.state?.cookieNotices ?? false);
  const blockCategories = useApp((s) => s.state?.blockCategories ?? []);
  const setBlockCategory = useApp((s) => s.setBlockCategory);
  const setCookieNotices = useApp((s) => s.setCookieNotices);
  const categoryRuleCounts = useApp((s) => s.state?.blockCategoryRuleCounts);
  const searchEngine = useApp((s) => s.state?.searchEngine ?? DEFAULT_SEARCH_ENGINE);
  const blockPopups = useApp((s) => s.state?.blockPopups ?? true);
  const startPage = useApp((s) => s.state?.startPage ?? "lastPage");
  const setAdBlock = useApp((s) => s.setAdBlock);
  const askBeforeHttp = useApp((s) => s.state?.askBeforeHttp ?? false);
  const setBlockPopups = useApp((s) => s.setBlockPopups);
  const setAskBeforeHttp = useApp((s) => s.setAskBeforeHttp);
  const preloadFavorites = useApp((s) => s.state?.preloadFavorites ?? true);
  const setPreloadFavorites = useApp((s) => s.setPreloadFavorites);
  const systemLinks = useApp((s) => s.state?.systemLinks ?? true);
  const setSystemLinks = useApp((s) => s.setSystemLinks);
  const setSearchEngine = useApp((s) => s.setSearchEngine);
  const setStartPage = useApp((s) => s.setStartPage);
  const commandBarMode = useApp((s) => s.state?.commandBarMode ?? "auto");
  const setCommandBarMode = useApp((s) => s.setCommandBarMode);
  const openSheet = useApp((s) => s.openSheet);
  const isPro = useEntitlementStore((s) => s.status === "pro");
  const t = useT();
  const customSearchEngines = useApp((s) => s.state?.customSearchEngines ?? []);
  const activeCustomSearchEngine = useApp((s) => s.state?.activeCustomSearchEngine ?? null);
  const [engineName, setEngineName] = useState("");
  const [engineNickname, setEngineNickname] = useState("");
  const [engineTemplate, setEngineTemplate] = useState("");
  const [engineError, setEngineError] = useState<string | null>(null);
  const [addingEngine, setAddingEngine] = useState(false);
  const desktop = useApp((s) => s.desktop);
  const saveEngines = async (engines: CustomSearchEngine[]) => {
    try {
      await library.setCustomSearchEngines(engines);
      useApp.setState((state) => ({
        state: state.state && {
          ...state.state,
          customSearchEngines: engines,
          activeCustomSearchEngine: engines.some(
            (engine) => engine.nickname === state.state?.activeCustomSearchEngine,
          )
            ? state.state.activeCustomSearchEngine
            : null,
        },
      }));
      setEngineError(null);
      return true;
    } catch (error) {
      setEngineError(describeError(error, t));
      return false;
    }
  };
  const addEngine = async () => {
    // Rust stores nicknames in lower case and matches them exactly.
    const nickname = engineNickname.trim().toLowerCase();
    const added = { name: engineName.trim(), nickname, urlTemplate: engineTemplate.trim() };
    if (!(await saveEngines([...customSearchEngines, added]))) return;
    setEngineName("");
    setEngineNickname("");
    setEngineTemplate("");
    setAddingEngine(false);
  };

  return (
    <Section
      title={desktop ? t("settings.browsing") : undefined}
      note={t("settings.browsingNote")}
      collapseId="settings.browsing"
    >
      <div className="flex flex-col gap-6">
        <Group>
          <Switch
            label={t("settings.adBlock")}
            checked={adBlock}
            onChange={(on) => void setAdBlock(on)}
          />
          <div className="ps-6">
            <Switch
              label={t("settings.blockPopups")}
              description={t("settings.blockPopupsNote")}
              checked={blockPopups}
              disabled={!adBlock}
              onChange={(on) => void setBlockPopups(on)}
            />
          </div>
          <div className="ps-6">
            <Switch
              label={t("settings.cookieNotices")}
              description={t("settings.cookieNoticesNote")}
              checked={cookieNotices}
              disabled={!adBlock}
              onChange={(on) => void setCookieNotices(on)}
            />
          </div>
          {(
            [
              ["adult", "settings.blockCategoryAdult"],
              ["gambling", "settings.blockCategoryGambling"],
              ["socialWidgets", "settings.blockCategorySocialWidgets"],
            ] as const
          ).map(([category, label]) => (
            <div className="ps-6" key={category}>
              <Switch
                label={t(label)}
                description={[
                  t("settings.blockCategoryRuleCount", {
                    count: categoryRuleCounts?.[category] ?? 0,
                  }),
                  ...(category === "adult" ? [t("settings.blockCategoryAdultLockNote")] : []),
                ].join(". ")}
                checked={blockCategories.includes(category)}
                disabled={!adBlock}
                onChange={(enabled) =>
                  void setBlockCategory(category, enabled, t("settings.blockCategoryAdultLockNote"))
                }
              />
            </div>
          ))}
        </Group>
        <Group>
          <Switch
            label={t("settings.askBeforeHttp")}
            description={t("settings.askBeforeHttpNote")}
            checked={askBeforeHttp}
            onChange={(on) => void setAskBeforeHttp(on)}
          />
          <Switch
            label={t("settings.preloadFavorites")}
            description={t("settings.preloadFavoritesNote")}
            checked={preloadFavorites}
            onChange={(on) => void setPreloadFavorites(on)}
          />
          <Switch
            label={t("settings.systemLinks")}
            description={t("settings.systemLinksNote")}
            checked={systemLinks}
            onChange={(on) => void setSystemLinks(on)}
          />
        </Group>
        <Group>
          <div className="flex flex-col gap-2 px-4 py-3.5">
            <div className="text-xs text-paper/60">{t("settings.searchEngine")}</div>
            <Picker
              label={t("settings.searchEngine")}
              value={activeCustomSearchEngine ? `custom:${activeCustomSearchEngine}` : searchEngine}
              options={[
                ...SEARCH_ENGINES.map((engine) => ({ value: engine.id, label: engine.name })),
                ...customSearchEngines.map((engine) => ({
                  value: `custom:${engine.nickname}`,
                  label: `${engine.name} (!${engine.nickname})`,
                })),
              ]}
              onChange={(next) => {
                if (next.startsWith("custom:")) {
                  const nickname = next.slice("custom:".length);
                  void library.setActiveCustomSearchEngine(nickname).then(
                    () =>
                      useApp.setState((state) => ({
                        state: state.state && {
                          ...state.state,
                          activeCustomSearchEngine: nickname,
                        },
                      })),
                    (error: unknown) => setEngineError(describeError(error, t)),
                  );
                } else {
                  void setSearchEngine(next as SearchEngine);
                  useApp.setState((state) => ({
                    state: state.state && { ...state.state, activeCustomSearchEngine: null },
                  }));
                }
              }}
            />
          </div>
          {(customSearchEngines.length > 0 || engineError) && (
            <div className="flex flex-col gap-2 px-4 py-3">
              {customSearchEngines.map((engine) => (
                <div
                  key={engine.nickname}
                  className="flex items-center justify-between gap-3 text-sm text-paper/70"
                >
                  <span className="min-w-0 truncate">
                    {engine.name} · !{engine.nickname}
                  </span>
                  <button
                    type="button"
                    className={quietButton}
                    aria-label={t("settings.forgetRemoveSite", { site: engine.name })}
                    onClick={() =>
                      void saveEngines(customSearchEngines.filter((entry) => entry !== engine))
                    }
                  >
                    {t("common.remove")}
                  </button>
                </div>
              ))}
              {engineError && (
                <div role="alert" className="text-sm text-danger">
                  {engineError}
                </div>
              )}
            </div>
          )}
          {addingEngine ? (
            <div className="flex flex-col gap-3 px-4 py-3.5">
              <label className="flex flex-col gap-1 text-xs text-paper/60">
                {t("settings.engine.name")}
                <input
                  className={field}
                  value={engineName}
                  onChange={(event) => setEngineName(event.target.value)}
                />
              </label>
              <label className="flex flex-col gap-1 text-xs text-paper/60">
                {t("settings.engine.nickname")}
                <input
                  className={field}
                  autoCapitalize="none"
                  autoCorrect="off"
                  spellCheck={false}
                  value={engineNickname}
                  onChange={(event) => setEngineNickname(event.target.value)}
                />
              </label>
              <label className="flex flex-col gap-1 text-xs text-paper/60">
                {t("settings.engine.urlTemplate")}
                <input
                  className={field}
                  autoCapitalize="none"
                  autoCorrect="off"
                  spellCheck={false}
                  inputMode="url"
                  value={engineTemplate}
                  onChange={(event) => setEngineTemplate(event.target.value)}
                />
              </label>
              <div className="flex flex-wrap gap-2">
                <button
                  type="button"
                  className={primaryButton}
                  disabled={!engineName.trim() || !engineNickname.trim() || !engineTemplate.trim()}
                  onClick={() => void addEngine()}
                >
                  {t("settings.engine.add")}
                </button>
                <button
                  type="button"
                  className={quietButton}
                  onClick={() => {
                    setAddingEngine(false);
                    setEngineError(null);
                  }}
                >
                  {t("common.cancel")}
                </button>
              </div>
            </div>
          ) : (
            <button
              type="button"
              onClick={() => setAddingEngine(true)}
              className="flex w-full items-center gap-2 px-4 py-3.5 text-start text-sm font-medium text-accent active:bg-paper/[0.05]"
            >
              <PlusIcon /> {t("settings.engine.add")}
            </button>
          )}
          <div className="flex flex-col gap-2 px-4 py-3.5">
            <div className="text-xs text-paper/60">{t("settings.startPage")}</div>
            <Picker
              label={t("settings.startPage")}
              value={startPage}
              options={[
                { value: "lastPage", label: t("settings.startPageLast") },
                {
                  value: "searchHome",
                  label: t("settings.startPageSearch", { engine: searchEngineName(searchEngine) }),
                },
              ]}
              onChange={(next) => void setStartPage(next as StartPage)}
            />
            <div className="text-sm leading-snug text-paper/55">{t("settings.startPageNote")}</div>
          </div>
          <div className="flex flex-col gap-2 px-4 py-3.5">
            <div className="text-xs text-paper/60">{t("settings.commandBarMode")}</div>
            <Picker
              label={t("settings.commandBarMode")}
              value={commandBarMode}
              options={INPUT_MODES.map((mode) => ({
                value: mode,
                label: t(`commandBar.mode.${mode}`),
                locked: mode === "chat" && !isPro,
              }))}
              onChange={(next) => {
                if (next === "chat" && !isPro) openSheet("paywall");
                else void setCommandBarMode(next as InputMode);
              }}
            />
            <div className="text-sm leading-snug text-paper/55">
              {t("settings.commandBarModeNote")}
            </div>
          </div>
        </Group>
      </div>
    </Section>
  );
}

function CommandSheetSection() {
  const sheetTools = useApp((s) => s.state?.sheetTools ?? null);
  const setSheetTools = useApp((s) => s.setSheetTools);
  const t = useT();
  const selected = [...inlineSheetTools(sheetTools)];
  return (
    <Section
      title={t("settings.commandSheet")}
      note={t("settings.commandSheetNote")}
      collapseId="settings.commandSheet"
      defaultOpen={false}
    >
      <Group>
        <SheetToolChoices
          selected={selected}
          limit={SHEET_TOOL_LIMIT}
          onToggle={(tool) => void setSheetTools(toggleSelection(selected, tool, SHEET_TOOL_LIMIT))}
        />
      </Group>
    </Section>
  );
}

function DataSection() {
  const count = useApp((s) => s.state?.history.length ?? 0);
  const clearHistory = useApp((s) => s.clearHistory);
  const forgetProfileData = useApp((s) => s.forgetProfileData);
  const setForgetKeepSites = useApp((s) => s.setForgetKeepSites);
  const setForgetOnExit = useApp((s) => s.setForgetOnExit);
  const forgetKeepSites = useApp((s) => s.state?.forgetKeepSites ?? []);
  const forgetOnExit = useApp((s) => s.state?.forgetOnExit ?? false);
  const desktop = useApp((s) => s.desktop);
  const countDownloads = useApp((s) => s.state?.countDownloads ?? true);
  const setCountDownloads = useApp((s) => s.setCountDownloads);
  const android = isAndroid();
  const resetGuide = useApp((s) => s.resetGuide);
  const [confirming, setConfirming] = useState(false);
  const [keepSite, setKeepSite] = useState("");
  const t = useT();

  return (
    <Section
      title={desktop ? t("settings.data") : undefined}
      note={t("settings.dataNote")}
      collapseId="settings.data"
    >
      <div className="flex flex-col gap-6">
        <Group>
          <BackupSection />
          <Switch
            label={t("settings.countDownloads")}
            description={t("settings.countDownloadsNote")}
            checked={countDownloads}
            onChange={(on) => void setCountDownloads(on)}
          />
        </Group>
        <Group>
          <div className="flex items-center justify-between gap-3 px-4 py-3.5">
            <div className="min-w-0">
              <div className="text-base">{t("settings.history")}</div>
              <div className="text-sm text-paper/55">
                {count === 0 ? t("settings.historyEmpty") : t("settings.historyCount", { count })}
              </div>
            </div>
            {confirming ? (
              <div className="flex shrink-0 items-center gap-2">
                <button type="button" onClick={() => setConfirming(false)} className={quietButton}>
                  {t("common.cancel")}
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setConfirming(false);
                    void clearHistory();
                  }}
                  className={dangerButton}
                >
                  {t("common.clear")}
                </button>
              </div>
            ) : (
              <button
                type="button"
                disabled={count === 0}
                onClick={() => setConfirming(true)}
                className={quietButton}
              >
                {t("common.clear")}
              </button>
            )}
          </div>
          <ChatHistoryRow />
          <AutoClearRow />
        </Group>
        {!desktop && (
          <Group>
            <div className="flex items-center justify-between gap-3 px-4 py-3.5">
              <div className="min-w-0">
                <div className="text-base">{t("settings.forget")}</div>
                <div className="text-sm text-paper/55">{t("settings.forgetNote")}</div>
              </div>
              <button
                type="button"
                className={dangerButton}
                onClick={() => {
                  void confirmAction(t("settings.forgetConfirm"), {
                    confirmLabel: t("settings.forget"),
                    cancelLabel: t("common.cancel"),
                    danger: true,
                  }).then((accepted) => {
                    if (accepted) void forgetProfileData();
                  });
                }}
              >
                {t("settings.forget")}
              </button>
            </div>
            <Switch
              label={t("settings.forgetOnExit")}
              checked={forgetOnExit}
              onChange={(enabled) => void setForgetOnExit(enabled)}
            />
            <div className="flex flex-col gap-2 px-4 py-3.5">
              <div className="text-base">{t("settings.forgetKeepSites")}</div>
              {android && (
                <div className="text-sm text-paper/55">{t("settings.forgetKeepSitesAndroid")}</div>
              )}
              <div className="flex gap-2">
                <input
                  disabled={android}
                  className={field}
                  value={keepSite}
                  placeholder={t("settings.forgetSitePlaceholder")}
                  onChange={(event) => setKeepSite(event.target.value)}
                />
                <button
                  type="button"
                  className={quietButton}
                  disabled={android || !keepSite.trim()}
                  onClick={() => {
                    void setForgetKeepSites([...forgetKeepSites, keepSite.trim()]);
                    setKeepSite("");
                  }}
                >
                  {t("settings.forgetAdd")}
                </button>
              </div>
              {forgetKeepSites.map((site) => (
                <div key={site} className="flex items-center justify-between text-sm text-paper/70">
                  <span>{site}</span>
                  <button
                    type="button"
                    className={quietButton}
                    aria-label={t("settings.forgetRemoveSite", { site })}
                    onClick={() =>
                      void setForgetKeepSites(forgetKeepSites.filter((kept) => kept !== site))
                    }
                  >
                    {t("common.remove")}
                  </button>
                </div>
              ))}
            </div>
          </Group>
        )}
        <Group>
          <div className="flex items-center justify-between gap-3 px-4 py-3.5">
            <div className="min-w-0">
              <div className="text-base">{t("settings.guide")}</div>
              <div className="text-sm text-paper/55">{t("settings.guideNote")}</div>
            </div>
            <button type="button" onClick={() => void resetGuide()} className={quietButton}>
              {t("settings.replay")}
            </button>
          </div>
        </Group>
      </div>
    </Section>
  );
}

/** Saved assistant chats: how many there are, and one button to erase them all. */
function ChatHistoryRow() {
  const count = useChat((s) => s.chats.filter((chat) => chat.turns.length > 0).length);
  const load = useChat((s) => s.load);
  const clear = useChat((s) => s.clear);
  const [confirming, setConfirming] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const t = useT();

  useEffect(() => {
    void load();
  }, [load]);

  const erase = () => {
    setConfirming(false);
    clear().then(
      () => setFailure(null),
      (error: unknown) => setFailure(describeError(error, t)),
    );
  };

  return (
    <div className="flex items-center justify-between gap-3 px-4 py-3.5">
      <div className="min-w-0">
        <div className="text-base">{t("settings.chats")}</div>
        <div className="text-sm text-paper/55">
          {failure ??
            (count === 0 ? t("settings.chatsEmpty") : t("settings.chatsCount", { count }))}
        </div>
        <div className="mt-0.5 text-xs leading-snug text-paper/45">{t("settings.chatsNote")}</div>
      </div>
      {confirming ? (
        <div className="flex shrink-0 items-center gap-2">
          <button type="button" onClick={() => setConfirming(false)} className={quietButton}>
            {t("common.cancel")}
          </button>
          <button type="button" onClick={erase} className={dangerButton}>
            {t("common.clear")}
          </button>
        </div>
      ) : (
        <button
          type="button"
          disabled={count === 0}
          onClick={() => setConfirming(true)}
          className={quietButton}
        >
          {t("common.clear")}
        </button>
      )}
    </div>
  );
}
