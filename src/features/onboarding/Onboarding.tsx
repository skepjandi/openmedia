import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
} from "react";
import { useModalFocus } from "../../shared/useModalFocus";
import { appError, useApp } from "../../app/store";
import logoMark from "../../assets/logo-mark.svg";
import { useT } from "../../i18n/useT";
import type { MessageKey } from "../../i18n/messages";
import { QUICK_ACCESS_LIMIT } from "../../shared/favorites";
import { DEFAULT_SHEET_TOOLS, SHEET_TOOL_LIMIT, type SheetTool } from "../../shared/sheetTools";
import { isMac } from "../../shared/platform";
import {
  ChevronLeftIcon,
  HistoryIcon,
  IncognitoIcon,
  SlidersIcon,
  StatsIcon,
  TabsIcon,
} from "../../shared/icons";
import { useBackHandler } from "../back/useBackHandler";
import { actionLabel } from "../keybindings/actionList";
import { formatSequence } from "../keybindings/chord";
import { useBindings } from "../keybindings/useBindings";
import { onboarding } from "../library/ipc";
import { ProfileAvatar } from "../profiles/ProfileAvatar";
import { QuickAccessStep, type OptionsState } from "./QuickAccessStep";
import { SheetToolChoices } from "../sheet/SheetToolChoices";
import { ReportIssueLink } from "../settings/IssueSections";
import { useKeybindings } from "../keybindings/store";
import { LayoutChoiceStep } from "./LayoutChoiceStep";
import { toggleSelection } from "./selection";

interface DemoItemStyle extends CSSProperties {
  "--i": number;
  "--from-x": string;
  "--from-y": string;
}

function MiniButton({ pulsing }: { pulsing?: boolean }) {
  return (
    <span className="fab relative grid size-16 place-items-center rounded-full">
      {pulsing && (
        <span className="demo-ring absolute inset-0 rounded-full border-2 border-accent" />
      )}
      <img src={logoMark} alt="" className="relative size-10" />
    </span>
  );
}

function BrandVisual() {
  return (
    <div className="grid size-56 place-items-center">
      <div className="relative grid size-40 place-items-center rounded-[2.5rem] bg-white shadow-[0_20px_60px_rgb(6_175_248/0.25)]">
        <img src={logoMark} alt="" className="size-24" />
      </div>
    </div>
  );
}

function TapVisual() {
  const t = useT();
  return (
    <div className="relative grid size-56 place-items-center">
      <span className="demo-tap absolute size-14 rounded-full border-2 border-accent" />
      <MiniButton />
      <span className="absolute bottom-6 rounded-full border border-hair px-3 py-1 text-xs tracking-[0.14em] text-paper/70 uppercase">
        {t("onboarding.tap")}
      </span>
    </div>
  );
}

/** Offsets from the button's centre, in px. Favorites arc out; the tools stack above it. */
const DEMO_FAVORITES = [
  { label: "I", x: 70, y: -100 },
  { label: "F", x: 114, y: -50 },
  { label: "T", x: 128, y: 0 },
  { label: "R", x: 114, y: 50 },
  { label: "Y", x: 70, y: 100 },
];

const DEMO_CONTROLS = [
  { key: "incognito", icon: <IncognitoIcon />, y: -272 },
  { key: "usage", icon: <StatsIcon />, y: -230 },
  { key: "tabs", icon: <TabsIcon />, y: -188 },
  { key: "history", icon: <HistoryIcon />, y: -146 },
  { key: "profiles", icon: <ProfileAvatar profile={null} size={20} />, y: -104 },
  { key: "settings", icon: <SlidersIcon />, y: -62 },
];

const DEMO_BUTTON_CENTER = { x: 56, y: 300 };

function demoItemStyle(index: number, x: number, y: number, size: number): DemoItemStyle {
  return {
    "--i": index,
    "--from-x": `${-x}px`,
    "--from-y": `${-y}px`,
    left: DEMO_BUTTON_CENTER.x + x - size / 2,
    top: DEMO_BUTTON_CENTER.y + y - size / 2,
    width: size,
    height: size,
  };
}

