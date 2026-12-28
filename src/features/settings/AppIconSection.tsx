import { useEffect, useState } from "react";
import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { ProIcon } from "../../shared/icons";
import { isAndroid, isIos } from "../../shared/platform";
import { moveRovingFocus, rovingStop } from "../../shared/roving";
import { isProRequired } from "../paywall/ipc";
import { useEntitlementStore } from "../paywall/store";
import { APP_ICONS, DEFAULT_APP_ICON_PREVIEW, appIcon, type AppIconView } from "./appIcons";
import { Section } from "./ui";

interface Option {
  id: string | null;
  label: string | null;
  preview: string;
}

const OPTIONS: readonly Option[] = [
  { id: null, label: null, preview: DEFAULT_APP_ICON_PREVIEW },
  ...APP_ICONS.map(({ id, name, preview }) => ({ id, label: name, preview })),
];

/** Picks the home-screen icon on iOS and Android. The alternatives are Pro; the default never is. */
export function AppIconSection() {
  const t = useT();
  const isPro = useEntitlementStore((state) => state.status === "pro");
  const openSheet = useApp((state) => state.openSheet);
  const [view, setView] = useState<AppIconView | null>(null);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const onPhone = isIos() || isAndroid();

  useEffect(() => {
    if (!onPhone) return;
    let live = true;
    appIcon
      .get()
      .then((next) => live && setView(next))
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [onPhone]);

  if (!view?.supported) return null;

  const choose = async (id: string | null) => {
    if (id !== null && !isPro) {
      openSheet("paywall");
      return;
    }
    if (id === view.current || busy) return;
    setBusy(true);
    setFailed(false);
    try {
      setView(await appIcon.set(id));
    } catch (error) {
      if (isProRequired(error)) openSheet("paywall");
      else setFailed(true);
    } finally {
      setBusy(false);
    }
  };

  const selected = OPTIONS.findIndex((option) => option.id === view.current);
  return (
    <Section title={t("settings.appIcon")} note={t("settings.appIconNote")}>
      <div
        role="radiogroup"
        aria-label={t("settings.appIcon")}
        onKeyDown={(event) => moveRovingFocus(event, "radio")}
        className="grid grid-cols-4 gap-3"
      >
        {OPTIONS.map((option, index) => {
          const chosen = option.id === view.current;
          const locked = option.id !== null && !isPro;
          const label = option.label ?? t("settings.appIconDefault");
          return (
            <button
              key={option.id ?? "default"}
              type="button"
              role="radio"
              aria-checked={chosen}
              aria-label={locked ? t("settings.appIconLocked", { name: label }) : label}
              aria-disabled={busy || undefined}
              tabIndex={rovingStop(index, selected)}
              data-testid={`settings.appIcon.${option.id ?? "default"}`}
              onClick={() => void choose(option.id)}
              className={`flex flex-col items-center gap-1.5 rounded-2xl border p-2 text-xs font-medium transition-colors desktop:rounded-xl ${
                chosen
                  ? "border-accent bg-accent/10 text-paper"
                  : "border-hair bg-paper/[0.04] text-paper/75 hover:bg-paper/[0.07]"
              }`}
            >
              <span className="relative block w-full">
                <img
                  src={option.preview}
                  alt=""
                  draggable={false}
                  className="aspect-square w-full rounded-[22%] border border-hair"
                />
                {locked && (
                  <span className="pro-badge absolute -end-1 -top-1 grid size-5 place-items-center rounded-full">
                    <ProIcon size={10} />
                  </span>
                )}
              </span>
              <span className="max-w-full truncate">{label}</span>
            </button>
          );
        })}
      </div>
      {failed && (
        <p role="alert" className="mt-2 text-sm text-danger">
          {t("settings.appIconError")}
        </p>
      )}
    </Section>
  );
}
