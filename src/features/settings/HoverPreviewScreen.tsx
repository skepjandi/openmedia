import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import type { HoverPreviewMode } from "../../shared/ipc";
import { Screen } from "../../shared/Screen";
import { Segmented } from "./Segmented";
import { NavRow } from "./SiteParts";
import { Group, Section } from "./ui";

/** The row in Settings that opens the hover preview page; only the desktop app has a pointer to hover with. */
export function HoverPreviewLink() {
  const desktop = useApp((s) => s.desktop);
  const openSheet = useApp((s) => s.openSheet);
  const t = useT();
  if (!desktop) return null;

  return (
    <Group>
      <NavRow
        title={t("settings.hoverPreview")}
        note={t("settings.hoverPreviewNote")}
        onClick={() => openSheet("hover-preview")}
      />
    </Group>
  );
}

/**
 * When resting the pointer on a small picture or video enlarges it. Off leaves each page as it is;
 * a favorite's Page tools can override the choice for its site.
 */
export function HoverPreviewScreen() {
  const open = useApp((s) => s.sheet === "hover-preview");
  const closeSheet = useApp((s) => s.closeSheet);
  const parent = useApp((s) => s.sheetParent);
  const hoverPreview = useApp((s) => s.state?.hoverPreview);
  const setHoverPreview = useApp((s) => s.setHoverPreview);
  const t = useT();
  if (!open || !hoverPreview) return null;

  return (
    <Screen
      title={t("settings.hoverPreview")}
      subtitle={t("settings.hoverPreviewSubtitle")}
      closeLabel={t(parent === "settings" ? "common.back" : "settings.close")}
      onClose={closeSheet}
      back={parent === "settings"}
    >
      <Section title={t("settings.hoverPreview")} note={t("settings.hoverPreviewHelp")}>
        <Segmented
          label={t("settings.hoverPreview")}
          value={hoverPreview}
          options={[
            { value: "off", label: t("settings.hoverPreviewOff") },
            { value: "hover", label: t("settings.hoverPreviewHover") },
            { value: "key", label: t("settings.hoverPreviewKey") },
          ]}
          onChange={(mode: HoverPreviewMode) => void setHoverPreview(mode)}
        />
      </Section>
    </Screen>
  );
}
