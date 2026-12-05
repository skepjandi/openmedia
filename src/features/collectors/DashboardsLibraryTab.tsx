import { useT } from "../../i18n/useT";

export function DashboardsLibraryTab() {
  const t = useT();
  return (
    <section className="py-5">
      <h2 className="text-lg font-semibold">{t("collectors.library.dashboards")}</h2>
      <p className="mt-2 text-sm text-paper/60">{t("collectors.library.emptyDashboards")}</p>
    </section>
  );
}