function HoldVisual() {
  return (
    <div className="relative h-[28rem] w-64">
      <div className="absolute" style={{ left: 24, top: DEMO_BUTTON_CENTER.y - 32 }}>
        <MiniButton pulsing />
      </div>
      {DEMO_FAVORITES.map((item, i) => (
        <span
          key={item.label}
          className="demo-fan-item glass absolute grid place-items-center rounded-full text-base font-medium"
          style={demoItemStyle(i, item.x, item.y, 48)}
        >
          {item.label}
        </span>
      ))}
      {DEMO_CONTROLS.map((item, i) => (
        <span
          key={item.key}
          className="demo-fan-item glass absolute grid place-items-center rounded-full text-paper/70"
          style={demoItemStyle(DEMO_FAVORITES.length + i, 0, item.y, 36)}
        >
          {item.icon}
        </span>
      ))}
    </div>
  );
}

function DragVisual() {
  return (
    <div className="relative h-56 w-56 overflow-hidden">
      <div className="absolute inset-y-0 end-3 w-px bg-hair" />
      <div className="demo-slide absolute top-1/2 end-0 -mt-8">
        <MiniButton />
      </div>
      <span className="demo-peek glass absolute top-1/2 end-0 grid h-14 w-[22px] -translate-y-1/2 place-items-center rounded-s-xl text-paper/80">
        <ChevronLeftIcon size={18} />
      </span>
    </div>
  );
}

function Keys({ sequence }: { sequence: string }) {
  return (
    <kbd className="rounded-lg border border-hair bg-paper/[0.06] px-2.5 py-1 font-sans text-sm">
      {formatSequence(sequence, isMac())}
    </kbd>
  );
}

/** The actions a person reaches for first, with the keys that run them now. */
const SHOWN_ACTIONS = [
  "app.palette",
  "nav.address",
  "nav.newTab",
  "tab.switcher",
  "page.find",
  "nav.keybindings",
];

function KeysVisual() {
  const { byId, bindings } = useBindings();
  const t = useT();
  return (
    <ul className="flex w-72 flex-col gap-2">
      {SHOWN_ACTIONS.map((id) => {
        const sequence = bindings.get(id)?.[0];
        const info = byId.get(id);
        return sequence && info ? (
          <li
            key={id}
            className="glass flex items-center justify-between gap-3 rounded-2xl px-4 py-3"
          >
            <span className="min-w-0 truncate text-sm text-paper/80">{actionLabel(t, info)}</span>
            <Keys sequence={sequence} />
          </li>
        ) : null;
      })}
    </ul>
  );
}

/** A taste of each key set, as the keys are written in the shortcuts list. */
const PROFILE_SAMPLES: { name: MessageKey; keys: string[] }[] = [
  { name: "keys.profileStandard", keys: ["Mod+t", "Mod+l"] },
  { name: "keys.profileVim", keys: ["j", "g g"] },
  { name: "keys.profileEmacs", keys: ["Ctrl+n", "Ctrl+x b"] },
];

function KeyProfilesVisual() {
  const t = useT();
  return (
    <ul className="flex w-72 flex-col gap-2">
      {PROFILE_SAMPLES.map((profile) => (
        <li
          key={profile.name}
          className="glass flex items-center justify-between gap-3 rounded-2xl px-4 py-3"
        >
          <span className="text-base font-medium">{t(profile.name)}</span>
          <span className="flex gap-1.5">
            {profile.keys.map((sequence) => (
              <Keys key={sequence} sequence={sequence} />
            ))}
          </span>
        </li>
      ))}
    </ul>
  );
}

const COLLECTOR_ROWS = [
  { width: "w-28", falling: true },
  { width: "w-20", falling: false },
  { width: "w-24", falling: true },
];

