import { Fragment, useEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { useModalFocus } from "../../shared/useModalFocus";
import { confirmAction } from "../confirm/confirmAction";
import { selectLocale, selectPage, useApp } from "../../app/store";
import { describeError } from "../../i18n/errors";
import { useT } from "../../i18n/useT";
import {
  ArrowIcon,
  BackIcon,
  CheckIcon,
  DesktopIcon,
  DownloadIcon,
  FullPageImageIcon,
  GlobeIcon,
  IdentityIcon,
  ImageIcon,
  KeyIcon,
  MobileIcon,
  MoreIcon,
  PickElementIcon,
  PrintIcon,
  QrIcon,
  ReaderIcon,
  RewriteIcon,
  SaveOfflineIcon,
  SavedPagesIcon,
  SearchIcon,
  ShareIcon,
  SnippetsIcon,
  TrashIcon,
  TranslateIcon,
} from "../../shared/icons";
import {
  library,
  offlineReading,
  pageTools,
  readerTranslation,
  vault,
  type ClearCapabilities,
  type CaptureCapabilities,
  type CaptureMode,
  type OfflinePage,
  type PreparedTranslation,
  type ReaderArticle,
  type VaultLogin,
} from "../../shared/ipc";
import { SHEET_TOOLS, sheetToolShown, type SheetTool } from "../../shared/sheetTools";
import { cleanOrKeep, copyCleanAddress } from "../../shared/clipboard";
import { siteOf } from "../../shared/site";
import { useFind } from "../find/findStore";
import {
  GLOSS_TOGGLE_KEY,
  GlossCard,
  lookupFromClick,
  type GlossLookup,
} from "../reader/WordGloss";
import { useAudit } from "../audit/auditStore";
import { usePicker } from "../picker/pickerStore";
import { SitePermissions } from "./SitePermissions";
import { linkAt, sanitizeArticleHtml } from "./readerArticle";
import { PageSecurityStatus } from "./PageSecurityStatus";
import { SnippetPicker } from "../snippets/SnippetPicker";
import { RewritePanel } from "../rewrite/RewritePanel";
import { effectiveDark } from "../../shared/darkMode";
import { effectiveVideo } from "../../shared/videoControls";
import { Segmented } from "../settings/Segmented";
import { Group, quietButton } from "../settings/ui";
import { Switch } from "../settings/Switch";
import { ClearDataPanel } from "./ClearDataPanel";
import { IdentityPanel } from "./IdentityPanel";
import { QrPanel } from "../qr/QrPanel";
import { PageTranslate } from "./PageTranslate";
import { usePageTranslate } from "./pageTranslateStore";

import { pageCaptureChoices } from "./pageCaptureChoices";
import { PanelScreen } from "./PanelScreen";
import { ToolHelp } from "./ToolHelp";
/** One array for every render: a selector that returned a fresh `[]` would loop React forever. */
const NO_SITES: readonly string[] = [];
const NO_PAGE_ZOOMS: Record<string, number> = {};

const tool =
  "flex min-w-0 flex-1 flex-col items-center gap-1 rounded-xl px-1 py-2 text-xs text-paper/80 hover:bg-paper/[0.06] active:bg-paper/[0.08] disabled:opacity-30";

type ReaderTheme = "light" | "sepia" | "dark";
type ReaderFont = "off" | "opendyslexic" | "hyperlegible";

const THEME_STYLES: Record<ReaderTheme, { backgroundColor: string; color: string }> = {
  light: { backgroundColor: "#ffffff", color: "#172033" },
  sepia: { backgroundColor: "#f3ead6", color: "#3b3024" },
  dark: { backgroundColor: "#15181d", color: "#edf0f4" },
};

const READER_TINTS = {
  cream: "rgb(255 240 180 / 0.5)",
  mint: "rgb(200 245 215 / 0.5)",
  blue: "rgb(200 228 255 / 0.5)",
} as const;

function ReaderView({
  article,
  sourceUrl,
  font: initialFont,
  tint,
  offline = false,
  onReturn,
}: {
  article: ReaderArticle;
  sourceUrl: string;
  font: ReaderFont;
  tint: "off" | "cream" | "mint" | "blue";
  offline?: boolean;
  onReturn: () => void;
}) {
  const t = useT();
  const [font, setFont] = useState(initialFont);
  const [size, setSize] = useState(18);
  const [theme, setTheme] = useState<ReaderTheme>("light");
  const [targetLanguage, setTargetLanguage] = useState("");
  const [translationPreview, setTranslationPreview] = useState<PreparedTranslation | null>(null);
  const [translationConsent, setTranslationConsent] = useState(false);
  const [translatedText, setTranslatedText] = useState<string | null>(null);
  const [showTranslation, setShowTranslation] = useState(false);
  const [translateOpen, setTranslateOpen] = useState(false);
  const [translationError, setTranslationError] = useState<string | null>(null);
  const locale = useApp(selectLocale);
  const [lookupOn, setLookupOn] = useState(() => localStorage.getItem(GLOSS_TOGGLE_KEY) === "true");
  const [lookup, setLookup] = useState<GlossLookup | null>(null);
  const style = THEME_STYLES[theme];
  const family =
    font === "opendyslexic"
      ? "OpenDyslexic, sans-serif"
      : font === "hyperlegible"
        ? '"Atkinson Hyperlegible", sans-serif'
        : "var(--font-sans)";

  const prepareTranslation = async () => {
    setTranslationError(null);
    setTranslationConsent(false);
    setTranslatedText(null);
    setShowTranslation(false);
    try {
      const preview = await readerTranslation.prepare(targetLanguage);
      setTranslationPreview(preview);
    } catch (error) {
      setTranslationError(describeError(error, t));
    }
  };
  const sendTranslation = async () => {
    if (!translationPreview || !translationConsent) return;
    setTranslationError(null);
    try {
      setTranslatedText(await readerTranslation.send(translationPreview.id));
      setShowTranslation(true);
      setTranslationPreview(null);
      setTranslationConsent(false);
    } catch (error) {
      setTranslationError(describeError(error, t));
    }
  };
  const toggleLookup = () => {
    localStorage.setItem(GLOSS_TOGGLE_KEY, String(!lookupOn));
    setLookupOn(!lookupOn);
    setLookup(null);
  };
  const returnToPage = () => {
    if (translationPreview) void readerTranslation.cancel(translationPreview.id).catch(() => {});
    onReturn();
  };

  const openLink = (address: string) => {
    returnToPage();
    void useApp.getState().openAddress(address);
  };

  const overlay = useRef<HTMLElement>(null);
  useModalFocus(overlay);

  return createPortal(
    <section
      ref={overlay}
      role="dialog"
      aria-label={t("pageTools.reader")}
      aria-modal="true"
      data-hit=""
      className="keyboard-fit px-safe fixed inset-0 z-[100] flex flex-col"
      style={{
        ...style,
        paddingTop: "calc(var(--safe-top) + 0.75rem)",
        paddingBottom: "calc(var(--safe-bottom) + 0.75rem)",
      }}
    >
      <header className="flex shrink-0 items-center gap-3 border-b border-current/15 px-4 pb-3">
        <button
          type="button"
          aria-label={offline ? t("pageTools.returnLive") : t("reader.return")}
          className="grid size-10 shrink-0 place-items-center rounded-full bg-black/[0.08] active:bg-black/[0.16]"
          onClick={returnToPage}
        >
          <span className="rtl:-scale-x-100">
            <BackIcon />
          </span>
        </button>
        <h1 className="min-w-0 flex-1 truncate text-lg font-semibold">{article.title}</h1>
      </header>
      <div className="relative min-h-0 flex-1 overflow-y-auto">
        <div className="relative z-10 mx-auto max-w-2xl px-5 py-6 sm:px-8">
          {offline && <p className="mb-4 text-sm opacity-70">{t("pageTools.savedCopyNote")}</p>}
          {article.text && (
            <div className="mb-5 flex flex-wrap items-center gap-2">
              <button
                type="button"
                aria-pressed={lookupOn}
                onClick={toggleLookup}
                className="rounded-full border border-current/20 px-4 py-2 text-sm aria-pressed:bg-black/10 aria-pressed:font-semibold"
              >
                {t("gloss.toggle")}
              </button>
              {!offline && (
                <button
                  type="button"
                  aria-expanded={translateOpen}
                  onClick={() => setTranslateOpen((open) => !open)}
                  className="rounded-full border border-current/20 px-4 py-2 text-sm aria-expanded:bg-black/10 aria-expanded:font-semibold"
                >
                  {t("pageTools.translatePage")}
                </button>
              )}
            </div>
          )}
          {lookupOn && article.text && (
            <p className="mb-5 text-sm opacity-70">{t("gloss.toggleNote")}</p>
          )}
          {!offline && article.text && translateOpen && (
            <section
              aria-label={t("pageTools.translatePage")}
              className="mb-5 rounded-xl border border-current/15 p-3"
            >
              <div className="flex flex-wrap items-end gap-2">
                <label className="flex min-w-0 flex-1 flex-col gap-1 text-sm">
                  {t("pageTools.translateTo")}
                  <input
                    value={targetLanguage}
                    onChange={(event) => setTargetLanguage(event.target.value)}
                    maxLength={60}
                    className="rounded-lg border border-current/20 bg-transparent px-2 py-1.5 outline-none focus:border-current/50"
                  />
                </label>
                <button
                  type="button"
                  disabled={!targetLanguage.trim()}
                  onClick={() => void prepareTranslation()}
                  className="rounded-lg border border-current/20 px-3 py-2 text-sm disabled:opacity-40"
                >
                  {t("pageTools.previewRequest")}
                </button>
              </div>
              {translationError && (
                <p role="alert" className="mt-2 text-sm">
                  {translationError}
                </p>
              )}
              {translationPreview && (
                <div className="mt-3 space-y-2">
                  <p className="text-sm">
                    {translationPreview.model
                      ? t("pageTools.previewSentToModel", {
                          provider: translationPreview.providerName,
                          model: translationPreview.model,
                        })
                      : t("pageTools.previewSentTo", { provider: translationPreview.providerName })}
                  </p>
                  <pre className="max-h-48 overflow-auto whitespace-pre-wrap rounded-lg bg-black/10 p-2 text-xs">
                    {translationPreview.payload}
                  </pre>
                  <label className="flex items-start gap-2 text-sm">
                    <input
                      type="checkbox"
                      checked={translationConsent}
                      onChange={(event) => setTranslationConsent(event.target.checked)}
                    />
                    {t("pageTools.sendPreview")}
                  </label>
                  <button
                    type="button"
                    disabled={!translationConsent}
                    onClick={() => void sendTranslation()}
                    className="rounded-lg border border-current/20 px-3 py-2 text-sm disabled:opacity-40"
                  >
                    {t("pageTools.sendTranslation")}
                  </button>
                </div>
              )}
              {translatedText !== null && (
                <button
                  type="button"
                  className="mt-2 rounded-lg border border-current/20 px-3 py-2 text-sm"
                  onClick={() => setShowTranslation((shown) => !shown)}
                >
                  {showTranslation ? t("pageTools.showOriginal") : t("pageTools.showTranslation")}
                </button>
              )}
            </section>
          )}
          <article
            className="reader-content"
            style={{ fontFamily: family, fontSize: `${size}px`, lineHeight: 1.7 }}
            onClick={(event) => {
              const address = linkAt(event.target);
              if (address) openLink(address);
              else if (lookupOn) setLookup(lookupFromClick(event, locale));
            }}
            onKeyDown={(event) => {
              const address = event.key === "Enter" ? linkAt(event.target) : null;
              if (address) openLink(address);
            }}
          >
            {showTranslation && translatedText !== null ? (
              translatedText
                .split(/\n{2,}/)
                .map((paragraph, index) => <p key={index}>{paragraph}</p>)
            ) : (
              <div
                dangerouslySetInnerHTML={{ __html: sanitizeArticleHtml(article.html, sourceUrl) }}
              />
            )}
          </article>
          {lookup && (
            <GlossCard
              key={`${lookup.word}\n${lookup.sentence}`}
              lookup={lookup}
              sourceUrl={sourceUrl}
              look={style}
              onClose={() => setLookup(null)}
            />
          )}
        </div>
        {tint !== "off" && (
          <div
            aria-hidden="true"
            className="pointer-events-none absolute inset-0 z-20 mix-blend-multiply"
            style={{ backgroundColor: READER_TINTS[tint] }}
          />
        )}
      </div>
      <footer className="shrink-0 border-t border-current/15 px-3 pt-2">
        <div className="flex items-center justify-between gap-2">
          <div role="group" aria-label={t("settings.readingFont")} className="flex gap-1">
            {(
              [
                ["off", t("settings.readingFontOff")],
                ["opendyslexic", "OpenDyslexic"],
                ["hyperlegible", "Atkinson"],
              ] as const
            ).map(([value, label]) => (
              <button
                key={value}
                type="button"
                aria-pressed={font === value}
                className="rounded-lg px-2 py-1.5 text-xs aria-pressed:bg-black/15"
                onClick={() => setFont(value)}
              >
                {label}
              </button>
            ))}
          </div>
          <div role="group" aria-label={t("reader.textSize")} className="flex items-center gap-1">
            <button
              type="button"
              aria-label={`${t("reader.textSize")} −`}
              disabled={size <= 14}
              className="size-8 rounded-lg text-sm disabled:opacity-40"
              onClick={() => setSize((current) => Math.max(14, current - 2))}
            >
              A−
            </button>
            <button
              type="button"
              aria-label={`${t("reader.textSize")} +`}
              disabled={size >= 30}
              className="size-8 rounded-lg text-base disabled:opacity-40"
              onClick={() => setSize((current) => Math.min(30, current + 2))}
            >
              A+
            </button>
          </div>
        </div>
        <div
          role="group"
          aria-label={t("reader.theme")}
          className="mt-1 grid grid-cols-3 gap-1 rounded-xl border border-current/15 p-1"
        >
          {(
            [
              ["light", "settings.themeLight"],
              ["sepia", "settings.darkSepia"],
              ["dark", "settings.themeDark"],
            ] as const
          ).map(([value, label]) => (
            <button
              key={value}
              type="button"
              aria-pressed={theme === value}
              className="rounded-lg py-1.5 text-xs aria-pressed:bg-black/15"
              onClick={() => setTheme(value)}
            >
              {t(label)}
            </button>
          ))}
        </div>
      </footer>
    </section>,
    document.body,
  );
}

/** The page's own actions that a browser's menu has: find, pick an element, share, desktop site, clear site data. */
export function PageTools({ onDone }: { onDone: () => void }) {
  const t = useT();
  const page = useApp(selectPage);
  const isDesktopApp = useApp((s) => s.desktop);
  const incognitoActive = useApp((s) => s.incognito.active);
  const sheetTools = useApp((s) => s.state?.sheetTools ?? null);
  const [panel, setPanel] = useState<"site" | "more" | null>(null);
  const tools = useRef<HTMLDivElement>(null);
  // An opened panel grows below the row; bring it into view inside the scrolling sheet.
  useEffect(() => {
    if (panel) tools.current?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }, [panel]);
  const desktopSites = useApp((s) => s.state?.desktopSites ?? NO_SITES);
  const setSiteDesktop = useApp((s) => s.setSiteDesktop);
  const pageZooms = useApp((s) => s.state?.pageZooms ?? NO_PAGE_ZOOMS);
  const setPageZoom = useApp((s) => s.setPageZoom);
  const adBlockOn = useApp((s) => s.state?.adBlock ?? true);
  const adBlockDisabledSites = useApp((s) => s.state?.adBlockDisabledSites ?? NO_SITES);
  const setSiteAdBlockDisabled = useApp((s) => s.setSiteAdBlockDisabled);
  const systemLinksOn = useApp((s) => s.state?.systemLinks ?? true);
  const systemLinkDisabledSites = useApp((s) => s.state?.systemLinkDisabledSites ?? NO_SITES);
  const setSiteSystemLinkDisabled = useApp((s) => s.setSiteSystemLinkDisabled);
  const assistantRewriteEnabled = useApp((s) => s.state?.assistantRewrite ?? true);
  const assistantRewriteDisabledSites = useApp(
    (s) => s.state?.assistantRewriteDisabledSites ?? NO_SITES,
  );
  const translationExcludedSites = useApp((s) => s.state?.pageTranslateExcludedSites ?? NO_SITES);
  const openFind = useFind((s) => s.openBar);
  const openAudit = useAudit((s) => s.openPanel);
  const startPicker = usePicker((s) => s.start);
  const [notice, setNotice] = useState<string | null>(null);
  const [showIdentity, setShowIdentity] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [clearCaps, setClearCaps] = useState<ClearCapabilities | null>(null);
  useEffect(() => {
    pageTools
      .clearCapabilities()
      .then(setClearCaps)
      .catch(() => setClearCaps(null));
  }, []);
  const [capture, setCapture] = useState<CaptureCapabilities | null>(null);
  useEffect(() => {
    pageTools.captureCapabilities().then(setCapture, () => setCapture(null));
  }, []);
  const captureChoices = pageCaptureChoices(capture, incognitoActive);

  const [fillCount, setFillCount] = useState(0);
  const [choices, setChoices] = useState<VaultLogin[] | null>(null);
  const [savedPage, setSavedPage] = useState<OfflinePage | null>(null);
  const [savedPages, setSavedPages] = useState<OfflinePage[]>([]);
  const [readingSaved, setReadingSaved] = useState(false);
  const [showSavedPages, setShowSavedPages] = useState(false);
  const [showSnippets, setShowSnippets] = useState(false);
  const [showQr, setShowQr] = useState(false);
  const [showRewrite, setShowRewrite] = useState(false);
  const [showPageTranslate, setShowPageTranslate] = useState(false);
  const pageTranslated = usePageTranslate((state) => state.translated);
  const restorePage = usePageTranslate((state) => state.restore);
  const resetTranslation = usePageTranslate((state) => state.reset);
  const previousUrl = useRef<string | null>(null);
  const [articleResult, setArticleResult] = useState<{
    url: string;
    article: ReaderArticle;
  } | null>(null);
  const [readingUrl, setReadingUrl] = useState<string | null>(null);
  const accessibility = useApp((s) => s.state?.accessibility);

  const url = page?.url ?? null;
  useEffect(() => {
    if (previousUrl.current !== null && url !== null && previousUrl.current !== url) {
      resetTranslation();
    }
    previousUrl.current = url;
  }, [url, resetTranslation]);
  const article = articleResult?.url === url ? articleResult.article : null;
  const web = url !== null && /^https?:\/\//i.test(url);
  const savedPageForUrl = !incognitoActive && savedPage?.url === url ? savedPage : null;
  const reading = readingUrl !== null && readingUrl === url;
  const site = web ? siteOf(url) : null;
  const desktopOn = site !== null && desktopSites.includes(site);
  const pageZoom = site ? (pageZooms[site] ?? 100) : 100;
  const darkMode = useApp((s) => s.state?.darkMode);
  const darkSites = useApp((s) => s.state?.darkSites);
  const setSiteDarkMode = useApp((s) => s.setSiteDarkMode);
  const grayscaleSites = useApp((s) => s.state?.grayscaleSites);
  const setSiteGrayscale = useApp((s) => s.setSiteGrayscale);
  const autoplaySites = useApp((s) => s.state?.autoplaySites);
  const setSiteAutoplay = useApp((s) => s.setSiteAutoplay);
  const hoverPreviewSites = useApp((s) => s.state?.hoverPreviewSites);
  const setSiteHoverPreview = useApp((s) => s.setSiteHoverPreview);
  const gpcSites = useApp((s) => s.state?.gpcSites);
  const setSiteGpc = useApp((s) => s.setSiteGpc);
  const videoControls = useApp((s) => s.state?.videoControls);
  const videoSites = useApp((s) => s.state?.videoSites);
  const setSiteVideoControls = useApp((s) => s.setSiteVideoControls);
  const openSiteSheet = useApp((s) => s.openSiteSheet);
  const darkChoice: "follow" | "on" | "off" =
    (site !== null ? darkSites?.[site]?.mode : undefined) ?? "follow";
  const videoChoice: "follow" | "on" | "off" =
    site !== null && videoSites?.[site]?.panel !== undefined
      ? videoSites[site].panel
        ? "on"
        : "off"
      : "follow";
  const siteName = site ?? "";
  const darkEffective = darkMode && site ? effectiveDark(darkMode, darkSites?.[site]) : null;
  const videoEffective =
    videoControls && site ? effectiveVideo(videoControls, videoSites?.[site]) : null;
  const fail = (error: unknown) => setNotice(describeError(error, t));
  const adBlockDisabled = site !== null && adBlockDisabledSites.includes(site);
  const toggleAdBlock = () => {
    if (!site) return;
    void setSiteAdBlockDisabled(site, !adBlockDisabled).catch(fail);
    onDone();
  };
  const systemLinkDisabled = site !== null && systemLinkDisabledSites.includes(site);

  useEffect(() => {
    let current = true;
    if (web && url) {
      offlineReading
        .forUrl(url)
        .then((saved) => current && setSavedPage(saved))
        .catch(() => current && setSavedPage(null));
    }
    offlineReading
      .list()
      .then((pages) => current && setSavedPages(pages))
      .catch(() => current && setSavedPages([]));
    return () => {
      current = false;
    };
  }, [url, web, incognitoActive]);

  // Asked when the sheet opens and again when the page has loaded: right after the address changed
  // the page has no text yet. A reader that is open keeps the article it shows.
  const open = useApp((s) => s.sheet === "assistant");
  const loading = page?.loading ?? false;
  useEffect(() => {
    if (!open || !web || !url || reading) return;
    let current = true;
    pageTools
      .readerExtract()
      .then((result) => current && setArticleResult(result ? { url, article: result } : null))
      .catch(() => current && setArticleResult(null));
    return () => {
      current = false;
    };
  }, [open, loading, url, web, reading]);

  // A number only, no owner check: it decides whether the fill button shows.
  useEffect(() => {
    let current = true;
    const count = web && url ? vault.countForPage(url) : Promise.resolve(0);
    count.then((found) => current && setFillCount(found)).catch(() => current && setFillCount(0));
    return () => {
      current = false;
    };
  }, [web, url]);
  const findMedia = async () => {
    try {
      const candidate = await pageTools.saveMediaCandidate();
      if (!candidate) {
        setNotice(t("pageTools.noMedia"));
        return;
      }
      const details = `${candidate.host} · ${candidate.kind}${candidate.size ? ` · ${candidate.size} bytes` : ""}`;
      const accepted = await confirmAction(`${t("pageTools.saveMedia")}\n${details}`, {
        confirmLabel: t("downloads.save"),
        cancelLabel: t("common.cancel"),
      });
      if (accepted) {
        await pageTools.saveMedia(candidate, { url: url ?? "", title: page?.title ?? "" });
        setNotice(t("pageTools.mediaQueued"));
      }
    } catch (error) {
      fail(error);
    }
  };
  const saveOffline = async () => {
    if (!url || !article) return;
    try {
      const saved = await offlineReading.save(url, article);
      setSavedPage(saved);
      setSavedPages(await offlineReading.list());
      setNotice(t("pageTools.savedForOffline"));
    } catch (error) {
      fail(error);
    }
  };

  const removeSaved = async (id: string) => {
    try {
      await offlineReading.remove(id);
      setSavedPages((pages) => pages.filter((saved) => saved.id !== id));
      setSavedPage((saved) => (saved?.id === id ? null : saved));
    } catch (error) {
      fail(error);
    }
  };

  if (showPageTranslate) {
    return <PageTranslate onBack={() => setShowPageTranslate(false)} />;
  }
  if (showSnippets && url) {
    return <SnippetPicker url={url} onBack={() => setShowSnippets(false)} onInserted={onDone} />;
  }
  if (showQr) {
    return <QrPanel url={url} onBack={() => setShowQr(false)} onDone={onDone} />;
  }
  if (showRewrite) {
    return <RewritePanel onBack={() => setShowRewrite(false)} />;
  }
  if (showSavedPages && !incognitoActive) {
    return (
      <PanelScreen
        title={t("pageTools.savedPages")}
        help={t("help.tool.savedPages")}
        onBack={() => setShowSavedPages(false)}
      >
        {savedPages.length ? (
          <Group>
            {savedPages.map((saved) => (
              <div key={saved.id} className="flex items-center gap-2 pe-2">
                <button
                  type="button"
                  className="min-h-11 min-w-0 flex-1 px-4 py-3 text-start active:bg-paper/[0.05]"
                  onClick={() => {
                    setSavedPage(saved);
                    setReadingSaved(true);
                    setShowSavedPages(false);
                  }}
                >
                  <span className="block truncate text-base font-medium">
                    {saved.article.title}
                  </span>
                  <span className="block truncate text-sm text-paper/55">{saved.url}</span>
                </button>
                <button
                  type="button"
                  className={quietButton}
                  onClick={() => void removeSaved(saved.id)}
                >
                  {t("common.remove")}
                </button>
              </div>
            ))}
          </Group>
        ) : (
          <p className="px-1 text-sm text-paper/60">{t("pageTools.savedEmpty")}</p>
        )}
      </PanelScreen>
    );
  }

  if (readingSaved && savedPage && !incognitoActive) {
    return (
      <ReaderView
        article={savedPage.article}
        sourceUrl={savedPage.url}
        offline
        font={accessibility?.font ?? "off"}
        tint={accessibility?.tint ?? "off"}
        onReturn={() => {
          setReadingSaved(false);
          onDone();
        }}
      />
    );
  }

  if (reading && article) {
    return (
      <ReaderView
        article={article}
        sourceUrl={articleResult?.url ?? ""}
        font={accessibility?.font ?? "off"}
        tint={accessibility?.tint ?? "off"}
        onReturn={() => {
          setReadingUrl(null);
          onDone();
        }}
      />
    );
  }

  const fillWith = async (id: string) => {
    if (!url) return;
    setChoices(null);
    try {
      const filled = await vault.fill(id, url);
      if (filled.password || filled.username) onDone();
      else setNotice(t("pageTools.fillNothing"));
    } catch (error) {
      fail(error);
    } finally {
      void vault.lock().catch(() => {});
    }
  };

  const fill = async () => {
    if (!url) return;
    setConfirming(false);
    setNotice(null);
    try {
      if (!(await vault.unlock(t("pageTools.fillReason")))) return;
      const matches = await vault.matches(url);
      if (matches.length === 1) await fillWith(matches[0].id);
      else if (matches.length > 1) setChoices(matches);
    } catch (error) {
      fail(error);
    }
  };

  const saveImage = (mode: CaptureMode) => {
    if (!web) return;
    setConfirming(false);
    pageTools
      .savePageImage(url, mode)
      .then((outcome) => {
        if (outcome !== "cancelled") onDone();
      })
      .catch(fail);
  };

  const share = () => {
    if (!web) return;
    setConfirming(false);
    if (!isDesktopApp) {
      cleanOrKeep(url)
        .then((address) => {
          onDone();
          return pageTools.share(address, page?.title ?? null);
        })
        .catch(fail);
      return;
    }
    copyCleanAddress(url)
      .then(() => setNotice(t("pageTools.linkCopied")))
      .catch(fail);
  };

  const renderTool = (id: SheetTool): ReactNode => {
    switch (id) {
      case "find":
        return (
          <button
            type="button"
            disabled={!web}
            className={tool}
            onClick={() => {
              openFind();
              onDone();
            }}
          >
            <SearchIcon />
            <span className="line-clamp-2 break-words text-center leading-tight">
              {t("pageTools.find")}
            </span>
          </button>
        );
      case "saveMedia":
        return web ? (
          <button
            type="button"
            className={tool}
            onClick={() => void findMedia().then(() => undefined)}
          >
            <DownloadIcon />
            <span className="line-clamp-2 break-words text-center leading-tight">
              {t("pageTools.saveMedia")}
            </span>
          </button>
        ) : null;
      case "pickElement":
        return (
          <button
            type="button"
            disabled={!web}
            className={tool}
            onClick={() => {
              void startPicker();
              onDone();
            }}
          >
            <PickElementIcon />
            <span className="line-clamp-2 break-words text-center leading-tight">
              {t("pageTools.pickElement")}
            </span>
          </button>
        );
      case "audit":
        return (
          <button
            type="button"
            disabled={!web}
            className={tool}
            onClick={() => {
              openAudit();
              onDone();
            }}
          >
            <CheckIcon />
            <span className="line-clamp-2 break-words text-center leading-tight">
              {t("pageTools.audit")}
            </span>
          </button>
        );
      case "reader":
        return article ? (
          <button type="button" className={tool} onClick={() => url && setReadingUrl(url)}>
            <ReaderIcon />
            <span className="line-clamp-2 break-words text-center leading-tight">
              {t("pageTools.reader")}
            </span>
          </button>
        ) : null;
      case "saveOffline":
        return !incognitoActive && article ? (
          <button type="button" className={tool} onClick={() => void saveOffline()}>
            <SaveOfflineIcon />
            <span className="line-clamp-2 break-words text-center leading-tight">
              {savedPage ? t("pageTools.savedOffline") : t("pageTools.saveOffline")}
            </span>
          </button>
        ) : null;
      case "savedPages":
        return incognitoActive ? null : (
          <>
            {savedPageForUrl && (
              <button type="button" className={tool} onClick={() => setReadingSaved(true)}>
                <ReaderIcon />
                <span className="line-clamp-2 break-words text-center leading-tight">
                  {t("pageTools.openSavedCopy")}
                </span>
              </button>
            )}
            <button type="button" className={tool} onClick={() => setShowSavedPages(true)}>
              <SavedPagesIcon />
              <span className="line-clamp-2 break-words text-center leading-tight">
                {t("pageTools.savedPages")}
              </span>
            </button>
          </>
        );
      case "snippets":
        return web && url ? (
          <button type="button" className={tool} onClick={() => setShowSnippets(true)}>
            <SnippetsIcon />
            <span className="line-clamp-2 break-words text-center leading-tight">
              {t("pageTools.snippets")}
            </span>
          </button>
        ) : null;
      case "qrCode":
        return (
          <button type="button" className={tool} onClick={() => setShowQr(true)}>
            <QrIcon />
            <span className="line-clamp-2 break-words text-center leading-tight">
              {t("pageTools.qrCode")}
            </span>
          </button>
        );
      case "rewrite":
        return web &&
          assistantRewriteEnabled &&
          (!site || !assistantRewriteDisabledSites.includes(site)) ? (
          <button type="button" className={tool} onClick={() => setShowRewrite(true)}>
            <RewriteIcon />
            <span className="line-clamp-2 break-words text-center leading-tight">
              {t("pageTools.rewrite")}
            </span>
          </button>
        ) : null;
      case "pageTranslate":
        return web && url && !translationExcludedSites.includes(site ?? "") ? (
          <button
            type="button"
            className={tool}
            onClick={() => (pageTranslated ? void restorePage() : setShowPageTranslate(true))}
          >
            <TranslateIcon />
            <span className="line-clamp-2 break-words text-center leading-tight">
              {t(pageTranslated ? "pageTools.pageTranslateRestore" : "pageTools.pageTranslate")}
            </span>
          </button>
        ) : null;
      case "share":
        return (
          <button type="button" disabled={!web} className={tool} onClick={share}>
            <ShareIcon />
            <span className="line-clamp-2 break-words text-center leading-tight">
              {t(isDesktopApp ? "pageTools.copyLink" : "pageTools.share")}
            </span>
          </button>
        );
      case "saveImage":
        return captureChoices.includes("visible") ? (
          <button
            type="button"
            disabled={!web}
            className={tool}
            onClick={() => saveImage("visible")}
          >
            <ImageIcon />
            <span className="line-clamp-2 break-words text-center leading-tight">
              {t("pageTools.saveImage")}
            </span>
          </button>
        ) : null;
      case "saveFullPage":
        return captureChoices.includes("fullPage") ? (
          <button
            type="button"
            disabled={!web}
            className={tool}
            onClick={() => saveImage("fullPage")}
          >
            <FullPageImageIcon />
            <span className="line-clamp-2 break-words text-center leading-tight">
              {t("pageTools.saveFullPage")}
            </span>
          </button>
        ) : null;
      case "myDetails":
        return web ? (
          <button
            type="button"
            className={tool}
            onClick={() => {
              setConfirming(false);
              setNotice(null);
              setShowIdentity(true);
            }}
          >
            <IdentityIcon />
            <span className="line-clamp-2 break-words text-center leading-tight">
              {t("pageTools.myDetails")}
            </span>
          </button>
        ) : null;
      case "fill":
        return fillCount > 0 ? (
          <button type="button" className={tool} onClick={() => void fill()}>
            <KeyIcon />
            <span className="line-clamp-2 break-words text-center leading-tight">
              {t("pageTools.fill")}
            </span>
          </button>
        ) : null;
      case "desktop":
        return !isDesktopApp ? (
          <button
            type="button"
            disabled={!site}
            className={tool}
            onClick={() => {
              if (site) void setSiteDesktop(site, !desktopOn);
              setConfirming(false);
              onDone();
            }}
          >
            {desktopOn ? <MobileIcon /> : <DesktopIcon />}
            <span className="line-clamp-2 break-words text-center leading-tight">
              {t(desktopOn ? "pageTools.mobileSite" : "pageTools.desktopSite")}
            </span>
          </button>
        ) : null;
      case "clearData":
        return clearCaps && (clearCaps.allSites || (clearCaps.oneSite && site)) ? (
          <button
            type="button"
            aria-expanded={confirming}
            className={`${tool} ${confirming ? "text-warn" : ""}`}
            onClick={() => {
              setPanel(null);
              setConfirming((now) => !now);
            }}
          >
            <TrashIcon />
            <span className="line-clamp-2 break-words text-center leading-tight">
              {t("pageTools.clearData")}
            </span>
          </button>
        ) : null;
    }
  };

  return (
    <div ref={tools} className="mt-2 border-t border-hair pt-1">
      <div className="flex items-start">
        {SHEET_TOOLS.filter((id) => sheetToolShown(id, sheetTools)).map((id) => (
          <Fragment key={id}>{renderTool(id)}</Fragment>
        ))}
        <button
          type="button"
          disabled={!site}
          aria-expanded={panel === "site"}
          className={tool}
          onClick={() => setPanel((open) => (open === "site" ? null : "site"))}
        >
          <GlobeIcon />
          <span className="line-clamp-2 break-words text-center leading-tight">
            {t("pageTools.thisSite")}
          </span>
        </button>
        <button
          type="button"
          aria-expanded={panel === "more"}
          className={tool}
          onClick={() => setPanel((open) => (open === "more" ? null : "more"))}
        >
          <MoreIcon />
          <span className="line-clamp-2 break-words text-center leading-tight">
            {t("pageTools.more")}
          </span>
        </button>
      </div>
      {panel === "more" && (
        <div className="mt-1 border-t border-hair pt-1">
          <div className="flex items-center justify-between ps-3 pe-1">
            <span className="text-xs font-medium uppercase tracking-wide text-paper/55">
              {t("pageTools.more")}
            </span>
            <ToolHelp />
          </div>
          <div className="grid grid-cols-3 gap-y-0.5 px-1">
            {SHEET_TOOLS.filter((id) => !sheetToolShown(id, sheetTools)).map((id) => (
              <Fragment key={id}>{renderTool(id)}</Fragment>
            ))}
          </div>
          <div className="mt-1 border-t border-hair pt-1">
            <button
              type="button"
              disabled={!web}
              className="flex min-h-11 w-full items-center gap-3 rounded-xl px-3 text-sm text-paper/80 hover:bg-paper/[0.06] active:bg-paper/[0.08] disabled:opacity-30"
              onClick={() => pageTools.print().then(onDone).catch(fail)}
            >
              <PrintIcon />
              {t("pageTools.printPdf")}
            </button>
            {captureChoices.includes("fullPage") && (
              <p className="px-3 pb-1 text-xs leading-snug text-paper/55">
                {t("pageTools.fullPageSticky")}
              </p>
            )}
          </div>
        </div>
      )}
      {panel === "site" && (
        <>
          {site && (
            <h3 className="px-2 pt-2 text-xs font-medium uppercase tracking-wide text-paper/55">
              {t("pageTools.thisSite")}
            </h3>
          )}
          <div className="mt-1 flex items-center gap-2 px-3 py-1">
            <span className="me-auto text-xs text-paper/60">{t("pageTools.zoom")}</span>
            <button
              type="button"
              aria-label={t("pageTools.zoomOut")}
              disabled={!site || pageZoom <= 50}
              className="rounded-lg px-3 py-1.5 text-sm text-paper/80 active:bg-paper/[0.08] disabled:opacity-30"
              onClick={() => site && void setPageZoom(site, pageZoom - 10)}
            >
              A−
            </button>
            <button
              type="button"
              aria-label={t("pageTools.zoomReset")}
              disabled={!site || pageZoom === 100}
              className="min-w-12 rounded-lg px-2 py-1.5 text-xs text-paper/70 active:bg-paper/[0.08] disabled:opacity-30"
              onClick={() => site && void setPageZoom(site, 100)}
            >
              {pageZoom}%
            </button>
            <button
              type="button"
              aria-label={t("pageTools.zoomIn")}
              disabled={!site || pageZoom >= 300}
              className="rounded-lg px-3 py-1.5 text-sm text-paper/80 active:bg-paper/[0.08] disabled:opacity-30"
              onClick={() => site && void setPageZoom(site, pageZoom + 10)}
            >
              A+
            </button>
          </div>
          {site && darkMode && darkSites && (
            <section className="mt-2 border-t border-hair pt-2">
              <h3 className="px-2 pb-1 text-xs font-medium text-paper/70">
                {t("settings.darkMode")}
              </h3>
              <Segmented
                label={t("favorites.darkModeLabel", { site: siteName })}
                value={darkChoice}
                options={[
                  { value: "follow", label: t("favorites.darkFollow") },
                  { value: "on", label: t("favorites.darkOn") },
                  { value: "off", label: t("favorites.darkOff") },
                ]}
                onChange={(value) =>
                  void setSiteDarkMode(site, {
                    ...darkSites[site],
                    mode: value === "follow" ? undefined : value,
                  })
                }
              />
              <p className="px-2 pt-1 text-xs text-paper/55">
                {t(
                  darkEffective?.enabled
                    ? "favorites.darkEffectiveOn"
                    : "favorites.darkEffectiveOff",
                )}
              </p>
              <button
                type="button"
                className="mt-1 flex w-full items-center justify-between rounded-xl px-3 py-2 text-start text-xs text-paper/70 active:bg-paper/[0.08]"
                onClick={() => openSiteSheet("site-dark-mode", site, siteName)}
              >
                <span>{t("pageTools.darkPageSettings")}</span>
                <ArrowIcon />
              </button>
            </section>
          )}
          {site && grayscaleSites && (
            <section className="mt-2 border-t border-hair pt-2">
              <h3 className="px-2 pb-1 text-xs font-medium text-paper/70">
                {t("settings.grayscale")}
              </h3>
              <Segmented
                label={t("favorites.grayscaleLabel", { site: siteName })}
                value={grayscaleSites[site] ?? "follow"}
                options={[
                  { value: "follow", label: t("favorites.darkFollow") },
                  { value: "on", label: t("favorites.darkOn") },
                  { value: "off", label: t("favorites.darkOff") },
                ]}
                onChange={(value) => void setSiteGrayscale(site, value === "follow" ? null : value)}
              />
            </section>
          )}
          {site && autoplaySites && (
            <section className="mt-2 border-t border-hair pt-2">
              <h3 className="px-2 pb-1 text-xs font-medium text-paper/70">
                {t("settings.autoplay")}
              </h3>
              <Segmented
                label={t("favorites.autoplayLabel", { site: siteName })}
                value={autoplaySites[site] ?? "follow"}
                options={[
                  { value: "follow", label: t("favorites.darkFollow") },
                  { value: "allow", label: t("settings.autoplayAllow") },
                  { value: "ask", label: t("settings.autoplayAsk") },
                ]}
                onChange={(value) => void setSiteAutoplay(site, value === "follow" ? null : value)}
              />
            </section>
          )}
          {isDesktopApp && site && hoverPreviewSites && (
            <section className="mt-2 border-t border-hair pt-2">
              <h3 className="px-2 pb-1 text-xs font-medium text-paper/70">
                {t("settings.hoverPreview")}
              </h3>
              <Segmented
                label={t("favorites.hoverPreviewLabel", { site: siteName })}
                value={hoverPreviewSites[site] ?? "follow"}
                options={[
                  { value: "follow", label: t("favorites.darkFollow") },
                  { value: "off", label: t("settings.hoverPreviewOff") },
                  { value: "hover", label: t("settings.hoverPreviewHover") },
                  { value: "key", label: t("settings.hoverPreviewKey") },
                ]}
                onChange={(value) =>
                  void setSiteHoverPreview(site, value === "follow" ? null : value)
                }
              />
            </section>
          )}
          {site && gpcSites && (
            <section className="mt-2 border-t border-hair pt-2">
              <h3 className="px-2 pb-1 text-xs font-medium text-paper/70">{t("settings.gpc")}</h3>
              <Segmented
                label={t("favorites.gpcLabel", { site: siteName })}
                value={gpcSites[site] ?? "follow"}
                options={[
                  { value: "follow", label: t("favorites.darkFollow") },
                  { value: "off", label: t("common.off") },
                  { value: "on", label: t("common.on") },
                ]}
                onChange={(value) => void setSiteGpc(site, value === "follow" ? null : value)}
              />
            </section>
          )}
          {site && videoControls && videoSites && (
            <section className="mt-2 border-t border-hair pt-2">
              <h3 className="px-2 pb-1 text-xs font-medium text-paper/70">
                {t("settings.videoControls")}
              </h3>
              <Segmented
                label={t("favorites.videoPanelLabel", { site: siteName })}
                value={videoChoice}
                options={[
                  { value: "follow", label: t("favorites.darkFollow") },
                  { value: "on", label: t("favorites.darkOn") },
                  { value: "off", label: t("favorites.darkOff") },
                ]}
                onChange={(value) =>
                  void setSiteVideoControls(site, {
                    ...videoSites[site],
                    panel: value === "follow" ? undefined : value === "on",
                  })
                }
              />
              {videoEffective && (
                <p className="px-2 pt-1 text-xs text-paper/55">
                  {t(videoEffective.panel ? "pageTools.videoPanelOn" : "pageTools.videoPanelOff")}
                </p>
              )}
              <button
                type="button"
                className="mt-1 flex w-full items-center justify-between rounded-xl px-3 py-2 text-start text-xs text-paper/70 active:bg-paper/[0.08]"
                onClick={() => openSiteSheet("site-video", site, siteName)}
              >
                <span>{t("pageTools.videoPageSettings")}</span>
                <ArrowIcon />
              </button>
            </section>
          )}
          {site && (
            <section className="mt-2 border-t border-hair pt-1">
              <Switch
                label={t("rewrite.switch")}
                description={t("rewrite.switchSiteNote")}
                checked={!assistantRewriteDisabledSites.includes(site)}
                disabled={!assistantRewriteEnabled}
                onChange={(on) =>
                  void library
                    .setAssistantRewriteDisabledSite(site, !on)
                    .then(() => useApp.getState().load())
                    .catch(fail)
                }
              />
            </section>
          )}
          {site && (
            <section className="mt-2 border-t border-hair pt-1">
              <Switch
                label={t("pageTools.translateNever")}
                description={t("pageTools.translateNeverNote")}
                checked={translationExcludedSites.includes(site)}
                onChange={(excluded) =>
                  void library
                    .setPageTranslateExcludedSite(site, excluded)
                    .then(() => {
                      if (excluded && pageTranslated) void restorePage();
                      return useApp.getState().load();
                    })
                    .catch(fail)
                }
              />
            </section>
          )}
          {site && (
            <section className="mt-2 border-t border-hair pt-1">
              <Switch
                label={t("pageTools.adBlockOff")}
                description={t(
                  adBlockOn ? "pageTools.adBlockOffNote" : "pageTools.adBlockGlobalOffNote",
                )}
                checked={adBlockDisabled}
                disabled={!adBlockOn}
                onChange={toggleAdBlock}
              />
            </section>
          )}
          {site && (
            <section className="mt-2 border-t border-hair pt-1">
              <Switch
                label={t("settings.systemLinks")}
                description={t("settings.systemLinksNote")}
                checked={!systemLinkDisabled}
                disabled={!systemLinksOn}
                onChange={(on) => void setSiteSystemLinkDisabled(site, !on).catch(fail)}
              />
            </section>
          )}
          <SitePermissions />

          <PageSecurityStatus
            url={url}
            painted={page?.painted ?? false}
            failed={page?.failureReason !== null && page?.failureReason !== undefined}
          />
        </>
      )}
      {choices && (
        <div role="group" aria-label={t("pageTools.fillChoose")} className="mt-1 flex flex-col">
          {choices.map((login) => (
            <button
              key={login.id}
              type="button"
              className="truncate rounded-xl px-3 py-2 text-start text-sm text-paper/85 active:bg-paper/[0.08]"
              onClick={() => void fillWith(login.id)}
            >
              {login.username || login.origin}
            </button>
          ))}
        </div>
      )}
      {showIdentity && web && url !== null && (
        <IdentityPanel
          url={url}
          onFilled={(count) => {
            setShowIdentity(false);
            if (count) onDone();
            else setNotice(t("identity.nothingFilled"));
          }}
          onCancel={() => setShowIdentity(false)}
          onError={fail}
        />
      )}
      {confirming && site && clearCaps && (
        <ClearDataPanel
          caps={clearCaps}
          site={site}
          onCancel={() => setConfirming(false)}
          onCleared={() => {
            setConfirming(false);
            setNotice(null);
            onDone();
          }}
          onError={fail}
        />
      )}
      {notice && (
        <p role="status" className="px-2 pt-1 text-xs leading-snug text-paper/60">
          {notice}
        </p>
      )}
    </div>
  );
}
