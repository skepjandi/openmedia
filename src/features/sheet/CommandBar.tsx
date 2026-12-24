import { PageTools } from "./PageTools";
import { canStepBack } from "../web/sessions";
import { useEffect, useRef, useState, type FormEvent } from "react";
import { useKeyboardArea } from "./useKeyboardArea";
import {
  appError,
  selectOpenDashboard,
  selectPage,
  selectQuickFavorites,
  selectSheetShown,
  useApp,
} from "../../app/store";
import { describeError } from "../../i18n/errors";
import { useT } from "../../i18n/useT";
import { displayHost, isFavoriteSite, toggleSiteFavorite } from "../../shared/favorites";
import { keyboard, siteView, type CustomSearchEngine, type InputMode } from "../../shared/ipc";
import {
  ArrowIcon,
  BackIcon,
  CloseIcon,
  ForwardIcon,
  ProIcon,
  ReloadIcon,
  StarIcon,
} from "../../shared/icons";
import { siteOf } from "../../shared/site";
import { ChatPane } from "../ai/ChatPane";
import { selectActiveChat, useChat } from "../ai/chatStore";
import { INPUT_MODES, maxRequestLength, openingMode, routeInput } from "../ai/route";
import { assistant as assistantIpc, type HubProposal } from "../ai/ipc";
import { CollectorChatPane } from "../collectors/CollectorChatPane";
import { useCollectorChat } from "../collectors/collectorChatStore";
import { DataChatPane } from "../collectors/DataChatPane";
import { useDataChat, selectDataChat } from "../collectors/dataChatStore";
import { useEntitlementStore } from "../paywall/store";
import { DEFAULT_SEARCH_ENGINE } from "../../shared/searchEngines";
import { moveRovingFocus, rovingStop } from "../../shared/roving";

const primary =
  "rounded-full bg-accent px-5 py-2.5 text-sm font-semibold text-on-accent disabled:opacity-40";
const quiet =
  "rounded-full border border-hair px-4 py-2.5 text-sm font-medium text-paper/85 disabled:opacity-40";

const EMPTY_CUSTOM_SEARCH_ENGINES: CustomSearchEngine[] = [];

