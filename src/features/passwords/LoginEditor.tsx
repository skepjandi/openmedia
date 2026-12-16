import { useState } from "react";
import { useT } from "../../i18n/useT";
import {
  vault,
  type PasswordOptions,
  type VaultLogin,
  type VaultLoginForm,
} from "../../shared/ipc";
import { field, primaryBlockButton, quietButton } from "../settings/ui";

const DEFAULT_LENGTH = 20;
const MIN_LENGTH = 8;
const MAX_LENGTH = 128;

function clampLength(value: number): number {
  return Number.isFinite(value)
    ? Math.min(MAX_LENGTH, Math.max(MIN_LENGTH, Math.round(value)))
    : DEFAULT_LENGTH;
}

/** On edit an empty field keeps the key, unless the person ticked removal. */
function authenticatorValue(text: string, remove: boolean): string | null {
  if (remove) return "";
  return text.trim() === "" ? null : text;
}

interface Props {
  login?: VaultLogin;
  onSaved: () => void;
  onCancel: () => void;
  onError: (failure: unknown) => void;
}

/** A login to add, or one to change. On edit an empty password keeps the saved one. */
export function LoginEditor({ login, onSaved, onCancel, onError }: Props) {
  const t = useT();
  const [url, setUrl] = useState(login?.origin ?? "");
  const [username, setUsername] = useState(login?.username ?? "");
  const [password, setPassword] = useState("");
  const [length, setLength] = useState(DEFAULT_LENGTH);
  const [authenticator, setAuthenticator] = useState("");
  const [removeAuthenticator, setRemoveAuthenticator] = useState(false);
  const [saving, setSaving] = useState(false);

  const generate = async () => {
    const options: PasswordOptions = {
      length: clampLength(length),
      lowercase: true,
      uppercase: true,
      digits: true,
      symbols: true,
    };
    try {
      setPassword(await vault.generatePassword(options));
    } catch (failure) {
      onError(failure);
    }
  };

  const save = async () => {
    const form: VaultLoginForm = {
      url: url.trim(),
      username,
      password: password === "" ? null : password,
      totp: authenticatorValue(authenticator, removeAuthenticator),
    };
    setSaving(true);
    try {
      if (login) await vault.updateLogin(login.id, form);
      else await vault.addLogin(form);
      onSaved();
    } catch (failure) {
      onError(failure);
    } finally {
      setSaving(false);
    }
  };

  return (
    <form
      className="flex flex-col gap-4"
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      <label className="flex flex-col gap-1.5 text-sm text-paper/70">
        {t("passwords.url")}
        <input
          className={field}
          value={url}
          onChange={(event) => setUrl(event.target.value)}
          inputMode="url"
          autoCapitalize="none"
          autoCorrect="off"
          spellCheck={false}
        />
      </label>
      <label className="flex flex-col gap-1.5 text-sm text-paper/70">
        {t("passwords.username")}
        <input
          className={field}
          value={username}
          onChange={(event) => setUsername(event.target.value)}
          autoComplete="username"
          autoCapitalize="none"
          autoCorrect="off"
          spellCheck={false}
        />
      </label>
      <label className="flex flex-col gap-1.5 text-sm text-paper/70">
        {t("passwords.password")}
        <input
          className={field}
          type="text"
          value={password}
          onChange={(event) => setPassword(event.target.value)}
          placeholder={login ? t("passwords.keepPassword") : undefined}
          autoComplete="new-password"
          autoCapitalize="none"
          autoCorrect="off"
          spellCheck={false}
        />
      </label>
      <div className="flex items-end gap-2">
        <label className="flex w-28 shrink-0 flex-col gap-1.5 text-sm text-paper/70">
          {t("passwords.length")}
          <input
            className={field}
            type="number"
            min={MIN_LENGTH}
            max={MAX_LENGTH}
            value={length}
            onChange={(event) => setLength(Number(event.target.value))}
          />
        </label>
        <button type="button" className={quietButton} onClick={() => void generate()}>
          {t("passwords.generate")}
        </button>
      </div>
      <label className="flex flex-col gap-1.5 text-sm text-paper/70">
        {t("passwords.authenticator")}
        <input
          className={field}
          value={authenticator}
          onChange={(event) => setAuthenticator(event.target.value)}
          autoCapitalize="none"
          autoCorrect="off"
          autoComplete="off"
          spellCheck={false}
        />
      </label>
      <p className="text-xs text-paper/55">{t("passwords.authenticatorHint")}</p>
      {login?.hasTotp && (
        <label className="flex items-center gap-2 text-sm text-paper/80">
          <input
            type="checkbox"
            checked={removeAuthenticator}
            onChange={(event) => setRemoveAuthenticator(event.target.checked)}
          />
          {t("passwords.removeAuthenticator")}
        </label>
      )}
      <button type="submit" className={primaryBlockButton} disabled={saving}>
        {t("passwords.save")}
      </button>
      <button type="button" className={quietButton} onClick={onCancel}>
        {t("common.cancel")}
      </button>
    </form>
  );
}
