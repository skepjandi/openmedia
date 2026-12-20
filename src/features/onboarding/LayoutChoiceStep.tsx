import type { MessageKey } from "../../i18n/messages";
import { useT } from "../../i18n/useT";
import { moveRovingFocus, rovingStop } from "../../shared/roving";
import type { DesktopTabLayout } from "../desktop/tabLayout";

const CHOICES: readonly { value: DesktopTabLayout; label: MessageKey; note: MessageKey }[] = [
  { value: "off", label: "desktop.tabsOff", note: "onboarding.layoutOffNote" },
  { value: "top", label: "desktop.tabsTop", note: "onboarding.layoutTopNote" },
  { value: "side", label: "desktop.tabsSide", note: "onboarding.layoutSideNote" },
];

/** A window in miniature: the page, and where the chosen layout puts the controls. */
function LayoutPreview({ layout }: { layout: DesktopTabLayout }) {
  return (
    <div
      aria-hidden="true"
      className="relative h-16 w-24 shrink-0 overflow-hidden rounded-md border border-hair bg-paper/[0.04]"
    >
      {layout === "off" && (
        <span className="absolute end-1.5 bottom-1.5 size-4 rounded-full bg-accent" />
      )}
      {layout === "top" && (
        <span className="absolute inset-x-0 top-0 flex h-3.5 items-center gap-1 border-b border-hair bg-paper/10 px-1.5">
          <span className="size-1.5 rounded-full bg-accent" />
          <span className="size-1.5 rounded-full bg-paper/40" />
          <span className="size-1.5 rounded-full bg-paper/40" />
        </span>
      )}
      {layout === "side" && (
        <span className="absolute inset-y-0 start-0 flex w-3.5 flex-col items-center gap-1 border-e border-hair bg-paper/10 py-1.5">
          <span className="size-1.5 rounded-full bg-accent" />
          <span className="size-1.5 rounded-full bg-paper/40" />
          <span className="size-1.5 rounded-full bg-paper/40" />
        </span>
      )}
    </div>
  );
}

/** Desktop only: where the favorites, tabs and tools live. Applied when the guide finishes. */
export function LayoutChoiceStep({
  value,
  onChange,
}: {
  value: DesktopTabLayout;
  onChange: (layout: DesktopTabLayout) => void;
}) {
  const t = useT();
  const selected = CHOICES.findIndex((choice) => choice.value === value);

  return (
    <div className="flex flex-col gap-3">
      <div
        role="radiogroup"
        aria-label={t("desktop.tabsLayout")}
        onKeyDown={(event) => moveRovingFocus(event, "radio")}
        className="flex flex-col gap-2"
      >
        {CHOICES.map((choice, index) => {
          const checked = choice.value === value;
          return (
            <button
              key={choice.value}
              type="button"
              role="radio"
              aria-checked={checked}
              tabIndex={rovingStop(index, selected)}
              onClick={() => onChange(choice.value)}
              className={`flex items-center gap-4 rounded-2xl border p-3 text-start ${
                checked ? "border-accent bg-accent/10" : "border-hair hover:bg-paper/[0.05]"
              }`}
            >
              <LayoutPreview layout={choice.value} />
              <span className="min-w-0 flex-1">
                <span className="block text-base font-medium">{t(choice.label)}</span>
                <span className="mt-0.5 block text-sm leading-snug text-paper/60">
                  {t(choice.note)}
                </span>
              </span>
            </button>
          );
        })}
      </div>
      <p className="text-sm leading-snug text-paper/55">{t("onboarding.layoutNarrow")}</p>
    </div>
  );
}
