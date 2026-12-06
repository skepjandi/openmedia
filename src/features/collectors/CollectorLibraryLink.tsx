import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { LinkRow } from "../settings/ui";

export function CollectorLibraryLink() {
  const openSheet = useApp((state) => state.openSheet);
  const t = useT();
  return (
    <LinkRow
      title={t("collectors.library.title")}
      note={t("collectors.library.summary")}
      onClick={() => openSheet("collector-library")}
    />
  );
}
