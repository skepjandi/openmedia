import { useEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import { createPortal } from "react-dom";
import { useT } from "../../i18n/useT";
import { useBackHandler } from "../back/useBackHandler";
import { CheckIcon, CloseIcon, ProIcon } from "../../shared/icons";
import { useModalFocus } from "../../shared/useModalFocus";
import { field } from "./ui";

export interface PickerOption {
  value: string;
  label: string;
  /** A Pro choice while Pro is off: shown with a crown; the caller decides what choosing it does. */
  locked?: boolean;
  /** A short badge shown after the label, such as "Free". It is searchable too. */
  tag?: string;
}

/** Turns a long list into a searchable one: a field above the list filters it as the reader types. */
export interface PickerSearch {
  placeholder: string;
  /** Shown when nothing matches. */
  empty: string;
}

interface PickerProps {
  /** Names the control for screen readers and titles the list. */
  label: string;
  value: string;
  options: readonly PickerOption[];
  onChange: (value: string) => void;
  search?: PickerSearch;
}

/** The options whose label, value or tag contains every word of `query`, ignoring case. */
export function filterOptions(
  options: readonly PickerOption[],
  query: string,
): readonly PickerOption[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return options;
  return options.filter((option) => {
    const haystack = `${option.label} ${option.value} ${option.tag ?? ""}`.toLowerCase();
    return words.every((word) => haystack.includes(word));
  });
}

function OptionTag({ tag }: { tag: string }) {
  return (
    <span className="shrink-0 rounded-full bg-accent/15 px-2 py-0.5 text-xs font-semibold text-accent">
      {tag}
    </span>
  );
}

/** How far down, in pixels, a drag must go to dismiss the sheet. */
const DISMISS_DISTANCE = 100;
/** Movement before a touch counts as a drag, so a tap on an option stays a tap. */
const DRAG_SLOP = 8;

/**
 * Lets a downward drag pull `sheet` off the screen and calls `onDismiss` when it passes
 * `DISMISS_DISTANCE`. A drag that starts inside a scrolled `list` belongs to the list.
 */
function useDragToDismiss(
  active: boolean,
  sheet: RefObject<HTMLElement | null>,
  list: RefObject<HTMLElement | null>,
  onDismiss: () => void,
) {
  const latest = useRef(onDismiss);
  useEffect(() => {
    latest.current = onDismiss;
  });
  useEffect(() => {
    const element = sheet.current;
    if (!active || !element) return;
    let startY: number | null = null;
    let offset = 0;
    let dragging = false;

    const begin = (event: TouchEvent) => {
      const inList = event.target instanceof Node && list.current?.contains(event.target);
      const canDrag = !inList || (list.current?.scrollTop ?? 0) <= 0;
      startY = event.touches.length === 1 && canDrag ? event.touches[0].clientY : null;
      offset = 0;
      dragging = false;
      element.style.transition = "none";
    };
    const move = (event: TouchEvent) => {
      if (startY === null) return;
      const delta = event.touches[0].clientY - startY;
      if (!dragging) {
        // Upward first: the list scrolls, so this touch is not ours.
        if (delta < -DRAG_SLOP) startY = null;
        if (delta <= DRAG_SLOP) return;
        dragging = true;
      }
      event.preventDefault();
      offset = Math.max(0, delta);
      element.style.transform = `translateY(${offset}px)`;
    };
    const end = () => {
      startY = null;
      if (!dragging) return;
      dragging = false;
      if (offset > DISMISS_DISTANCE) {
        latest.current();
        return;
      }
      element.style.transition = "transform 200ms var(--ease-spring, ease-out)";
      element.style.transform = "";
    };

    element.addEventListener("touchstart", begin, { passive: true });
    element.addEventListener("touchmove", move, { passive: false });
    element.addEventListener("touchend", end, { passive: true });
    element.addEventListener("touchcancel", end, { passive: true });
    return () => {
      element.removeEventListener("touchstart", begin);
      element.removeEventListener("touchmove", move);
      element.removeEventListener("touchend", end);
      element.removeEventListener("touchcancel", end);
    };
  }, [active, sheet, list]);
}

/**
 * The app's bottom sheet: a dimmed backdrop, a rounded panel with a grab handle and a title row
 * with a close button. It closes with its button, a tap outside, Back, or a drag down. A centred
 * dialog on desktop. It mounts on the document body, so a page that sits inside a stacking context
 * (the collector dashboard, inside the site slot) cannot cover it.
 */
export function BottomSheet({
  label,
  onClose,
  list,
  children,
}: {
  label: string;
  onClose: () => void;
  /** Receives the scrolling list, so a drag that starts inside a scrolled list stays the list's. */
  list: RefObject<HTMLDivElement | null>;
  children: ReactNode;
}) {
  const t = useT();
  const overlay = useRef<HTMLDivElement>(null);
  const sheet = useRef<HTMLDivElement>(null);
  useBackHandler(true, onClose);
  useDragToDismiss(true, sheet, list, onClose);
  useModalFocus(overlay);
  return createPortal(
    <div
      ref={overlay}
      data-hit=""
      className="keyboard-fit px-safe fixed inset-0 z-[70] flex flex-col justify-end desktop:items-center desktop:justify-center"
    >
      <div aria-hidden="true" onClick={onClose} className="absolute inset-0 bg-black/55" />
      <div
        ref={sheet}
        role="dialog"
        aria-modal="true"
        aria-label={label}
        className="screen relative flex max-h-[70%] flex-col overflow-hidden rounded-t-3xl border-t border-hair bg-ink desktop:w-full desktop:max-w-sm desktop:rounded-2xl desktop:border desktop:shadow-2xl"
      >
        <div
          aria-hidden="true"
          className="mx-auto mt-2 h-1 w-9 shrink-0 rounded-full bg-paper/25 desktop:hidden"
        />
        <div className="flex items-center justify-between gap-3 py-2 ps-5 pe-3">
          <div className="min-w-0 truncate text-sm font-semibold text-paper/60">{label}</div>
          <button
            type="button"
            aria-label={t("common.cancel")}
            onClick={onClose}
            className="grid size-11 shrink-0 place-items-center rounded-full bg-paper/[0.08] text-paper/80 active:bg-paper/[0.16]"
          >
            <CloseIcon />
          </button>
        </div>
        {children}
      </div>
    </div>,
    document.body,
  );
}

/**
 * A choice from a list. A native `<select>` opens the system's own light dialog on Android, which
 * ignores the app's theme, so the list is drawn here instead. It closes with its button, a tap
 * outside, Back, or a drag down.
 */
export function Picker({ label, value, options, onChange, search }: PickerProps) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const list = useRef<HTMLDivElement>(null);
  const close = () => {
    setOpen(false);
    setQuery("");
  };
  const selected = options.find((option) => option.value === value);
  const shown = search ? filterOptions(options, query) : options;

  return (
    <>
      <button
        type="button"
        aria-label={label}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={() => setOpen(true)}
        className={`${field} flex items-center justify-between gap-3 text-start`}
      >
        <span className="flex min-w-0 items-center gap-2">
          <span className="truncate">{selected?.label ?? ""}</span>
          {selected?.tag && <OptionTag tag={selected.tag} />}
          {selected?.locked && <ProIcon size={12} />}
        </span>
        <span aria-hidden="true" className="text-paper/45">
          ⌄
        </span>
      </button>
      {open && (
        <BottomSheet label={label} onClose={close} list={list}>
          {search && (
            <div className="px-5 pb-3">
              <input
                type="search"
                aria-label={search.placeholder}
                className={field}
                autoCapitalize="none"
                autoCorrect="off"
                spellCheck={false}
                placeholder={search.placeholder}
                value={query}
                onChange={(e) => setQuery(e.target.value)}
              />
            </div>
          )}
          <div
            ref={list}
            role="listbox"
            aria-label={label}
            className="divide-y divide-hair overflow-y-auto overscroll-contain pb-[calc(var(--safe-bottom)+12px)]"
          >
            {search && shown.length === 0 && (
              <p className="px-5 py-4 text-sm text-paper/60">{search.empty}</p>
            )}
            {shown.map((option) => {
              const active = option.value === value;
              return (
                <button
                  key={option.value}
                  type="button"
                  role="option"
                  aria-selected={active}
                  onClick={() => {
                    close();
                    if (!active) onChange(option.value);
                  }}
                  className={`flex w-full items-center justify-between gap-3 px-5 py-3.5 text-start text-base hover:bg-paper/[0.06] active:bg-paper/[0.08] desktop:py-2.5 desktop:text-[15px] ${
                    active ? "font-semibold text-accent" : "text-paper"
                  }`}
                >
                  <span className="flex min-w-0 items-center gap-2">
                    <span className="truncate">{option.label}</span>
                    {option.tag && <OptionTag tag={option.tag} />}
                    {option.locked && <ProIcon size={12} />}
                  </span>
                  {active && <CheckIcon />}
                </button>
              );
            })}
          </div>
        </BottomSheet>
      )}
    </>
  );
}
