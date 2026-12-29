import { useT } from "../../../i18n/useT";
import { quietButton } from "../../settings/ui";

interface SignInButtonProps {
  name: string;
  busy: boolean;
  onSignIn: () => void;
}

/** Opens the provider's sign-in page in the browser. The shell never sees the credential it returns. */
export function SignInButton({ name, busy, onSignIn }: SignInButtonProps) {
  const t = useT();
  return (
    <button type="button" className={quietButton} disabled={busy} onClick={onSignIn}>
      {busy ? t("ai.signingIn") : t("ai.signInWith", { name })}
    </button>
  );
}
