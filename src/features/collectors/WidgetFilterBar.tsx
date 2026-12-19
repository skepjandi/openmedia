import { useT } from "../../i18n/useT";
import { Picker, type PickerOption } from "../settings/Picker";
import { field } from "../settings/ui";
import { STATUS_FILTERS, type WidgetFilters } from "./widgetFilters";

interface Props {
  filters: WidgetFilters;
  onChange: (filters: WidgetFilters) => void;
  /** Every widget type on the page; the picker offers these and "All types". */
  typeOptions: readonly PickerOption[];
}

export function WidgetFilterBar({ filters, onChange, typeOptions }: Props) {
  const t = useT();
  return (
    <div className="space-y-3">
      <input
        type="search"
        aria-label={t("collectors.widgets.search")}
        placeholder={t("collectors.widgets.search")}
        className={`${field} min-h-11`}
        autoCapitalize="none"
        autoCorrect="off"
        spellCheck={false}
        value={filters.query}
        onChange={(event) => onChange({ ...filters, query: event.target.value })}
      />
      <div
        role="group"
        aria-label={t("collectors.widgets.filter.status")}
        className="flex flex-wrap gap-2"
      >
        {STATUS_FILTERS.map((status) => (
          <button
            key={status}
            type="button"
            aria-pressed={filters.status === status}
            onClick={() => onChange({ ...filters, status })}
            className="min-h-11 rounded-full border border-hair px-4 text-sm aria-pressed:border-accent/60 aria-pressed:bg-accent/15 aria-pressed:text-paper"
          >
            {t(`collectors.widgets.filter.${status}`)}
          </button>
        ))}
      </div>
      <Picker
        label={t("collectors.widgets.filter.type")}
        value={filters.template}
        options={[{ value: "all", label: t("collectors.widgets.filter.anyType") }, ...typeOptions]}
        onChange={(template) => onChange({ ...filters, template })}
      />
    </div>
  );
}