/** A dashboard in miniature: a history line and the items whose values moved. */
function CollectorsVisual() {
  return (
    <div className="w-64 rounded-2xl border border-hair bg-paper/[0.04] p-4">
      <span className="block h-2.5 w-24 rounded-full bg-paper/25" />
      <svg
        viewBox="0 0 200 64"
        className="mt-4 h-16 w-full text-accent"
        fill="none"
        stroke="currentColor"
        strokeWidth="2.5"
        strokeLinecap="round"
        strokeLinejoin="round"
        aria-hidden="true"
      >
        <path d="M4 22 L34 18 L64 30 L94 26 L124 40 L154 36 L196 52" />
        <circle cx="196" cy="52" r="4" fill="currentColor" />
      </svg>
      <ul className="mt-3 flex flex-col gap-3">
        {COLLECTOR_ROWS.map((row, i) => (
          <li key={i} className="flex items-center justify-between">
            <span className={`h-2 ${row.width} rounded-full bg-paper/15`} />
            <span
              aria-hidden="true"
              className={row.falling ? "text-xs text-accent" : "text-xs text-paper/60"}
            >
              {row.falling ? "▼" : "▲"}
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}

interface Step {
  title: MessageKey;
  body: MessageKey;
  visual: ReactNode;
}

const BRAND_STEP: Step = {
  title: "onboarding.step1Title",
  body: "onboarding.step1Body",
  visual: <BrandVisual />,
};

const BUTTON_STEPS: Step[] = [
  {
    title: "onboarding.step2Title",
    body: "onboarding.step2Body",
    visual: <TapVisual />,
  },
  {
    title: "onboarding.step3Title",
    body: "onboarding.step3Body",
    visual: <HoldVisual />,
  },
  {
    title: "onboarding.step4Title",
    body: "onboarding.step4Body",
    visual: <DragVisual />,
  },
];

const COLLECTORS_STEP: Step = {
  title: "onboarding.collectorsTitle",
  body: "onboarding.collectorsBody",
  visual: <CollectorsVisual />,
};

const PHONE_STEPS: Step[] = [BRAND_STEP, ...BUTTON_STEPS, COLLECTORS_STEP];

/** On a computer the keyboard comes first, and the button is the way for a mouse. */
const DESKTOP_STEPS: Step[] = [
  {
    title: "onboarding.step1KeysTitle",
    body: "onboarding.step1KeysBody",
    visual: <BrandVisual />,
  },
  {
    title: "onboarding.keysTitle",
    body: "onboarding.keysBody",
    visual: <KeysVisual />,
  },
  {
    title: "onboarding.keysProfileTitle",
    body: "onboarding.keysProfileBody",
    visual: <KeyProfilesVisual />,
  },
  ...BUTTON_STEPS,
  COLLECTORS_STEP,
];

const LIBRARY_POINTS: MessageKey[] = [
  "onboarding.libraryOfficial",
  "onboarding.libraryChecked",
  "onboarding.libraryReview",
  "onboarding.libraryShare",
];

/** First-run guide, also reachable from Settings. Full-screen so the page cannot be touched. */
export function Onboarding() {
  const open = useApp((s) => s.onboardingOpen);
  // Mounted only while open, so replaying the guide from Settings starts with no old picks.
  return open ? <OnboardingBody /> : null;
}

function OnboardingBody() {
  const finishGuide = useApp((s) => s.finishGuide);
  const desktop = useApp((s) => s.desktop);
  const loadSites = useApp((s) => s.loadSites);
  const reloadFavorites = useApp((s) => s.reloadFavorites);
  const t = useT();
  const steps = desktop ? DESKTOP_STEPS : PHONE_STEPS;
  const layoutStep = desktop ? steps.length : -1;
  const quickStep = steps.length + (desktop ? 1 : 0);
  const stepCount = quickStep + 3;
  const [index, setIndex] = useState(0);
  const [reachedQuick, setReachedQuick] = useState(false);
  const [options, setOptions] = useState<OptionsState>({ status: "loading" });
  const [selected, setSelected] = useState<string[]>([]);
  const [applying, setApplying] = useState(false);
  const [applyError, setApplyError] = useState<string | null>(null);
  const [notAdded, setNotAdded] = useState<{ needsPro: string[]; failed: string[] } | null>(null);
  const [sheetChoice, setSheetChoice] = useState<SheetTool[]>([...DEFAULT_SHEET_TOOLS]);
  const savedLayout = useKeybindings((s) => s.tabLayout);
  const setTabLayout = useKeybindings((s) => s.setTabLayout);
  const [layoutChoice, setLayoutChoice] = useState(savedLayout);
  const setSheetTools = useApp((s) => s.setSheetTools);
  useBackHandler(index > 0, () => setIndex(index - 1));

  const fetchOptions = useCallback(() => {
    onboarding
      .options()
      .then((found) => setOptions({ status: "ready", ...found }))
      .catch((failure: unknown) => setOptions({ status: "error", message: appError(failure) }));
  }, []);

  // Fetched when the step is first reached, so skipping never waits on the network.
  useEffect(() => {
    if (reachedQuick) fetchOptions();
  }, [reachedQuick, fetchOptions]);

  const retryOptions = () => {
    setOptions({ status: "loading" });
    fetchOptions();
  };

  const go = (next: number) => {
    setIndex(next);
    if (next >= quickStep) setReachedQuick(true);
  };

  const layout = index === layoutStep;
  const quick = index === quickStep;
  const sheet = index === quickStep + 1;
  const libraryStep = index === quickStep + 2;
  const step = index < steps.length ? steps[index] : null;
  const last = index === stepCount - 1;
  const limit = QUICK_ACCESS_LIMIT;

  const finish = async () => {
    if (desktop && layoutChoice !== savedLayout) setTabLayout(layoutChoice);
    void setSheetTools(sheetChoice);
    if (selected.length === 0 || notAdded !== null) {
      void finishGuide();
      return;
    }
    setApplying(true);
    setApplyError(null);
    try {
      const result = await onboarding.apply(selected).finally(() =>
        // Installs and favorites are saved one by one, so even a failed apply may have changed
        // them: the lists must be re-read either way.
        Promise.all([loadSites(), reloadFavorites()]),
      );
      if (result.needsPro.length === 0 && result.failed.length === 0) {
        void finishGuide();
        return;
      }
      const names = new Map(
        options.status === "ready" ? options.options.map((o) => [o.recipeId, o.name]) : [],
      );
      const named = (ids: string[]) => ids.map((id) => names.get(id) ?? id);
      setNotAdded({ needsPro: named(result.needsPro), failed: named(result.failed) });
    } catch (failure) {
      setApplyError(appError(failure));
    } finally {
      setApplying(false);
    }
  };

  const nextLabel = () => {
    if (!last) return t("onboarding.next");
    if (applying) return t("onboarding.applying");
    return applyError ? t("common.retry") : t("onboarding.start");
  };

  const overlay = useRef<HTMLDivElement>(null);
  useModalFocus(overlay);

  return (
    <div
      ref={overlay}
      data-hit=""
      role="dialog"
      aria-modal="true"
      aria-label={t("onboarding.label")}
      className="keyboard-fit fixed inset-0 z-[60] flex flex-col bg-ink pr-[calc(var(--safe-right)+1.5rem)] pl-[calc(var(--safe-left)+1.5rem)] pt-[calc(var(--safe-top)+12px)] pb-[calc(var(--safe-bottom)+20px)]"
    >
      <div className="flex items-center justify-between">
        <ReportIssueLink className="px-2 py-3 text-xs tracking-[0.2em] text-paper/60 uppercase" />
        <button
          type="button"
          onClick={() => void finishGuide()}
          className="min-h-11 px-2 py-3 text-xs tracking-[0.2em] text-paper/60 uppercase"
        >
          {t("onboarding.skip")}
        </button>
      </div>

      {step && <div className="flex flex-1 items-center justify-center">{step.visual}</div>}

      {layout && (
        <div className="flex min-h-0 flex-1 flex-col gap-4 pb-4">
          <div>
            <p className="text-xs tracking-[0.22em] text-accent uppercase">
              {index + 1} / {stepCount}
            </p>
            <h1 className="mt-2 text-3xl leading-[1.05] font-semibold tracking-tight">
              {t("onboarding.layoutTitle")}
            </h1>
            <p className="mt-2 max-w-sm text-base leading-snug text-paper/65">
              {t("onboarding.layoutBody")}
            </p>
          </div>
          <div className="min-h-0 flex-1 overflow-y-auto">
            <LayoutChoiceStep value={layoutChoice} onChange={setLayoutChoice} />
          </div>
        </div>
      )}

      {quick && (
        <div className="flex min-h-0 flex-1 flex-col gap-4 pb-4">
          <div>
            <p className="text-xs tracking-[0.22em] text-accent uppercase">
              {index + 1} / {stepCount}
            </p>
            <h1 className="mt-2 text-3xl leading-[1.05] font-semibold tracking-tight">
              {t("onboarding.quickTitle")}
            </h1>
            <p className="mt-2 max-w-sm text-base leading-snug text-paper/65">
              {t("onboarding.quickBody")}
            </p>
          </div>
          <div className="min-h-0 flex-1 overflow-y-auto">
            <QuickAccessStep
              options={options}
              selected={selected}
              limit={limit}
              onToggle={(id) => setSelected((current) => toggleSelection(current, id, limit))}
              onRetry={retryOptions}
            />
          </div>
        </div>
      )}
      {sheet && (
        <div className="flex min-h-0 flex-1 flex-col gap-4 pb-4">
          <div>
            <p className="text-xs tracking-[0.22em] text-accent uppercase">
              {index + 1} / {stepCount}
            </p>
            <h1 className="mt-2 text-3xl leading-[1.05] font-semibold tracking-tight">
              {t("onboarding.sheetTitle")}
            </h1>
            <p className="mt-2 max-w-sm text-base leading-snug text-paper/65">
              {t("onboarding.sheetBody")}
            </p>
          </div>
          <div className="min-h-0 flex-1 overflow-y-auto">
            <SheetToolChoices
              selected={sheetChoice}
              limit={SHEET_TOOL_LIMIT}
              onToggle={(tool) =>
                setSheetChoice((current) => toggleSelection(current, tool, SHEET_TOOL_LIMIT))
              }
            />
          </div>
        </div>
      )}

      {libraryStep && (
        <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto pb-4">
          <div>
            <p className="text-xs tracking-[0.22em] text-accent uppercase">
              {index + 1} / {stepCount}
            </p>
            <h1 className="mt-2 text-4xl leading-[1.05] font-semibold tracking-tight">
              {t("onboarding.libraryTitle")}
            </h1>
            <p className="mt-3 max-w-sm text-base leading-relaxed text-paper/65">
              {t("onboarding.libraryBody")}
            </p>
          </div>
          <ul className="flex max-w-sm flex-col gap-2.5 text-sm leading-snug text-paper/75">
            {LIBRARY_POINTS.map((point) => (
              <li key={point} className="flex gap-2.5">
                <span aria-hidden="true" className="text-accent">
                  •
                </span>
                {t(point)}
              </li>
            ))}
          </ul>
          {applyError && <p className="text-sm text-paper/80">{applyError}</p>}
          {notAdded && notAdded.needsPro.length > 0 && (
            <p className="text-sm text-paper/80">
              {t("onboarding.needsPro", { names: notAdded.needsPro.join(", ") })}
            </p>
          )}
          {notAdded && notAdded.failed.length > 0 && (
            <p className="text-sm text-paper/80">
              {t("onboarding.partial", { names: notAdded.failed.join(", ") })}
            </p>
          )}
        </div>
      )}

      {step && (
        <div className="min-h-44">
          <p className="text-xs tracking-[0.22em] text-accent uppercase">
            {index + 1} / {stepCount}
          </p>
          <h1 className="mt-2 text-4xl leading-[1.05] font-semibold tracking-tight">
            {t(step.title)}
          </h1>
          <p className="mt-3 max-w-sm text-base leading-relaxed text-paper/65">{t(step.body)}</p>
        </div>
      )}

      <div className="mt-6 flex flex-wrap items-center justify-between gap-4">
        <div className="flex gap-1" aria-hidden="true">
          {Array.from({ length: stepCount }, (_, i) => (
            <span
              key={i}
              className={`h-1.5 rounded-full transition-all duration-300 ${
                i === index ? "w-6 bg-accent" : "w-1.5 bg-paper/25"
              }`}
            />
          ))}
        </div>
        <div className="ms-auto flex gap-3 whitespace-nowrap">
          {index > 0 && (
            <button
              type="button"
              disabled={applying}
              onClick={() => go(index - 1)}
              className="rounded-full border border-hair px-5 py-3 text-base text-paper/80"
            >
              {t("common.back")}
            </button>
          )}
          <button
            type="button"
            disabled={applying}
            onClick={() => (last ? void finish() : go(index + 1))}
            className="rounded-full bg-accent px-6 py-3 text-base font-semibold text-on-accent disabled:opacity-60"
          >
            {nextLabel()}
          </button>
        </div>
      </div>
    </div>
  );
}
