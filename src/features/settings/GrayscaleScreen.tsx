import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import type { Grayscale } from "../../shared/ipc";
import { Screen } from "../../shared/Screen";
import { ScheduleControl } from "./ScheduleControl";
import { NavRow } from "./SiteParts";
import { Switch } from "./Switch";
import { Group, Section } from "./ui";

/** The row in Settings that opens the grayscale page. */
export function GrayscaleLink() {
  const openSheet = useApp((s) => s.openSheet);
  const t = useT();

  return (
    <Group>
      <NavRow
        title={t("settings.grayscale")}
        note={t("settings.grayscaleNote")}
        onClick={() => openSheet("grayscale")}
      />
    </Group>
  );
}

/**
 * The grayscale look for the pages the user opens: on or off, and when it applies. It works without
 * dark mode; a favorite's Page tools can override it for its site.
 */
export function GrayscaleScreen() {
  const open = useApp((s) => s.sheet === "grayscale");
  const closeSheet = useApp((s) => s.closeSheet);
  const parent = useApp((s) => s.sheetParent);
  const grayscale = useApp((s) => s.state?.grayscale);
  const setGrayscale = useApp((s) => s.setGrayscale);
  const t = useT();
  if (!open || !grayscale) return null;

  const change = (changes: Partial<Grayscale>) => void setGrayscale(changes);

  return (
    <Screen
      title={t("settings.grayscale")}
      subtitle={t("settings.grayscaleSubtitle")}
      closeLabel={t(parent === "settings" ? "common.back" : "settings.close")}
      onClose={closeSheet}
      back={parent === "settings"}
    >
      <div className="flex flex-col gap-9">
        <Group>
          <Switch
            label={t("settings.grayscaleEnabled")}
            description={t("settings.grayscaleEnabledNote")}
            checked={grayscale.enabled}
            onChange={(on) => change({ enabled: on })}
          />
        </Group>
        <Section title={t("settings.darkSchedule")}>
          <div className="flex flex-col gap-2">
            <ScheduleControl
              value={grayscale.schedule}
              onChange={(schedule) => change({ schedule })}
            />
          </div>
        </Section>
      </div>
    </Screen>
  );
}
