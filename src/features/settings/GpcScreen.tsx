import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import type { GpcMode } from "../../shared/ipc";
import { Screen } from "../../shared/Screen";
import { Segmented } from "./Segmented";
import { NavRow } from "./SiteParts";
import { Group, Section } from "./ui";

/** The row in Settings that opens the Global Privacy Control page. */
export function GpcLink() {
  const openSheet = useApp((s) => s.openSheet);
  const t = useT();

  return (
    <Group>
      <NavRow
        title={t("settings.gpc")}
        note={t("settings.gpcNote")}
        onClick={() => openSheet("gpc")}
      />
    </Group>
  );
}

/**
 * Whether pages can read the Global Privacy Control signal. Off sends nothing; on lets a page read
 * `navigator.globalPrivacyControl`. A favorite's Page tools can override it.
 */
export function GpcScreen() {
  const open = useApp((s) => s.sheet === "gpc");
  const closeSheet = useApp((s) => s.closeSheet);
  const parent = useApp((s) => s.sheetParent);
  const gpc = useApp((s) => s.state?.gpc);
  const setGpc = useApp((s) => s.setGpc);
  const t = useT();
  if (!open || !gpc) return null;

  return (
    <Screen
      title={t("settings.gpc")}
      subtitle={t("settings.gpcSubtitle")}
      closeLabel={t(parent === "settings" ? "common.back" : "settings.close")}
      onClose={closeSheet}
      back={parent === "settings"}
    >
      <Section title={t("settings.gpc")} note={t("settings.gpcOnNote")}>
        <Segmented
          label={t("settings.gpc")}
          value={gpc}
          options={[
            { value: "off", label: t("settings.gpcOff") },
            { value: "on", label: t("settings.gpcOn") },
          ]}
          onChange={(mode: GpcMode) => void setGpc(mode)}
        />
      </Section>
    </Screen>
  );
}