/** Opens from the top so the keyboard never covers it. Addresses open directly; other text is a request for the assistant. */
export function CommandBar() {
  const open = useApp((s) => s.sheet === "assistant");
  const page = useApp(selectPage);
  const closeSheet = useApp((s) => s.closeSheet);
  const openAddress = useApp((s) => s.openAddress);
  const openSearch = useApp((s) => s.openSearch);
  const isPro = useEntitlementStore((s) => s.status === "pro");
  const searchEngine = useApp((s) => s.state?.searchEngine ?? DEFAULT_SEARCH_ENGINE);
  const customSearchEngines = useApp(
    (s) => s.state?.customSearchEngines ?? EMPTY_CUSTOM_SEARCH_ENGINES,
  );
  const activeCustomSearchEngine = useApp((s) => s.state?.activeCustomSearchEngine ?? null);
  const preferredMode = useApp((s) => s.state?.commandBarMode ?? "auto");
  const incognito = useApp((s) => s.incognito.active);
  const favorites = useApp(selectQuickFavorites);
  const saveNormalFavorites = useApp((s) => s.saveFavorites);
  const saveIncognitoFavorites = useApp((s) => s.saveIncognitoFavorites);
  const saveFavorites = incognito ? saveIncognitoFavorites : saveNormalFavorites;
  const aiState = useApp((s) => s.aiState);
  const assistant = useApp((s) => s.assistant);
  const loadAi = useApp((s) => s.loadAi);
  const loadSites = useApp((s) => s.loadSites);
  const openSheet = useApp((s) => s.openSheet);
  const submitRequest = useApp((s) => s.submitRequest);
  const editRequest = useApp((s) => s.editRequest);
  const t = useT();
  const desktop = useApp((s) => s.desktop);
  const [notice, setNotice] = useState<string | null>(null);
  const [blocked, setBlocked] = useState(false);
  // The mode the user picked since the bar opened; `null` means the one chosen in Settings.
  const [modeChoice, setModeChoice] = useState<InputMode | null>(null);
  const [routeOverride, setRouteOverride] = useState<"search" | "chat" | null>(null);
  // The bar's text lives in the store, so "Ask again" can hand the request back for editing.
  const [historyOpen, setHistoryOpen] = useState(false);
  const text = assistant.status === "idle" ? assistant.draft : "";
  const assistantIdle = assistant.status === "idle";
  const collectorShown = useCollectorChat((s) => s.active) && assistantIdle;
  const collectorWorking = useCollectorChat((s) => s.working);
  const dashboard = useApp(selectOpenDashboard);
  // A dashboard page keeps the page below it mounted, so the bar must sit above that page.
  const overDashboardPage = useApp(selectSheetShown("collector-dashboard"));
  const askData = useDataChat((s) => s.ask);
  const setDataError = useDataChat((s) => s.setError);
  const dashboardChat = useDataChat(selectDataChat(dashboard?.id ?? ""));
  const dataWorking = dashboardChat.working;
  const collectorProposed = useCollectorChat((s) => s.proposal !== null);
  const beginCollector = useCollectorChat((s) => s.begin);
  const sendCollector = useCollectorChat((s) => s.send);
  const setCollectorError = useCollectorChat((s) => s.setError);
  const aiPreview = useApp((s) => s.state?.aiPreview ?? true);
  const sites = useApp((s) => s.sites);
  const [hubProposal, setHubProposal] = useState<HubProposal | null>(null);
  const [hubBusy, setHubBusy] = useState(false);
  const [hubError, setHubError] = useState<string | null>(null);
  const [hubSaved, setHubSaved] = useState<string | null>(null);
  const activeChat = useChat(selectActiveChat);
  const savedChats = useChat((s) => s.chats);
  const loadChats = useChat((s) => s.load);
  const focusChat = useChat((s) => s.focus);
  const startNewChat = useChat((s) => s.startNew);
  const resumedChats = useChat((s) => s.resumed);
  const pageAddress = page?.url ?? null;
  const chatDomain = pageAddress && /^https?:\/\//i.test(pageAddress) ? siteOf(pageAddress) : null;
  // A site that already has a chat opens the bar as a chat, so the next words continue it.
  const siteHasChat =
    (activeChat?.turns.length ?? 0) > 0 && activeChat?.domain === chatDomain && isPro;
  const mode: InputMode =
    modeChoice ??
    openingMode(preferredMode, { pro: isPro, siteHasChat, dashboard: dashboard !== null });
  const chatVisible = !assistantIdle || (isPro && chatDomain !== null && mode === "chat");
  // On a dashboard, Chat is a conversation about its data, unless a collector one is open.
  const dataChatFor =
    dashboard !== null && isPro && mode === "chat" && assistantIdle && !collectorShown
      ? dashboard
      : null;

  useEffect(() => {
    if (open) void loadAi();
  }, [open, loadAi]);

  useEffect(() => {
    if (open && isPro) void loadChats();
  }, [open, isPro, loadChats]);

  // Each opening starts from the mode chosen in Settings.
  const [wasOpen, setWasOpen] = useState(open);
  const [toolsGeneration, setToolsGeneration] = useState(0);
  if (wasOpen !== open) {
    setWasOpen(open);
    if (!open) setToolsGeneration((generation) => generation + 1);
    if (open) {
      setModeChoice(null);
      setRouteOverride(null);
    }
  }

  // A chat the user picked is shown whatever mode the bar opens in.
  const [seenResumed, setSeenResumed] = useState(resumedChats);
  if (seenResumed !== resumedChats) {
    setSeenResumed(resumedChats);
    setModeChoice(isPro ? "chat" : null);
    setHistoryOpen(false);
  }

  // Reopening the bar on a site continues that site's chat, unless a request is still running.
  useEffect(() => {
    if (open && assistantIdle) focusChat(chatDomain);
  }, [open, assistantIdle, chatDomain, focusChat, savedChats]);

  // The bar is hidden, not unmounted: a field that keeps focus keeps the keyboard up over the page.
  const barRef = useRef<HTMLElement>(null);
  useEffect(() => {
    const focused = document.activeElement;
    if (!open && focused instanceof HTMLElement && barRef.current?.contains(focused))
      focused.blur();
  }, [open]);

  // `autoFocus` only runs on mount, and the bar is kept mounted: focus the field on every opening.
  // On desktop a click in the page can leave the native keyboard with the site's webview, which a
  // DOM focus here cannot take back, so the shell is given it first.
  const inputRef = useRef<HTMLInputElement>(null);
  const body = useRef<HTMLDivElement>(null);
  const keyboardArea = useKeyboardArea(open);
  const keyboardHeight = keyboardArea?.height;
  // The field was focused without scrolling, so once the keyboard has shrunk the sheet, bring it back into view.
  useEffect(() => {
    if (keyboardHeight !== undefined) inputRef.current?.scrollIntoView({ block: "nearest" });
  }, [keyboardHeight]);
  // The sheet stays mounted while closed; each open starts from the top with the tools collapsed.
  useEffect(() => {
    if (!open) body.current?.scrollTo(0, 0);
  }, [open]);
  useEffect(() => {
    if (!open || !assistantIdle) return;
    const input = inputRef.current;
    if (!desktop) {
      input?.focus({ preventScroll: true });
      return;
    }
    void keyboard
      .focus("shell")
      .catch(() => undefined)
      .then(() => input?.focus({ preventScroll: true }));
  }, [open, assistantIdle, desktop]);

  // Link mode over a loaded page starts with that page's address, selected so typing replaces it.
  const showsLinkField = mode === "link" && dashboard === null && !collectorShown;
  useEffect(() => {
    if (!open || !showsLinkField || !pageAddress || chatDomain === null) return;
    const current = useApp.getState().assistant;
    if (current.status !== "idle" || current.draft !== "") return;
    editRequest(pageAddress);
    requestAnimationFrame(() => inputRef.current?.select());
  }, [open, showsLinkField, pageAddress, chatDomain, editRequest]);

  const routeFor = (inputMode: InputMode) =>
    routeInput(text, {
      ai: aiState,
      pageUrl: page?.url ?? null,
      pro: isPro,
      mode: inputMode,
      customSearchEngines,
      searchEngine,
      activeCustomSearchEngine,
      collector: collectorShown,
      dashboard: dashboard !== null,
    });
  const activeMode = mode === "auto" ? (routeOverride ?? mode) : mode;
  const autoRoute = mode === "auto" ? routeFor("auto") : null;
  const route = routeFor(activeMode);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    switch (route.kind) {
      case "empty":
        setNotice(null);
        setBlocked(false);
        return;
      case "address":
        editRequest("");
        setNotice(null);
        setBlocked(false);
        openAddress(route.url);
        return;
      case "search":
        editRequest("");
        setNotice(null);
        setBlocked(false);
        openSearch(route.url);
        return;
      case "notLink":
        setNotice(t("commandBar.notLink"));
        setBlocked(false);
        return;
      case "paywall":
        setNotice(null);
        setBlocked(false);
        openSheet("paywall");
        return;
      case "blocked":
        setNotice(
          route.reason === "noProvider"
            ? t("assistant.blockedNoProvider")
            : t("assistant.blockedNoPage"),
        );
        setBlocked(route.reason === "noProvider");
        return;
      case "request":
        setNotice(null);
        setBlocked(false);
        setHubProposal(null);
        setHubError(null);
        setHubSaved(null);
        void submitRequest(route.request);
        return;
      case "collector":
        setNotice(null);
        setBlocked(false);
        editRequest("");
        if (!collectorShown) beginCollector();
        sendCollector(route.request, {
          pageUrl: page?.url ?? null,
          // Typed into the page chat, the first message waits for a tap, whatever the setting says.
          preview: aiPreview || !collectorShown,
        }).catch((error: unknown) => setCollectorError(appError(error)));
        return;
      case "data":
        setBlocked(false);
        // Data read with the signed-in session waits for the card above the question.
        if (dashboardChat.readsSession === true && !dashboardChat.sessionDataOk) {
          setNotice(t("collectors.data.sessionNeeded"));
          return;
        }
        setNotice(null);
        editRequest("");
        if (dashboard)
          askData(dashboard.id, route.request, { preview: aiPreview }).catch((error: unknown) =>
            setDataError(dashboard.id, appError(error)),
          );
        return;
      case "hub":
        setNotice(null);
        setBlocked(false);
        setHubError(null);
        setHubSaved(null);
        setHubProposal(null);
        setHubBusy(true);
        editRequest("");
        void assistantIpc
          .buildHub(route.request)
          .then(setHubProposal)
          .catch((error: unknown) => setHubError(describeError(error, t)))
          .finally(() => setHubBusy(false));
        return;
    }
  };
  const replacingHub = hubProposal
    ? (sites.find((site) => site.recipeId === hubProposal.recipeId) ?? null)
    : null;

  const acceptHub = () => {
    if (!hubProposal) return;
    setHubBusy(true);
    setHubError(null);
    void assistantIpc
      .acceptHub(hubProposal.id)
      .then(async (saved) => {
        await loadSites();
        setHubProposal(null);
        setHubSaved(saved.name);
      })
      .catch((error: unknown) => setHubError(describeError(error, t)))
      .finally(() => setHubBusy(false));
  };

  const rejectHub = () => {
    if (!hubProposal) return;
    setHubBusy(true);
    setHubError(null);
    void assistantIpc
      .rejectHub(hubProposal.id)
      .then(() => setHubProposal(null))
      .catch((error: unknown) => setHubError(describeError(error, t)))
      .finally(() => setHubBusy(false));
  };

  const run = (action: () => Promise<void>) =>
    void action().catch((error: unknown) => setNotice(describeError(error, t)));

  // The live address, or the one the page was opened with until it reports its first state.
  const pageUrl = page?.url ?? page?.openedUrl ?? null;
  const site = pageUrl ? displayHost(pageUrl) : "";
  const favorited = pageUrl ? isFavoriteSite(favorites, pageUrl) : false;
  const starLabel = t(favorited ? "commandBar.removeFavorite" : "commandBar.addFavorite", {
    site,
  });

  const tool =
    "grid size-11 place-items-center rounded-full text-paper/80 hover:bg-paper/[0.08] disabled:opacity-25 desktop:size-9 desktop:rounded-lg";

  return (
    <div
      data-hit={open ? "" : undefined}
      onPointerDown={closeSheet}
      // The tap on the floating button opens the bar on `pointerup`; Android then sends the tap's
      // mouse press here, where it would take the focus from the field just opened. Cancelling the
      // button's `touchend` instead would also cancel the tap that gives this web view the focus.
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) event.preventDefault();
      }}
      className={`fixed inset-0 ${overDashboardPage ? "z-[60]" : "z-40"} desktop:transition-colors desktop:duration-150 ${open ? "desktop:bg-black/35 desktop:delay-50" : "pointer-events-none desktop:bg-black/0"}`}
    >
      <section
        ref={barRef}
        // Closed, it is only transparent: without this it stays over the page for VoiceOver and Tab.
        inert={!open}
        data-open={open}
        style={
          keyboardArea
            ? {
                top: `calc(${keyboardArea.top}px + var(--safe-top) + 8px)`,
                maxHeight: `calc(${keyboardArea.height}px - var(--safe-top) - 16px)`,
              }
            : undefined
        }
        onPointerDown={(event) => event.stopPropagation()}
        className="command-bar glass absolute inset-x-3 top-[calc(var(--safe-top)+8px)] flex max-h-[calc(100dvh-var(--safe-top)-var(--safe-bottom)-24px)] flex-col rounded-3xl p-3 desktop:top-[12vh] desktop:max-h-[76vh] desktop:mx-auto desktop:max-w-2xl desktop:rounded-2xl desktop:p-2.5 desktop:shadow-2xl"
      >
        <div ref={body} className="min-h-0 flex-1 overflow-y-auto overscroll-contain">
          {collectorShown ? (
            <div className="mb-3">
              <CollectorChatPane onExample={editRequest} />
            </div>
          ) : dataChatFor ? (
            <div className="mb-3">
              <DataChatPane
                collectorId={dataChatFor.id}
                name={dataChatFor.name}
                onExample={editRequest}
              />
            </div>
          ) : (
            chatVisible && (
              <div className="mb-3">
                <ChatPane
                  domain={chatDomain}
                  historyOpen={historyOpen}
                  onToggleHistory={() => setHistoryOpen((shown) => !shown)}
                  onNewChat={() => {
                    startNewChat(chatDomain);
                    setHistoryOpen(false);
                  }}
                />
              </div>
            )
          )}
          {assistant.status === "idle" && (
            <>
              <form onSubmit={submit} className="flex items-center gap-2">
                <input
                  ref={inputRef}
                  aria-label={t("commandBar.addressLabel")}
                  autoFocus={open}
                  autoCapitalize="none"
                  autoCorrect="off"
                  spellCheck={false}
                  inputMode={activeMode === "link" ? "url" : "search"}
                  maxLength={maxRequestLength(text, {
                    mode: activeMode,
                    collector: collectorShown,
                    dashboard: dashboard !== null,
                  })}
                  enterKeyHint="go"
                  placeholder={
                    collectorShown
                      ? t(
                          collectorProposed
                            ? "collectors.askForChanges"
                            : "collectors.assistantPrompt",
                        )
                      : dataChatFor
                        ? t("collectors.data.placeholder")
                        : t(`commandBar.placeholder.${activeMode}`)
                  }
                  value={text}
                  onChange={(event) => {
                    editRequest(event.target.value);
                    setRouteOverride(null);
                    setNotice(null);
                    setBlocked(false);
                  }}
                  className="min-w-0 flex-1 bg-transparent px-2 py-2 text-base text-paper outline-none placeholder:text-paper/40 desktop:py-2.5 desktop:text-lg"
                />
                {desktop && (
                  <kbd className="keycap" aria-hidden="true">
                    ↵
                  </kbd>
                )}
                <button
                  type="submit"
                  aria-label={t("commandBar.go")}
                  disabled={hubBusy || collectorWorking || dataWorking}
                >
                  <ArrowIcon />
                </button>
              </form>
              {mode === "auto" && autoRoute?.kind !== "empty" && !collectorShown && (
                <div className="mt-2 flex items-center gap-2 px-2" aria-live="polite">
                  <p className="min-w-0 flex-1 text-xs text-paper/65">
                    {t(
                      route.kind === "paywall"
                        ? "commandBar.autoAssistantPro"
                        : route.kind === "blocked"
                          ? route.reason === "noProvider"
                            ? "commandBar.autoAssistantNoProvider"
                            : "commandBar.autoAssistantNoPage"
                          : routeOverride
                            ? "commandBar.autoNow"
                            : route.kind === "address"
                              ? "commandBar.autoOpenLink"
                              : route.kind === "search"
                                ? "commandBar.autoSearch"
                                : "commandBar.autoAssistant",
                      {
                        destination:
                          route.kind === "address"
                            ? t("commandBar.autoLinkDestination")
                            : route.kind === "search"
                              ? t("commandBar.autoSearchDestination")
                              : t("commandBar.autoAssistantDestination"),
                      },
                    )}
                  </p>
                  {routeOverride ? (
                    <button
                      type="button"
                      className="shrink-0 rounded-full px-2 py-1 text-xs text-paper/75 active:bg-paper/[0.08]"
                      onClick={() => setRouteOverride(null)}
                    >
                      {t("commandBar.autoReset")}
                    </button>
                  ) : (
                    <button
                      type="button"
                      className="shrink-0 rounded-full px-2 py-1 text-xs text-accent active:bg-paper/[0.08]"
                      onClick={() => setRouteOverride(route.kind === "search" ? "chat" : "search")}
                    >
                      {t(
                        route.kind === "search"
                          ? "commandBar.autoAssistantInstead"
                          : "commandBar.autoSearchInstead",
                      )}
                    </button>
                  )}
                </div>
              )}

              {!collectorShown && (
                <div
                  role="radiogroup"
                  aria-label={t("commandBar.modeLabel")}
                  onKeyDown={(event) => moveRovingFocus(event, "radio")}
                  className="mt-2 flex gap-1 px-1"
                >
                  {INPUT_MODES.map((option, index) => {
                    // Chat uses the assistant; without Pro it opens the plans.
                    const locked = option === "chat" && !isPro;
                    return (
                      <button
                        key={option}
                        type="button"
                        role="radio"
                        aria-checked={mode === option}
                        tabIndex={rovingStop(index, INPUT_MODES.indexOf(mode))}
                        aria-disabled={locked}
                        data-testid={`commandBar.mode.${option}`}
                        onClick={() => {
                          setNotice(null);
                          setBlocked(false);
                          if (locked) openSheet("paywall");
                          else {
                            setModeChoice(option);
                            setRouteOverride(null);
                          }
                        }}
                        className={`flex flex-1 items-center justify-center gap-1.5 rounded-full px-3 py-1.5 text-sm font-medium ${
                          mode === option
                            ? "bg-accent text-on-accent"
                            : "text-paper/70 bg-paper/[0.06] hover:bg-paper/[0.1]"
                        } ${locked ? "opacity-45" : ""}`}
                      >
                        {t(`commandBar.mode.${option}`)}
                        {locked && <ProIcon size={12} />}
                      </button>
                    );
                  })}
                </div>
              )}
              {mode === "chat" &&
                !collectorShown &&
                (hubBusy || hubProposal || hubSaved || hubError) && (
                  <section className="mt-3 rounded-2xl border border-hair bg-paper/[0.03] p-3">
                    {hubBusy && (
                      <p role="status" className="text-sm text-paper/70">
                        {t("assistant.working")}
                      </p>
                    )}
                    {hubProposal && (
                      <>
                        <h2 className="text-base font-semibold text-paper">{hubProposal.name}</h2>
                        {hubProposal.summary && (
                          <p className="mt-1 text-sm text-paper/70">{hubProposal.summary}</p>
                        )}
                        {replacingHub && (
                          <p role="alert" className="mt-2 text-sm text-warning">
                            {t("library.update")}: {replacingHub.name}
                          </p>
                        )}
                        <ol className="mt-3 flex flex-col gap-2">
                          {hubProposal.tabs.map((tab) => (
                            <li
                              key={`${tab.sourceRecipeId}:${tab.url}`}
                              className="rounded-xl bg-paper/[0.04] px-3 py-2"
                            >
                              <p className="text-sm font-medium text-paper">
                                {tab.label} · {tab.host}
                              </p>
                              <p className="break-all text-xs text-paper/55">{tab.url}</p>
                              <p className="mt-1 text-xs text-paper/65">{tab.sourceRecipeName}</p>
                            </li>
                          ))}
                        </ol>
                        <p className="mt-2 text-xs leading-snug text-paper/55">
                          {t("recipes.hubNote")}
                        </p>
                        <div className="mt-3 flex justify-end gap-2">
                          <button
                            type="button"
                            className={quiet}
                            disabled={hubBusy}
                            onClick={rejectHub}
                          >
                            {t("assistant.reject")}
                          </button>
                          <button
                            type="button"
                            className={primary}
                            disabled={hubBusy}
                            onClick={acceptHub}
                          >
                            {t(replacingHub ? "library.update" : "assistant.accept")}
                          </button>
                        </div>
                      </>
                    )}
                    {hubSaved && !hubProposal && (
                      <div className="flex items-center justify-between gap-2">
                        <p role="status" className="text-sm text-paper">
                          {t("library.added")}: {hubSaved}
                        </p>
                        <button
                          type="button"
                          className={quiet}
                          onClick={() => openSheet("share-recipe")}
                        >
                          {t("library.shareRecipe")}
                        </button>
                      </div>
                    )}
                    {hubError && (
                      <p role="alert" className="mt-2 text-sm text-error">
                        {hubError}
                      </p>
                    )}
                  </section>
                )}

              <p className="min-h-4 px-2 pt-1 text-xs leading-snug text-paper/55">
                {notice ?? (page?.url ? new URL(page.url).host : "")}
                {blocked && (
                  <>
                    {" "}
                    <button
                      type="button"
                      onClick={() => openSheet("settings")}
                      className="font-medium text-accent"
                    >
                      {t("commandBar.openAiSettings")}
                    </button>
                  </>
                )}
              </p>
            </>
          )}

          <PageTools key={toolsGeneration} onDone={closeSheet} />
        </div>

        <div className="mt-2 flex shrink-0 items-center justify-between border-t border-hair pt-2">
          <div className="flex">
            <button
              type="button"
              aria-label={t("common.back")}
              disabled={!canStepBack(page)}
              className={tool}
              onClick={() => run(useApp.getState().goBack)}
            >
              <BackIcon />
            </button>
            <button
              type="button"
              aria-label={t("commandBar.forward")}
              disabled={!page?.canGoForward}
              className={tool}
              onClick={() => run(siteView.goForward)}
            >
              <ForwardIcon />
            </button>
            <button
              type="button"
              aria-label={t("commandBar.reload")}
              className={tool}
              onClick={() => run(siteView.reload)}
            >
              <ReloadIcon />
            </button>
          </div>
          <div className="flex items-center">
            <button
              type="button"
              aria-pressed={favorited}
              aria-label={starLabel}
              disabled={!pageUrl}
              className={`${tool} ${favorited ? "text-accent" : ""}`}
              onClick={() => {
                if (!pageUrl) return;
                void saveFavorites(toggleSiteFavorite(favorites, pageUrl));
              }}
            >
              <StarIcon filled={favorited} />
            </button>
            <button
              type="button"
              aria-label={t("commandBar.close")}
              className={
                desktop
                  ? "flex h-9 items-center gap-2 rounded-lg px-3 text-paper/80 hover:bg-paper/[0.08]"
                  : tool
              }
              onClick={closeSheet}
            >
              {desktop && (
                <kbd className="keycap" aria-hidden="true">
                  Esc
                </kbd>
              )}
              <CloseIcon />
            </button>
          </div>
        </div>
      </section>
    </div>
  );
}
