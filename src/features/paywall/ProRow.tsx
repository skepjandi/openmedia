import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { ForwardIcon, ProIcon } from "../../shared/icons";
import { isStorelessDesktop } from "../../shared/platform";
import { useEntitlementStore } from "./store";

/** The way into the purchase page from Settings. Hidden once Pro, and where there is no store. */
export function ProRow({ className = "" }: { className?: string }) {
  const t = useT();
  const openSheet = useApp((state) => state.openSheet);
  const isPro = useEntitlementStore((state) => state.status === "pro");
  if (isPro || isStorelessDesktop()) return null;
  return (
    <button
      type="button"
      data-testid="settings.pro"
      onClick={() => openSheet("paywall")}
      className={`flex w-full items-center gap-3 rounded-2xl border border-hair bg-paper/[0.04] px-4 py-3.5 text-start active:bg-paper/[0.08] ${className}`}
    >
      <span className="pro-badge grid size-9 shrink-0 place-items-center rounded-full">
        <ProIcon size={16} />
      </span>
      <span className="min-w-0 flex-1">
        <span className="block text-base font-medium">{t("paywall.title")}</span>
        <span className="block text-sm leading-snug text-paper/55">{t("paywall.subtitle")}</span>
      </span>
      <span aria-hidden="true" className="text-paper/50 rtl:-scale-x-100">
        <ForwardIcon />
      </span>
    </button>
  );
}
