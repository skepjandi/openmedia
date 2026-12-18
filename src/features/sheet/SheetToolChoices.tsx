import { useT } from "../../i18n/useT";
import type { MessageKey } from "../../i18n/messages";
import { SHEET_TOOLS, type SheetTool } from "../../shared/sheetTools";

const SHEET_TOOL_LABELS: Record<SheetTool, MessageKey> = {
  find: "pageTools.find",
  pickElement: "pageTools.pickElement",
  audit: "pageTools.audit",
  reader: "pageTools.reader",
  saveOffline: "pageTools.saveOffline",
  savedPages: "pageTools.savedPages",
  snippets: "pageTools.snippets",
  qrCode: "pageTools.qrCode",
  rewrite: "pageTools.rewrite",
  pageTranslate: "pageTools.pageTranslate",
  share: "pageTools.share",
  saveMedia: "pageTools.saveMedia",
  saveImage: "pageTools.saveImage",
  saveFullPage: "pageTools.saveFullPage",
  myDetails: "pageTools.myDetails",
  fill: "pageTools.fill",
  desktop: "pageTools.desktopSite",
  clearData: "pageTools.clearData",
};

/** Checkbox list of every sheet tool. Unticked rows are disabled once `limit` tools are ticked. */
export function SheetToolChoices({
  selected,
  limit,
  onToggle,
}: {
  selected: readonly SheetTool[];
  limit: number;
  onToggle: (tool: SheetTool) => void;
}) {
  const t = useT();
  const full = selected.length >= limit;

  return (
    <ul className="divide-y divide-hair">
      {SHEET_TOOLS.map((tool) => {
        const checked = selected.includes(tool);
        const disabled = !checked && full;
        return (
          <li key={tool}>
            <label
              className={`flex items-center gap-3 px-4 py-3 active:bg-paper/[0.05] ${
                disabled ? "opacity-50" : ""
              }`}
            >
              <input
                type="checkbox"
                checked={checked}
                disabled={disabled}
                onChange={() => onToggle(tool)}
                className="size-5 shrink-0 accent-[var(--color-accent)]"
              />
              <span className="min-w-0 flex-1 truncate text-base">
                {t(SHEET_TOOL_LABELS[tool])}
              </span>
            </label>
          </li>
        );
      })}
    </ul>
  );
}
