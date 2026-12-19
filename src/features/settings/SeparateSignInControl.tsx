import { useT } from "../../i18n/useT";
import { confirmAction } from "../confirm/confirmAction";
import { Switch } from "./Switch";

export function SeparateSignInControl({
  checked,
  onChange,
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
}) {
  const t = useT();
  return (
    <div className="-mx-4">
      <Switch
        label={t("favorites.separateSignIn")}
        description={t("favorites.separateSignInHint")}
        checked={checked}
        onChange={(enabled) => {
          if (enabled || !checked) {
            onChange(enabled);
            return;
          }
          void confirmAction(t("favorites.separateSignInEraseConfirm"), {
            confirmLabel: t("pageTools.clearDataAction"),
            cancelLabel: t("common.cancel"),
            danger: true,
          }).then((accepted) => {
            if (accepted) onChange(false);
          });
        }}
      />
    </div>
  );
}
