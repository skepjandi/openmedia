import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState, type FormEvent, type ReactNode } from "react";
import { selectPage, selectSettingsOpen, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { BackIcon, ForwardIcon, ReloadIcon } from "../../shared/icons";
import { siteView, type CustomSearchEngine } from "../../shared/ipc";
import { DEFAULT_SEARCH_ENGINE } from "../../shared/searchEngines";
import { canStepBack } from "../web/sessions";
import { useDesktopTabStripActive } from "./tabLayout";
import { useKeybindings } from "../keybindings/store";
import { TITLE_BAR_SIZE, addressTarget, shortAddress, titleBarActive } from "./titleBar";

const NO_ENGINES: CustomSearchEngine[] = [];

const tool =
  "grid size-8 shrink-0 place-items-center rounded-lg text-paper/70 hover:bg-paper/10 hover:text-paper disabled:pointer-events-none disabled:opacity-30";

function WindowIcon({ children }: { children: ReactNode }) {
  return (
    <svg
      width="10"
      height="10"
      viewBox="0 0 10 10"
      fill="none"
      stroke="currentColor"
      strokeWidth="1"
      aria-hidden="true"
    >
      {children}
    </svg>
  );
}

function WindowControls() {
  const t = useT();
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    const current = getCurrentWindow();
    const refresh = () => void current.isMaximized().then(setMaximized, () => undefined);
    refresh();
    const unlisten = current.onResized(refresh);
    return () => void unlisten.then((stop) => stop()).catch(() => undefined);
  }, []);

  const control =
    "grid h-full w-[46px] place-items-center text-paper/80 hover:bg-paper/10 hover:text-paper";
  return (
    <div className="flex h-full shrink-0">
      <button
        type="button"
        aria-label={t("titleBar.minimize")}
        title={t("titleBar.minimize")}
        className={control}
        onClick={() => void getCurrentWindow().minimize()}
      >
        <WindowIcon>
          <path d="M0 5h10" />
        </WindowIcon>
      </button>
      <button
        type="button"
        aria-label={maximized ? t("titleBar.restore") : t("titleBar.maximize")}
        title={maximized ? t("titleBar.restore") : t("titleBar.maximize")}
        className={control}
        onClick={() => void getCurrentWindow().toggleMaximize()}
      >
        <WindowIcon>
          {maximized ? (
            <>
              <path d="M2.5 2.5V.5h7v7h-2" />
              <rect x=".5" y="2.5" width="7" height="7" />
            </>
          ) : (
            <rect x=".5" y=".5" width="9" height="9" />
          )}
        </WindowIcon>
      </button>
      <button
        type="button"
        aria-label={t("commandBar.close")}
        title={t("commandBar.close")}
        className="grid h-full w-[46px] place-items-center text-paper/80 hover:bg-[#e81123] hover:text-white"
        onClick={() => void getCurrentWindow().close()}
      >
        <WindowIcon>
          <path d="M0 0l10 10M10 0L0 10" />
        </WindowIcon>
      </button>
    </div>
  );
}

/** The browser's address field: an address opens, anything else is searched. */
function AddressField() {
  const t = useT();
  const page = useApp(selectPage);
  const openAddress = useApp((s) => s.openAddress);
  const openSearch = useApp((s) => s.openSearch);
  const searchEngine = useApp((s) => s.state?.searchEngine ?? DEFAULT_SEARCH_ENGINE);
  const customSearchEngines = useApp((s) => s.state?.customSearchEngines ?? NO_ENGINES);
  const activeCustomSearchEngine = useApp((s) => s.state?.activeCustomSearchEngine ?? null);
  const input = useRef<HTMLInputElement>(null);
  // `null` while the field only shows the page's address; a string while it is being edited.
  const [draft, setDraft] = useState<string | null>(null);
  const address = page ? (page.url ?? page.openedUrl) : "";

  const finish = () => {
    setDraft(null);
    input.current?.blur();
  };
  const submit = (event: FormEvent) => {
    event.preventDefault();
    const target = addressTarget(draft ?? "", {
      searchEngine,
      customSearchEngines,
      activeCustomSearchEngine,
    });
    if (target) (target.kind === "address" ? openAddress : openSearch)(target.url);
    finish();
  };

  return (
    <form
      onSubmit={submit}
      className="flex h-8 w-full max-w-2xl items-center rounded-full bg-paper/[0.08] px-4 focus-within:ring-2 focus-within:ring-accent/60"
    >
      <input
        ref={input}
        type="text"
        inputMode="url"
        autoComplete="off"
        autoCapitalize="off"
        spellCheck={false}
        aria-label={t("titleBar.address")}
        placeholder={t("titleBar.address")}
        value={draft ?? shortAddress(address)}
        onFocus={(event) => {
          const field = event.currentTarget;
          setDraft(address);
          requestAnimationFrame(() => field.select());
        }}
        onBlur={() => setDraft(null)}
        onChange={(event) => setDraft(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Escape") finish();
        }}
        className="w-full min-w-0 bg-transparent text-sm text-paper outline-none placeholder:text-paper/45"
      />
    </form>
  );
}

function TitleBar() {
  const t = useT();
  const desktop = useApp((s) => s.desktop);
  const page = useApp(selectPage);
  const goBack = useApp((s) => s.goBack);
  const openSheet = useApp((s) => s.openSheet);
  const tabLayout = useKeybindings((s) => s.tabLayout);
  // Settings and its pages are the app's own, not the site's: the page's controls mean nothing there.
  const settingsOpen = useApp(selectSettingsOpen);
  // With the tab strip on, its own settings button is the one to use.
  const stripActive = useDesktopTabStripActive(desktop, tabLayout);
  const run = (action: () => Promise<unknown>) => void action().catch(() => undefined);

  return (
    <header
      data-desktop-title-bar=""
      data-hit="tight"
      data-tauri-drag-region="deep"
      className="fixed inset-x-0 top-0 z-[10000] flex items-center gap-1 border-b border-hair bg-ink pl-2 text-paper"
      style={{ height: TITLE_BAR_SIZE }}
    >
      {!settingsOpen && (
        <>
          <button
            type="button"
            aria-label={t("common.back")}
            title={t("common.back")}
            disabled={!canStepBack(page)}
            className={tool}
            onClick={() => run(goBack)}
          >
            <BackIcon />
          </button>
          <button
            type="button"
            aria-label={t("commandBar.forward")}
            title={t("commandBar.forward")}
            disabled={!page?.canGoForward}
            className={tool}
            onClick={() => run(siteView.goForward)}
          >
            <ForwardIcon />
          </button>
          <button
            type="button"
            aria-label={t("commandBar.reload")}
            title={t("commandBar.reload")}
            disabled={!page}
            className={tool}
            onClick={() => run(siteView.reload)}
          >
            <ReloadIcon />
          </button>
        </>
      )}
      <div
        data-tauri-drag-region="deep"
        className="flex min-w-0 flex-1 items-center justify-center px-2"
      >
        {!settingsOpen && <AddressField />}
      </div>
      {!stripActive && !settingsOpen && (
        <button
          type="button"
          aria-label={t("settings.title")}
          title={t("settings.title")}
          className={`${tool} text-xl leading-none`}
          onClick={() => openSheet("settings")}
        >
          ⚙
        </button>
      )}
      <WindowControls />
    </header>
  );
}

/** Windows and Linux only: the bar that replaces the system title bar, with the address field. */
export function DesktopTitleBar() {
  return titleBarActive() ? <TitleBar /> : null;
}
