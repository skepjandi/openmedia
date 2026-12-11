import { useEffect, useState } from "react";
import { GlassTabs } from "@/components/liquid-glass";
import { useApp } from "../../app/store";
import type { MessageKey } from "../../i18n/messages";
import { useT } from "../../i18n/useT";
import { Screen } from "../../shared/Screen";
import { ActivityTab } from "./ActivityTab";
import { LimitsTab } from "./LimitsTab";
import { useUsageView, type UsageTab } from "./view";

const TABS: { id: UsageTab; label: MessageKey }[] = [
  { id: "activity", label: "stats.tabActivity" },
  { id: "limits", label: "stats.tabLimits" },
];

/** Time on sites and the daily limits that act on it. Full-screen so no page shows through. */
export function StatsSheet() {
  const open = useApp((s) => s.sheet === "stats");
  const closeSheet = useApp((s) => s.closeSheet);
  const tab = useUsageView((s) => s.tab);
  const setTab = useUsageView((s) => s.setTab);
  const [days, setDays] = useState(7);
  const t = useT();

  useEffect(() => {
    if (!open) useUsageView.setState({ tab: "activity", focusHost: null });
  }, [open]);

  if (!open) return null;

  return (
    <Screen
      title={t("stats.title")}
      subtitle={t("stats.subtitle")}
      closeLabel={t("stats.close")}
      onClose={closeSheet}
    >
      <GlassTabs
        aria-label={t("stats.title")}
        size="lg"
        value={tab}
        onValueChange={setTab}
        options={TABS.map(({ id, label }) => ({ value: id, label: t(label) }))}
        className="mb-6 w-full [&>*]:min-w-0 [&>*]:flex-1"
      />
      {tab === "activity" ? <ActivityTab days={days} onDays={setDays} /> : <LimitsTab />}
    </Screen>
  );
}
