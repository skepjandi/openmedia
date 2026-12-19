import { useT } from "../../i18n/useT";
import { HelpTip } from "../../shared/HelpTip";
import { SHEET_TOOLS } from "../../shared/sheetTools";
import { SHEET_TOOL_HELP, SHEET_TOOL_LABELS } from "./toolText";

/** An info button that explains every tool of the command sheet, one line each. */
export function ToolHelp() {
  const t = useT();
  return (
    <HelpTip title={t("help.toolsTitle")}>
      <dl className="space-y-4">
        {SHEET_TOOLS.map((tool) => (
          <div key={tool}>
            <dt className="font-medium text-paper">{t(SHEET_TOOL_LABELS[tool])}</dt>
            <dd className="mt-0.5 text-paper/75">{t(SHEET_TOOL_HELP[tool])}</dd>
          </div>
        ))}
      </dl>
    </HelpTip>
  );
}
