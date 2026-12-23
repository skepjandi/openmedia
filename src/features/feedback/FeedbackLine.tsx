import type { ReactNode } from "react";
import { selectLocale, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { ChatsIcon, DownloadIcon, ThumbIcon } from "../../shared/icons";
import type { ItemKind } from "./ipc";
import { itemKey, useFeedback } from "./feedbackStore";
import { likedPercent } from "./ranking";

/** An item's downloads, liked share and review count in one line. Nothing until there is a count. */
export function FeedbackLine({ kind, id }: { kind: ItemKind; id: string }) {
  const totals = useFeedback((state) => state.totals[itemKey(kind, id)]);
  const locale = useApp(selectLocale);
  const t = useT();
  if (!totals) return null;
  const { downloads, likes, dislikes, reviews } = totals;
  const short = new Intl.NumberFormat(locale, { notation: "compact" });
  const exact = new Intl.NumberFormat(locale);
  const liked = likedPercent(totals);
  return (
    <span className="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-paper/60">
      {downloads > 0 && (
        <Count
          icon={<DownloadIcon />}
          shown={short.format(downloads)}
          spoken={t("feedback.downloads", { count: exact.format(downloads) })}
        />
      )}
      {liked !== null && (
        <Count
          icon={<ThumbIcon />}
          shown={`${new Intl.NumberFormat(locale, { style: "percent" }).format(liked / 100)} (${short.format(likes + dislikes)})`}
          spoken={`${t("feedback.likes", { count: exact.format(likes) })}, ${t("feedback.dislikes", { count: exact.format(dislikes) })}`}
        />
      )}
      {reviews > 0 && (
        <Count
          icon={<ChatsIcon />}
          shown={short.format(reviews)}
          spoken={t("feedback.reviews", { count: exact.format(reviews) })}
        />
      )}
    </span>
  );
}

function Count({ icon, shown, spoken }: { icon: ReactNode; shown: string; spoken: string }) {
  return (
    <span title={spoken} className="inline-flex items-center gap-1">
      <span aria-hidden="true" className="inline-flex items-center gap-1 [&_svg]:size-3.5">
        {icon}
        {shown}
      </span>
      <span className="sr-only">{spoken}</span>
    </span>
  );
}
