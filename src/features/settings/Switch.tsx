import { Switch as GlassSwitch } from "@/components/liquid-glass/controls/Switch";
import { GLASS_ACCENT } from "../../shared/glass";

interface SwitchProps {
  label: string;
  description?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  /** Greys the row and ignores taps, for a setting that depends on another one. */
  disabled?: boolean;
}

/**
 * A full-width row with a label on the left and a glass switch on the right; sits inside a
 * `Group`. The row is the switch's label, so a tap anywhere on it flips it.
 */
export function Switch({ label, description, checked, onChange, disabled }: SwitchProps) {
  return (
    <label
      className={`flex w-full items-center justify-between gap-4 px-4 py-3.5 text-start hover:bg-paper/[0.04] active:bg-paper/[0.05] desktop:py-3 ${
        disabled ? "opacity-40" : ""
      }`}
    >
      <span className="min-w-0">
        <span className="block text-base desktop:text-[15px]">{label}</span>
        {description && (
          <span className="mt-0.5 block text-sm leading-snug text-paper/55 desktop:text-[13px]">
            {description}
          </span>
        )}
      </span>
      <GlassSwitch
        label=""
        checked={checked}
        onChange={onChange}
        disabled={disabled}
        color={GLASS_ACCENT}
      />
    </label>
  );
}
