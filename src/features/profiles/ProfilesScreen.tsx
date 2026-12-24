import { useState, type FormEvent } from "react";
import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { Chevron } from "../../shared/Chevron";
import { GlyphPicker } from "../../shared/GlyphPicker";
import { CheckIcon, PlusIcon } from "../../shared/icons";
import type { Profile, ProfileInput } from "../../shared/ipc";
import { Screen } from "../../shared/Screen";
import { Spinner } from "../../shared/Spinner";
import { confirmDelete } from "../confirm/confirmAction";
import { Group, dangerButton, field, primaryButton, quietButton } from "../settings/ui";
import { ProfileAvatar } from "./ProfileAvatar";
import { MAX_PROFILE_NAME, MAX_PROFILES, profilesIpc, shownProfile } from "./profiles";

/**
 * The profiles: tap one to switch to it, edit its name and icon, add one, delete one that is not
 * in use. Opened from the floating button and from Settings.
 */
export function ProfilesScreen() {
  const closeSheet = useApp((s) => s.closeSheet);
  const list = useApp((s) => s.profiles);
  const switching = useApp((s) => s.profileSwitching);
  const error = useApp((s) => s.error);
  const { switchProfile, createProfile, updateProfile, deleteProfile } = useApp.getState();
  /** The profile being edited, `"new"` for one being added. */
  const [editing, setEditing] = useState<string | null>(null);
  const t = useT();
  if (!list) return null;
  const full = list.profiles.length >= MAX_PROFILES;

  return (
    <Screen title={t("profiles.title")} closeLabel={t("common.back")} onClose={closeSheet} back>
      <div className="flex flex-col gap-4">
        <p className="px-1 text-sm leading-snug text-paper/60">{t("profiles.note")}</p>
        <Group>
          {list.profiles.map((profile) => {
            const shown = shownProfile(profile, t);
            const active = profile.id === list.active;
            return (
              <div key={profile.id}>
                <div className="flex items-center gap-1 pe-2">
                  <button
                    type="button"
                    disabled={switching}
                    aria-current={active ? "true" : undefined}
                    aria-label={active ? shown.name : t("profiles.switch", { name: shown.name })}
                    onClick={() => void switchProfile(profile.id)}
                    className="flex min-w-0 flex-1 items-center gap-3 px-4 py-3 text-start hover:bg-paper/[0.04] active:bg-paper/[0.05] disabled:opacity-60"
                  >
                    <ProfileAvatar profile={profile} size={22} framed />
                    <span className="min-w-0 flex-1 truncate text-base font-medium">
                      {shown.name}
                    </span>
                    {active && (
                      <span className="flex shrink-0 items-center gap-1 text-sm text-accent">
                        <CheckIcon />
                        {t("profiles.inUse")}
                      </span>
                    )}
                  </button>
                  <button
                    type="button"
                    aria-expanded={editing === profile.id}
                    aria-label={t("profiles.edit", { name: shown.name })}
                    onClick={() => setEditing(editing === profile.id ? null : profile.id)}
                    className={quietButton}
                  >
                    {t("common.edit")}
                  </button>
                </div>
                {editing === profile.id && (
                  <ProfileEditor
                    initial={{ name: shown.name, icon: profile.icon }}
                    preview={profile}
                    submitLabel={t("common.save")}
                    onSubmit={async (input) => {
                      if (await updateProfile(profile.id, input)) setEditing(null);
                    }}
                    onCancel={() => setEditing(null)}
                    onDelete={active ? undefined : () => void deleteProfile(profile.id)}
                  />
                )}
                {editing === profile.id && list.proxySupported && (
                  <ProfileProxyEditor profile={profile} />
                )}
              </div>
            );
          })}
        </Group>

        {switching ? (
          <Spinner label={t("profiles.switching")} className="px-1 text-sm text-paper/70" />
        ) : (
          <p className="px-1 text-[13px] leading-snug text-paper/50">{t("profiles.switchNote")}</p>
        )}

        {editing === "new" ? (
          <Group>
            <ProfileEditor
              initial={{ name: "" }}
              preview={null}
              submitLabel={t("profiles.create")}
              onSubmit={async (input) => {
                if (await createProfile(input)) setEditing(null);
              }}
              onCancel={() => setEditing(null)}
            />
          </Group>
        ) : (
          <button
            type="button"
            disabled={full || switching}
            onClick={() => setEditing("new")}
            className={`${quietButton} flex items-center justify-center gap-2 self-start`}
          >
            <PlusIcon /> {t("profiles.new")}
          </button>
        )}
        {full && <p className="px-1 text-sm text-paper/55">{t("profiles.limit")}</p>}
        {error && <p className="px-1 text-sm text-accent">{error}</p>}
      </div>
    </Screen>
  );
}

interface EditorProps {
  initial: ProfileInput;
  /** The profile being edited, for the avatar the "no icon" choice shows; null for a new one. */
  preview: Profile | null;
  submitLabel: string;
  onSubmit: (input: ProfileInput) => Promise<void>;
  onCancel: () => void;
  /** Absent for a new profile and for the one in use. */
  onDelete?: () => void;
}

