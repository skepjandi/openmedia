import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import type { AutoplayMode } from "../../shared/ipc";
import { Screen } from "../../shared/Screen";
import { Segmented } from "./Segmented";
import { NavRow } from "./SiteParts";
import { Group, Section } from "./ui";

/** The row in Settings that opens the autoplay page. */
export function AutoplayLink() {
  const openSheet = useApp((s) => s.openSheet);
  const t = useT();

  return (
    <Group>
      <NavRow
        title={t("settings.autoplay")}
        note={t("settings.autoplayNote")}
        onClick={() => openSheet("autoplay")}
      />
    </Group>
  );
}

/**
 * Whether pages may start media the reader did not start. Allow leaves each page as it is; ask
 * pauses such media until the reader taps or presses a key. A favorite's Page tools can override it.
 */
export function AutoplayScreen() {
  const open = useApp((s) => s.sheet === "autoplay");
  const closeSheet = useApp((s) => s.closeSheet);
  const parent = useApp((s) => s.sheetParent);
  const autoplay = useApp((s) => s.state?.autoplay);
  const setAutoplay = useApp((s) => s.setAutoplay);
  const t = useT();
  if (!open || !autoplay) return null;

  return (
    <Screen
      title={t("settings.autoplay")}
      subtitle={t("settings.autoplaySubtitle")}
      closeLabel={t(parent === "settings" ? "common.back" : "settings.close")}
      onClose={closeSheet}
      back={parent === "settings"}
    >
      <Section title={t("settings.autoplay")} note={t("settings.autoplayAskNote")}>
        <Segmented
          label={t("settings.autoplay")}
          value={autoplay}
          options={[
            { value: "allow", label: t("settings.autoplayAllow") },
            { value: "ask", label: t("settings.autoplayAsk") },
          ]}
          onChange={(mode: AutoplayMode) => void setAutoplay(mode)}
        />
      </Section>
    </Screen>
  );
}
