import { useT } from "../../i18n/useT";

type ConnectionSecurity = "secure" | "notSecure";

function SecurityIcon({ secure }: { secure: boolean }) {
  return (
    <svg
      aria-hidden="true"
      className="h-4 w-4 shrink-0"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.7"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      {secure ? (
        <>
          <rect x="5" y="10" width="14" height="11" rx="2" />
          <path d="M8 10V7a4 4 0 0 1 8 0v3" />
        </>
      ) : (
        <>
          <path d="M10 4 2.7 17a2 2 0 0 0 1.8 3h15a2 2 0 0 0 1.8-3L14 4a2.3 2.3 0 0 0-4 0Z" />
          <path d="M12 9v4m0 3h.01" />
        </>
      )}
    </svg>
  );
}

/** Shows transport security for the page currently in front, never for a pending/failed load. */
export function PageSecurityStatus({
  url,
  painted,
  failed,
}: {
  url: string | null;
  painted: boolean;
  failed: boolean;
}) {
  const t = useT();
  if (!url || failed || !/^https?:\/\//i.test(url)) return null;

  const security: ConnectionSecurity = url.startsWith("https://") ? "secure" : "notSecure";
  if (security === "secure" && !painted) return null;

  const secure = security === "secure";
  return (
    <p
      role="status"
      className={`flex items-center gap-2 px-3 py-2 text-xs ${secure ? "text-paper/60" : "text-warning"}`}
    >
      <SecurityIcon secure={secure} />
      <span>{t(`pageTools.${security}`)}</span>
    </p>
  );
}
