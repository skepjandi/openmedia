import { GlassButton, type GlassButtonProps } from "@/components/liquid-glass";

const TONES = {
  plain: "bg-paper/10 text-paper",
  primary: "bg-accent text-on-accent",
  danger: "bg-danger/20 text-danger",
} as const;

type DialogActionProps = GlassButtonProps & { tone?: keyof typeof TONES };

/** An answer in a dialog or a panel: a tinted glass pill, plain for the way out, coloured for the rest. */
export function DialogAction({ tone = "plain", className = "", ...props }: DialogActionProps) {
  return <GlassButton material="tinted" className={`${TONES[tone]} ${className}`} {...props} />;
}