function ProfileEditor({
  initial,
  preview,
  submitLabel,
  onSubmit,
  onCancel,
  onDelete,
}: EditorProps) {
  const [name, setName] = useState(initial.name);
  const [icon, setIcon] = useState<string | undefined>(initial.icon);
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const t = useT();
  const letter = { id: preview?.id ?? "new", name: name.trim() || preview?.name };

  const submit = async () => {
    setBusy(true);
    try {
      await onSubmit({ name: name.trim(), ...(icon ? { icon } : {}) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="flex flex-col gap-3 border-t border-hair bg-paper/[0.03] px-4 py-3.5 first:border-t-0">
      <input
        aria-label={t("profiles.nameLabel")}
        className={field}
        maxLength={MAX_PROFILE_NAME}
        placeholder={t("profiles.nameLabel")}
        value={name}
        onChange={(event) => setName(event.target.value)}
      />
      <div className="text-sm font-medium">{t("profiles.iconLabel")}</div>
      <GlyphPicker
        label={t("profiles.iconLabel")}
        value={icon}
        onChange={setIcon}
        none={{
          label: t("profiles.iconNone"),
          content: <ProfileAvatar profile={letter} size={20} />,
        }}
      />
      {confirming && <p className="text-sm text-paper/70">{t("profiles.deleteNote")}</p>}
      {!onDelete && preview && (
        <p className="text-[13px] leading-snug text-paper/50">{t("profiles.deleteInUse")}</p>
      )}
      <div className="flex flex-wrap items-center gap-2 pt-1">
        <button
          type="button"
          className={primaryButton}
          disabled={busy || name.trim() === ""}
          onClick={() => void submit()}
        >
          {submitLabel}
        </button>
        <button type="button" className={quietButton} onClick={onCancel}>
          {t("common.cancel")}
        </button>
        {onDelete &&
          (confirming ? (
            <button type="button" className={`${dangerButton} ms-auto`} onClick={onDelete}>
              {t("common.delete")}
            </button>
          ) : (
            <button
              type="button"
              className={`${quietButton} ms-auto`}
              onClick={() => setConfirming(true)}
            >
              {t("common.delete")}
            </button>
          ))}
      </div>
    </div>
  );
}

/** The profile's proxy, folded unless it has one: most people never set it. */
function ProfileProxyEditor({ profile }: { profile: Profile }) {
  const [open, setOpen] = useState(profile.proxyUrl !== undefined);
  const [url, setUrl] = useState(profile.proxyUrl ?? "");
  const [notice, setNotice] = useState<string | null>(null);
  const t = useT();

  const saveUrl = async () => {
    try {
      const profiles = await profilesIpc.setProxy(profile.id, url.trim() || null);
      useApp.setState({ profiles });
      setNotice(t("profiles.proxySaved"));
    } catch {
      setNotice(t("profiles.proxySaveFailed"));
    }
  };

  const saveCredentials = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const form = event.currentTarget;
    const values = new FormData(form);
    const username = values.get("username");
    const password = values.get("password");
    if (typeof username !== "string" || typeof password !== "string") return;
    try {
      await profilesIpc.setProxyCredentials(profile.id, username, password);
      form.reset();
      setNotice(t("profiles.proxySaved"));
    } catch {
      setNotice(t("profiles.proxySaveFailed"));
    }
  };

  const deleteCredentials = async () => {
    if (!(await confirmDelete(t("profiles.proxyTitle"), t("profiles.proxyCredentialsDelete"), t)))
      return;
    try {
      await profilesIpc.deleteProxyCredentials(profile.id);
      setNotice(t("common.done"));
    } catch {
      setNotice(t("profiles.proxySaveFailed"));
    }
  };

  return (
    <div className="border-t border-hair bg-paper/[0.03]">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="flex w-full items-center justify-between gap-3 px-4 py-3.5 text-start text-sm font-medium"
      >
        {t("profiles.proxyTitle")}
        <Chevron open={open} />
      </button>
      <div hidden={!open}>
        <div className="flex flex-col gap-3 px-4 pb-3.5">
          <p className="text-[13px] leading-snug text-paper/55">{t("profiles.proxyNote")}</p>
          <input
            aria-label={t("profiles.proxyAddress")}
            autoComplete="off"
            className={field}
            placeholder={t("profiles.proxyAddress")}
            value={url}
            onChange={(event) => setUrl(event.target.value)}
          />
          <button type="button" className={primaryButton} onClick={() => void saveUrl()}>
            {t("profiles.proxySave")}
          </button>
          <div className="text-[13px] leading-snug text-paper/55">
            {t("profiles.proxyCredentialsNote")}
          </div>
          <form className="flex flex-col gap-3" onSubmit={(event) => void saveCredentials(event)}>
            <input
              aria-label={t("profiles.proxyUsername")}
              autoComplete="off"
              className={field}
              name="username"
              placeholder={t("profiles.proxyUsername")}
              required
            />
            <input
              aria-label={t("profiles.proxyPassword")}
              autoComplete="new-password"
              className={field}
              name="password"
              placeholder={t("profiles.proxyPassword")}
              required
              type="password"
            />
            <div className="flex flex-wrap gap-2">
              <button type="submit" className={quietButton} disabled={!url.trim()}>
                {t("profiles.proxyCredentialsSave")}
              </button>
              <button
                type="button"
                className={quietButton}
                onClick={() => void deleteCredentials()}
              >
                {t("profiles.proxyCredentialsDelete")}
              </button>
            </div>
          </form>
          {notice && (
            <p role="status" className="text-[13px] text-paper/65">
              {notice}
            </p>
          )}
        </div>
      </div>
    </div>
  );
}
