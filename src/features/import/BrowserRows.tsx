import { useT } from "../../i18n/useT";
import type { DetectedBrowser, FolderChoice } from "../../shared/ipc";
import { ChevronRightIcon } from "../../shared/icons";

const rowButton =
  "flex min-w-0 flex-1 items-center gap-3 px-4 py-3 text-start hover:bg-paper/[0.04] active:bg-paper/[0.06] disabled:opacity-50";

/** A rounded tile carrying the browser's initial, so rows stay scannable without trademarked logos. */
function BrowserMark({ name }: { name: string }) {
  return (
    <span
      aria-hidden="true"
      className="grid size-9 shrink-0 place-items-center rounded-[10px] bg-accent/15 text-[15px] font-semibold text-accent"
    >
      {Array.from(name)[0]?.toUpperCase()}
    </span>
  );
}

function Arrow() {
  return (
    <span aria-hidden="true" className="shrink-0 text-paper/35 rtl:-scale-x-100">
      <ChevronRightIcon size={18} />
    </span>
  );
}

interface DetectedRowsProps {
  browsers: readonly DetectedBrowser[];
  busy: boolean;
  reading: string | null;
  onRead: (browser: DetectedBrowser, profile: DetectedBrowser["profiles"][number]) => void;
}

/** Browsers found on this computer: one row per profile. */
export function DetectedRows({ browsers, busy, reading, onRead }: DetectedRowsProps) {
  const t = useT();
  return (
    <>
      {browsers.flatMap((browser) =>
        browser.profiles.map((profile) => (
          <button
            key={`${browser.id}/${profile.id}`}
            type="button"
            disabled={busy}
            className={`${rowButton} w-full`}
            onClick={() => onRead(browser, profile)}
          >
            <BrowserMark name={browser.name} />
            <span className="min-w-0 flex-1">
              <span className="block text-[15px]">{browser.name}</span>
              {(reading === browser.name || browser.profiles.length > 1) && (
                <span className="block truncate text-[13px] text-paper/55">
                  {reading === browser.name
                    ? t("import.readingFrom", { browser: browser.name })
                    : profile.name}
                </span>
              )}
            </span>
            <Arrow />
          </button>
        )),
      )}
    </>
  );
}

interface FolderRowsProps {
  choices: readonly FolderChoice[];
  busy: boolean;
  reading: string | null;
  copied: string | null;
  onPick: (choice: FolderChoice) => void;
  onCopy: (choice: FolderChoice) => void;
}

/** Browsers whose folder the person picks by hand: the path shown, with a copy shortcut. */
export function FolderRows({ choices, busy, reading, copied, onPick, onCopy }: FolderRowsProps) {
  const t = useT();
  return (
    <>
      {choices.map((choice) => (
        <div key={choice.id} className="flex items-center pe-3">
          <button
            type="button"
            disabled={busy}
            className={rowButton}
            onClick={() => onPick(choice)}
          >
            <BrowserMark name={choice.name} />
            <span className="min-w-0 flex-1">
              <span className="block text-[15px]">{choice.name}</span>
              <code
                dir="ltr"
                title={choice.hint}
                className="block truncate text-start font-mono text-[12px] text-paper/50"
              >
                {reading === choice.name
                  ? t("import.readingFrom", { browser: choice.name })
                  : choice.hint}
              </code>
            </span>
            <Arrow />
          </button>
          <button
            type="button"
            onClick={() => onCopy(choice)}
            className={`shrink-0 rounded-full px-3 py-1.5 text-xs font-medium transition-colors ${
              copied === choice.id
                ? "bg-accent/15 text-accent"
                : "bg-paper/[0.08] text-paper/70 hover:bg-paper/[0.14]"
            }`}
          >
            {t(copied === choice.id ? "import.copied" : "import.copyPath")}
          </button>
        </div>
      ))}
    </>
  );
}
