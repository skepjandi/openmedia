import { useCallback, useEffect, useState } from "react";
import { describeError } from "../../i18n/errors";
import { useT } from "../../i18n/useT";
import { pageTools, type SitePermissionGrant } from "../../shared/ipc";

export function SitePermissions() {
  const t = useT();
  const [grants, setGrants] = useState<SitePermissionGrant[]>([]);
  const [notice, setNotice] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      setGrants(await pageTools.permissions());
      setNotice(null);
    } catch (error) {
      setNotice(describeError(error, t));
    }
  }, [t]);

  useEffect(() => {
    let current = true;
    void pageTools
      .permissions()
      .then((nextGrants) => {
        if (!current) return;
        setGrants(nextGrants);
        setNotice(null);
      })
      .catch((error: unknown) => {
        if (current) setNotice(describeError(error, t));
      });
    return () => {
      current = false;
    };
  }, [t]);

  const revoke = async (grant: SitePermissionGrant) => {
    try {
      await pageTools.removePermission(grant.site, grant.kind);
      await refresh();
    } catch (error) {
      setNotice(describeError(error, t));
    }
  };

  const kindLabel = (kind: SitePermissionGrant["kind"]) =>
    t(
      `pageTools.permission${kind[0].toUpperCase()}${kind.slice(1)}` as
        | "pageTools.permissionCamera"
        | "pageTools.permissionMicrophone"
        | "pageTools.permissionLocation",
    );

  return (
    <section className="mt-2 border-t border-hair pt-2">
      <h3 className="px-2 text-xs font-medium text-paper/65">{t("pageTools.permissions")}</h3>
      {grants.length === 0 ? (
        <p className="px-2 py-2 text-xs text-paper/50">{t("pageTools.permissionsEmpty")}</p>
      ) : (
        <ul className="mt-1 flex flex-col">
          {grants.map((grant) => (
            <li key={`${grant.site}:${grant.kind}`} className="flex items-center gap-2 px-2 py-1.5">
              <span className="min-w-0 flex-1 truncate text-xs text-paper/75">
                {grant.site} · {kindLabel(grant.kind)} ·{" "}
                {t(grant.allowed ? "pageTools.permissionAllowed" : "pageTools.permissionDenied")}
              </span>
              <button
                type="button"
                className="shrink-0 rounded-full px-2 py-1 text-xs text-paper/65 active:bg-paper/[0.08]"
                aria-label={t("pageTools.permissionForget")}
                onClick={() => void revoke(grant)}
              >
                {t("pageTools.permissionForget")}
              </button>
            </li>
          ))}
        </ul>
      )}
      {notice && (
        <p role="status" className="px-2 pt-1 text-xs text-warning">
          {notice}
        </p>
      )}
    </section>
  );
}
