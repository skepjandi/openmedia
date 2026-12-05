import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { ForwardIcon } from "../../shared/icons";
import { Group } from "../settings/ui";

export function CollectorLibraryLink() {
  const openSheet = useApp((state) => state.openSheet);
  const t = useT();
  return (
    <Group>
      <button
        type="button"
        onClick={() => openSheet("collector-library")}
        className="flex w-full items-center gap-3 px-4 py-3.5 text-start active:bg-paper/[0.05]"
      >
        <span className="min-w-0 flex-1">
          <span className="block text-base font-medium">{t("collectors.library.title")}</span>
        </span>
        <span aria-hidden="true" className="text-paper/50 rtl:-scale-x-100">
          <ForwardIcon />
        </span>
      </button>
    </Group>
  );
}
