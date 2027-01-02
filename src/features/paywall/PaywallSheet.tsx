import { useEffect } from "react";
import { Screen } from "../../shared/Screen";
import { ProIcon } from "../../shared/icons";
import { appError, useApp } from "../../app/store";
import { library } from "../../shared/ipc";
import { useT } from "../../i18n/useT";
import { legalConfigured, PRIVACY_POLICY_URL, TERMS_URL } from "./legal";
import { useEntitlementStore } from "./store";

/** Full-screen purchase surface. Prices and trial eligibility come from the store. */
export function PaywallSheet() {
  const t = useT();
  const status = useEntitlementStore((state) => state.status);
  const closeSheet = useApp((state) => state.closeSheet);
  const openLegal = (url: string | null) => {
    if (!url) return;
    library.openExternal(url).catch((error: unknown) => {
      useApp.setState({ error: appError(error) });
    });
  };
  const configured = useEntitlementStore((state) => state.configured);
  const packages = useEntitlementStore((state) => state.packages);
  const purchasing = useEntitlementStore((state) => state.purchasing);
  const restoring = useEntitlementStore((state) => state.restoring);
  const error = useEntitlementStore((state) => state.error);
  const loadOfferings = useEntitlementStore((state) => state.loadOfferings);
  const purchase = useEntitlementStore((state) => state.purchase);
  const restore = useEntitlementStore((state) => state.restore);
  const byKind = new Map(packages.map((item) => [item.kind, item]));
  useEffect(() => {
    if (configured && status === "free" && packages.length === 0) void loadOfferings();
  }, [configured, status, packages.length, loadOfferings]);
  const plans = [
    { kind: "lifetime", label: t("paywall.lifetime"), priceKey: "paywall.priceLifetime" },
    { kind: "yearly", label: t("paywall.yearly"), priceKey: "paywall.priceYearly" },
    { kind: "monthly", label: t("paywall.monthly"), priceKey: "paywall.priceMonthly" },
  ] as const;
  const showError =
    error === "paywall.error"
      ? t("paywall.error")
      : error === "paywall.pending"
        ? t("paywall.pending")
        : error === "paywall.nothingToRestore"
          ? t("paywall.nothingToRestore")
          : error;

  return (
    <Screen
      title={t("paywall.title")}
      subtitle={t("paywall.subtitle")}
      closeLabel={t("paywall.close")}
      onClose={closeSheet}
    >
      <section className="mb-6 border-b border-hair pb-5" aria-label={t("paywall.subtitle")}>
        <h2 className="mb-3 text-xs font-semibold tracking-[0.16em] text-accent uppercase">
          {t("paywall.locked")}
        </h2>
        <ul className="divide-y divide-hair">
          {[
            { title: t("paywall.toolsTitle"), description: t("paywall.toolsNote") },
            { title: t("collectors.title"), description: t("paywall.collectorsNote") },
            { title: t("recipes.title"), description: t("paywall.recipesNote") },
            { title: t("stats.title"), description: t("paywall.usageNote") },
            { title: t("profiles.title"), description: undefined },
            { title: t("downloads.title"), description: undefined },
            { title: t("settings.appIcon"), description: undefined },
          ].map(({ title, description }) => (
            <li key={title} className="flex gap-3 py-3 first:pt-0 last:pb-0">
              <span className="mt-0.5 grid size-7 shrink-0 place-items-center rounded-full bg-accent/10 text-accent">
                <ProIcon size={14} />
              </span>
              <span className="min-w-0">
                <span className="block text-sm font-semibold">{title}</span>
                {description && (
                  <span className="mt-0.5 block text-xs leading-relaxed text-paper/60">
                    {description}
                  </span>
                )}
              </span>
            </li>
          ))}
        </ul>
      </section>
      {configured && status === "loading" ? (
        <p className="py-8 text-center text-sm text-paper/60">{t("paywall.loading")}</p>
      ) : !configured ? (
        <p className="rounded-2xl border border-hair bg-paper/[0.04] p-4 text-sm text-paper/65">
          {t("paywall.unavailable")}
        </p>
      ) : (
        <div className="space-y-3">
          {plans.map(({ kind, label, priceKey }, index) => {
            const item = byKind.get(kind);
            return (
              <button
                key={kind}
                type="button"
                data-testid={`paywall.plan.${kind}`}
                disabled={!item || !legalConfigured || purchasing !== null}
                onClick={() =>
                  item &&
                  void purchase(item.id).then((outcome) => {
                    if (outcome === "purchased" && useEntitlementStore.getState().status === "pro")
                      closeSheet();
                  })
                }
                className={`w-full rounded-2xl border p-4 text-start transition-colors disabled:opacity-45 ${index === 0 ? "border-accent/60 bg-accent/[0.08]" : "border-hair bg-paper/[0.04]"}`}
              >
                <span className="flex items-center justify-between gap-4">
                  <span className="flex min-w-0 items-center gap-3">
                    {index === 0 && (
                      <span className="grid size-8 shrink-0 place-items-center rounded-full bg-accent/15 text-accent">
                        <ProIcon size={16} />
                      </span>
                    )}
                    <span className="font-semibold">{label}</span>
                  </span>
                  <span className="shrink-0 text-sm font-semibold tabular-nums text-paper/75">
                    {item ? t(priceKey, { price: item.price }) : "—"}
                  </span>
                </span>
                {kind === "monthly" &&
                  item?.trialDays !== null &&
                  item?.trialDays !== undefined && (
                    <span className="mt-1 block text-sm text-accent">
                      {t("paywall.trialDays", { days: item.trialDays })}
                    </span>
                  )}
                {purchasing === item?.id && (
                  <span className="mt-2 block text-xs text-paper/60">
                    {t("paywall.purchasing")}
                  </span>
                )}
              </button>
            );
          })}
          {packages.length === 0 && !error && (
            <p className="text-center text-sm text-paper/60">{t("paywall.empty")}</p>
          )}
          {error && (
            <p role="status" className="text-sm text-danger">
              {showError}
            </p>
          )}
          {error && (
            <button
              type="button"
              className="w-full rounded-full border border-hair px-4 py-3 text-sm"
              onClick={() => void loadOfferings()}
            >
              {t("common.retry")}
            </button>
          )}
          {!legalConfigured && (
            <p role="status" className="text-sm text-paper/60">
              {t("paywall.legalUnavailable")}
            </p>
          )}
          <p className="text-xs leading-relaxed text-paper/60">{t("paywall.disclosure")}</p>
          {legalConfigured && (
            <div className="flex justify-center gap-5 text-sm text-paper/65">
              <button type="button" onClick={() => openLegal(PRIVACY_POLICY_URL)}>
                {t("paywall.privacy")}
              </button>
              <button type="button" onClick={() => openLegal(TERMS_URL)}>
                {t("paywall.terms")}
              </button>
            </div>
          )}
        </div>
      )}
      <div className="mt-6 space-y-3">
        <button
          type="button"
          data-testid="paywall.restore"
          disabled={restoring}
          onClick={() =>
            void restore().then(() => {
              if (useEntitlementStore.getState().status === "pro") closeSheet();
            })
          }
          className="w-full rounded-full border border-hair px-4 py-3 text-sm font-semibold disabled:opacity-50"
        >
          {restoring ? t("paywall.restoring") : t("paywall.restore")}
        </button>
        {restoring && <p className="text-center text-xs text-paper/60">{t("paywall.restoring")}</p>}
      </div>
    </Screen>
  );
}
