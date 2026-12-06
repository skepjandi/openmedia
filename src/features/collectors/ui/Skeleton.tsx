import { useT } from "../../../i18n/useT";

export function PanelSkeleton() {
  const t = useT();
  return (
    <div
      role="status"
      aria-label={t("collectors.loading")}
      className="space-y-3 motion-safe:animate-pulse motion-reduce:animate-none"
    >
      <span className="block h-4 w-2/5 rounded bg-paper/[.08]" />
      <span className="block h-8 w-1/2 rounded bg-paper/[.08]" />
      <span className="block h-3 w-3/4 rounded bg-paper/[.08]" />
    </div>
  );
}
