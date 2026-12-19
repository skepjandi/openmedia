import { useT } from "../../i18n/useT";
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
          if (!enabled && checked && !window.confirm(t("favorites.separateSignInEraseConfirm"))) {
            return;
          }
          onChange(enabled);
        }}
      />
    </div>
  );
}
