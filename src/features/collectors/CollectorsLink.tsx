import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { LinkRow } from "../settings/ui";

export function CollectorsLink() {
  const openSheet = useApp((state) => state.openSheet);
  const t = useT();
  return (
    <LinkRow
      title={t("collectors.title")}
      note={t("collectors.library.summary")}
      onClick={() => openSheet("collectors")}
    />
  );
}

export function CollectorWidgetsLink() {
  const openSheet = useApp((state) => state.openSheet);
  const t = useT();
  return (
    <LinkRow
      title={t("collectors.widgets")}
      note={t("collectors.widgets.explainer")}
      onClick={() => openSheet("collector-widgets")}
    />
  );
}
