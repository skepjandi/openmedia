import { useT } from "../../i18n/useT";
import { SHEET_TOOLS, type SheetTool } from "../../shared/sheetTools";
import { SHEET_TOOL_HELP, SHEET_TOOL_LABELS } from "./toolText";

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
          <li key={tool} className={disabled ? "opacity-50" : ""}>
            <label className="flex items-center gap-3 px-4 pt-3 active:bg-paper/[0.05]">
              <input
                type="checkbox"
                checked={checked}
                disabled={disabled}
                onChange={() => onToggle(tool)}
                aria-describedby={`sheet-tool-help-${tool}`}
                className="size-5 shrink-0 accent-[var(--color-accent)]"
              />
              <span className="min-w-0 flex-1 truncate text-base">
                {t(SHEET_TOOL_LABELS[tool])}
              </span>
            </label>
            <p
              id={`sheet-tool-help-${tool}`}
              className="pt-0.5 pe-4 pb-3 ps-12 text-sm leading-snug text-paper/55"
            >
              {t(SHEET_TOOL_HELP[tool])}
            </p>
          </li>
        );
      })}
    </ul>
  );
}
