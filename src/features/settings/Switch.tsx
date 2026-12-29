import { useApp } from "../../app/store";
import { ProIcon } from "../../shared/icons";
import { isStorelessDesktop } from "../../shared/platform";
import { useEntitlementStore } from "../paywall/store";

interface SwitchProps {
  label: string;
  description?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  /** Greys the row and ignores taps, for a setting that depends on another one. */
  disabled?: boolean;
  /** A Pro setting: without Pro it shows off, wears the Pro mark and a tap opens the purchase page. */
  pro?: boolean;
}

/** A full-width row with a label on the left and a switch on the right; sits inside a `Group`. */
export function Switch({ label, description, checked, onChange, disabled, pro }: SwitchProps) {
  const openSheet = useApp((state) => state.openSheet);
  const isPro = useEntitlementStore((state) => state.status === "pro");
  const locked = Boolean(pro) && !isPro && !isStorelessDesktop();
  const on = checked && !locked;
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-disabled={disabled}
      disabled={disabled}
      onClick={() => (locked ? openSheet("paywall") : onChange(!on))}
      className={`flex w-full items-center justify-between gap-4 px-4 py-3.5 text-start hover:bg-paper/[0.04] active:bg-paper/[0.05] desktop:py-3 ${
        disabled ? "opacity-40" : ""
      }`}
    >
      <span className="min-w-0">
        <span className="flex items-center gap-2 text-base desktop:text-[15px]">
          {label}
          {locked && (
            <span className="pro-badge grid size-5 place-items-center rounded-full">
              <ProIcon size={11} />
            </span>
          )}
        </span>
        {description && (
          <span className="mt-0.5 block text-sm leading-snug text-paper/55 desktop:text-[13px]">
            {description}
          </span>
        )}
      </span>
      <span
        aria-hidden="true"
        className={`relative h-7 w-12 shrink-0 rounded-full transition-colors desktop:h-6 desktop:w-10 ${
          on ? "bg-accent" : "bg-paper/20"
        }`}
      >
        <span
          className={`absolute top-0.5 size-6 rounded-full transition-all desktop:size-5 ${
            on ? "start-[22px] bg-on-accent desktop:start-[18px]" : "start-0.5 bg-paper/70"
          }`}
        />
      </span>
    </button>
  );
}
